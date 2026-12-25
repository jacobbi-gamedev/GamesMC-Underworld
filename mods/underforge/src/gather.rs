//! Sources in the world: what a stroke, a screen or a wedge does. The generated tables say which
//! blocks and items these are, and `content::yields` does the arithmetic.
use super::content::{
    definitions::{Hum, Rules, Source, Tool, Work},
    yields::{Store, Stroke, Stroking, share},
};
use mod_api::{
    BlockClick, BlockEntityEvent, BlockEntityPart, BlockEntityRef, BlockKey, BlockPart, BlockState,
    BreakBlockEvent, Compound, EntityRef, Flow, HostBlockStates, HostSide, HostTransaction,
    InteractionResult, ItemKey, ItemPlace, ItemResource, ItemStack, LevelRef, LevelSide,
    LevelWriteHost, OnBlockStateChangeEvent, OnPlaceEvent, PlayerBreakSpeedEvent, PlayerRef,
    PreRemoveSideEffectsEvent, Registrar, ServerHost, Tag, Text, Transaction, UseWithoutItemEvent,
};
use mod_api::{Hand, LevelRandomHost};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Version 1 knew no loud rock.
const VERSION: i32 = 2;
/// Blocks that tools with `cut_ticks` cut.
pub const ROCK: &str = "underforge:rock";
/// Changed sites counted in one tick. Each reads a few thousand blocks.
const SITES_PER_TICK: usize = 4;

type Place = (&'static str, [i32; 3]);

/// A source with the item it gives.
#[derive(Clone, Copy)]
pub struct Yield {
    pub source: &'static Source,
    pub item: ItemKey,
}

pub struct Gather {
    rules: Rules,
    /// Timed sources by the block that works as them.
    timed: HashMap<BlockKey, Yield>,
    tools: &'static [Tool],
    clicks: Arc<Clicks>,
    hums: Arc<Hums>,
    /// Game time, for hooks that cannot ask. All levels share it.
    clock: AtomicU64,
    strokes: Mutex<HashMap<u128, (Place, Stroke)>>,
    /// Where a timed source appeared or went, so that its neighbours are counted again.
    changed: Mutex<Vec<Place>>,
}

/// Nothing here is left half changed by a panic.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn say(host: &mut dyn ServerHost, player: PlayerRef, key: &str, arguments: Vec<Text>) {
    // Without a message the action still counts, so a refusal is no reason to undo it.
    let _ = player.action_bar(host, Text::translate(key, arguments));
}

pub fn number(value: impl ToString) -> Text {
    Text::literal(value.to_string())
}

pub fn seconds(ticks: u64) -> Text {
    number(ticks.div_ceil(20))
}

/// The name that every client shows in its own language.
pub fn item_name(host: &dyn mod_api::Host, item: ItemKey) -> Text {
    let name = host.item_default_component(item, "minecraft:item_name");
    let name = name.and_then(|name| host.text_from_nbt(&name).ok().flatten());
    name.unwrap_or_else(|| Text::literal(item.id(host)))
}

/// Puts up to `count` items into the main inventory and returns how many fitted. They join equal
/// stacks first. `avoid` is filled last, so that the hand which works stays empty.
pub fn give(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    player: u128,
    item: ItemKey,
    count: u32,
    avoid: Option<usize>,
) -> u32 {
    let size = host.max_stack_size(item).unwrap_or(0);
    let resource = ItemResource::of(&ItemStack::of(item));
    let place = |slot: i32| ItemPlace::PlayerSlot { player, slot };
    let held: Vec<_> = (0..36).map(|slot| place(slot).stack(host)).collect();
    let equal = (0..36).filter(|&i| {
        let stack = held[i as usize].as_ref();
        stack.is_some_and(|stack| stack.is_stackable_with(&ItemStack::of(item)))
    });
    let free = |i: &i32| held[*i as usize].is_none();
    let last = avoid.map(|slot| slot as i32);
    let empty = (0..36).filter(|i| free(i) && Some(*i) != last);
    let mut left = count;
    for slot in equal.chain(empty).chain(last.filter(free)) {
        let has = held[slot as usize].as_ref().map_or(0, ItemStack::count);
        let part = left.min(size.saturating_sub(has));
        if part > 0 {
            left -= place(slot).insert(host, tx, &resource, part).min(part);
        }
    }
    count - left
}

/// Count only fibre that actually fits. Crafting and unrelated inventory
/// transfers also call give(), so only a source goes through this helper.
pub(crate) fn harvest(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    player: PlayerRef,
    source: Yield,
    count: u32,
    avoid: Option<usize>,
) -> Result<u32, crate::questbook_server::Error> {
    let taken = give(host, tx, player.uuid(), source.item, count, avoid);
    if source.source.gives.id == "underforge:fibre" {
        crate::questbook_server::advance(host, player.uuid(), "gather_fibre", taken)?;
    }
    Ok(taken)
}

/// What a block entity's data says.
pub enum Saved {
    New,
    Known(Store),
    /// From a newer version, or damaged. It must stay as it is.
    Unknown,
}

pub fn read(data: &Compound) -> Saved {
    let long = |key: &str| match data.get(&key.into()) {
        Some(Tag::Long(n)) => u64::try_from(*n).ok(),
        _ => None,
    };
    let int = |key: &str| match data.get(&key.into()) {
        Some(Tag::Int(n)) => u32::try_from(*n).ok(),
        _ => None,
    };
    match data.get(&"version".into()) {
        None => Saved::New,
        Some(Tag::Int(version @ (1 | VERSION))) => {
            let store = || {
                Some(Store {
                    amount: int("amount")?,
                    since: long("since")?,
                    elapsed: long("elapsed")?,
                    mounts: int("mounts")?,
                    loud_until: match version {
                        1 => 0,
                        _ => long("loud_until")?,
                    },
                })
            };
            store().map_or(Saved::Unknown, Saved::Known)
        }
        Some(_) => Saved::Unknown,
    }
}

/// Keeps what others stored in the same data, such as a custom name.
pub fn write(mut data: Compound, store: &Store) -> Compound {
    let int = |n: u32| Tag::Int(n.try_into().unwrap_or(i32::MAX));
    let long = |n: u64| Tag::Long(n.try_into().unwrap_or(i64::MAX));
    data.insert("version".into(), Tag::Int(VERSION));
    data.insert("amount".into(), int(store.amount));
    data.insert("since".into(), long(store.since));
    data.insert("elapsed".into(), long(store.elapsed));
    data.insert("mounts".into(), int(store.mounts));
    data.insert("loud_until".into(), long(store.loud_until));
    data
}

fn game_time(host: &dyn mod_api::Host, level: LevelRef) -> Option<u64> {
    level.game_time(host)?.try_into().ok()
}

impl Gather {
    /// Attaches to every block and item that the tables name.
    pub fn register(
        r: &mut dyn Registrar,
        rules: Rules,
        sources: &'static [Source],
        tools: &'static [Tool],
        clicks: Arc<Clicks>,
        hums: Arc<Hums>,
    ) -> Result<Arc<Self>, String> {
        let mut strokes = Vec::new();
        let mut timed = HashMap::new();
        for source in sources {
            let item = r.item_key(source.gives.id);
            let found = Yield { source, item };
            match source.work {
                Work::Stroke => strokes.push(found),
                // Two products on one mount come with the close mesh.
                Work::Timed { .. } if source.hum != Hum::Loud => {
                    timed.insert(r.block_key(source.mount), found);
                }
                Work::Timed { .. } => {}
            }
        }
        let gather = Arc::new(Self {
            rules,
            timed,
            tools,
            clicks,
            hums,
            clock: AtomicU64::new(0),
            strokes: Mutex::default(),
            changed: Mutex::default(),
        });
        for found in strokes {
            let block = r.block_key(found.source.mount);
            r.block_part(block, Stroked(gather.clone(), found));
        }
        let mut mounts: Vec<_> = gather.timed.values().map(|y| y.source.mount).collect();
        mounts.sort_unstable();
        if !mounts.is_empty() {
            let kind = r.block_entity_type("source").blocks(&mounts).build();
            // This also attaches the block part to every mount.
            r.block_entity_part(&kind, Mounted(gather.clone()))
                .map_err(|error| format!("{error:?}"))?;
        }
        Ok(gather)
    }

    pub fn forget(&self, player: u128) {
        lock(&self.strokes).remove(&player);
        self.clicks.forget(player);
    }

    pub fn server_stopped(&self) {
        self.hums.clear();
    }

    /// Start of a server tick.
    pub fn tick(&self, host: &mut dyn ServerHost) {
        let level = host.level("minecraft:overworld");
        if let Some(now) = level.and_then(|level| game_time(host, level)) {
            self.clock.store(now, Relaxed);
        }
        for (dimension, pos) in self.hums.take_new() {
            if let Some(level) = host.level(dimension) {
                self.make_loud(host, level, pos);
            }
        }
        let places: Vec<_> = {
            let mut changed = lock(&self.changed);
            let count = changed.len().min(SITES_PER_TICK);
            changed.drain(..count).collect()
        };
        for (dimension, pos) in places {
            if let Some(level) = host.level(dimension) {
                self.count_around(host, level, pos);
            }
        }
    }

    fn note(&self, place: Place) {
        let mut changed = lock(&self.changed);
        if !changed.contains(&place) {
            changed.push(place);
        }
    }

    /// The timed sources in a box around `pos`, by the name of their site, and whether all of the
    /// box is loaded. If not, the count could be too low.
    fn mounts(
        &self,
        host: &dyn mod_api::Host,
        level: LevelRef,
        pos: [i32; 3],
        radius: i32,
    ) -> Option<(HashMap<&'static str, Vec<[i32; 3]>>, bool)> {
        let mut whole = true;
        let (bottom, height) = level.height(host)?;
        let mut found: HashMap<_, Vec<_>> = HashMap::new();
        let near =
            |axis: usize| pos[axis].saturating_sub(radius)..=pos[axis].saturating_add(radius);
        for y in near(1).filter(|y| (bottom..bottom.saturating_add(height)).contains(y)) {
            for x in near(0) {
                for z in near(2) {
                    let Some(block) = level.block(host, [x, y, z]) else {
                        whole = false;
                        continue;
                    };
                    let Some(mount) = self.timed.get(&block) else {
                        continue;
                    };
                    if let Work::Timed { site, .. } = mount.source.work {
                        found.entry(site).or_default().push([x, y, z]);
                    }
                }
            }
        }
        Some((found, whole))
    }

    /// Tells every source that a new hum reaches.
    fn make_loud(&self, host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
        let radius = self.rules.hum_radius as i32;
        let Some((sites, _)) = self.mounts(host, level, pos, radius) else {
            return;
        };
        if let Some(now) = game_time(host, level) {
            for at in sites.into_values().flatten() {
                self.resite(host, level, at, now, None);
            }
        }
    }

    /// Settles every source that shares a site with `pos` and gives it its new speed.
    fn count_around(&self, host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
        let radius = self.rules.site_radius;
        let Some((sites, true)) = self.mounts(host, level, pos, 2 * radius as i32) else {
            return; // Counted again when somebody uses the source.
        };
        let Some(now) = game_time(host, level) else {
            return;
        };
        for mounts in sites.into_values() {
            for (at, count) in mounts.iter().zip(share(&mounts, radius)) {
                if (0..3).all(|axis| at[axis].abs_diff(pos[axis]) <= radius) {
                    self.resite(host, level, *at, now, Some(count));
                }
            }
        }
    }

    /// Brings a source up to date with its site, if it was counted, and with the hums around it.
    fn resite(
        &self,
        host: &mut dyn ServerHost,
        level: LevelRef,
        pos: [i32; 3],
        now: u64,
        mounts: Option<u32>,
    ) {
        let Some((entity, source, data)) = self.at(host, level, pos) else {
            return;
        };
        let loud = self.hums.until(level.dimension_id(), pos, now, &self.rules);
        let (old, known) = match read(&data) {
            Saved::Unknown => return,
            Saved::New => (Store::new(now), false),
            Saved::Known(store) => (store, true),
        };
        let mounts = mounts.unwrap_or(old.mounts);
        if known && old.mounts == mounts && old.loud_until >= loud {
            return;
        }
        if let Some(new) = old.resite(source.source, &self.rules, now, mounts, loud) {
            let _ = entity.replace_data_quiet(host, write(data, &new));
        }
    }

    fn at(
        &self,
        host: &dyn mod_api::Host,
        level: LevelRef,
        pos: [i32; 3],
    ) -> Option<(BlockEntityRef, Yield, Compound)> {
        let block = level.block(host, pos)?;
        let source = *self.timed.get(&block)?;
        let entity = host.block_entity(level, pos)?;
        let data = entity.data(host)?;
        Some((entity, source, data))
    }

    /// A player takes what a timed source holds. Taking and saving happen together or not at all.
    pub fn collect(
        &self,
        host: &mut dyn ServerHost,
        player: PlayerRef,
        level: LevelRef,
        pos: [i32; 3],
    ) -> Option<()> {
        let (entity, source, data) = self.at(host, level, pos)?;
        let now = game_time(host, level)?;
        let saved = match read(&data) {
            Saved::Unknown => {
                say(host, player, "underforge.source.newer", vec![]);
                return None;
            }
            Saved::New => Store::new(now),
            Saved::Known(store) => store,
        };
        let radius = self.rules.site_radius;
        let mounts = self
            .mounts(host, level, pos, radius as i32)
            .filter(|(_, whole)| *whole)
            .and_then(|(sites, _)| {
                let Work::Timed { site, .. } = source.source.work else {
                    return None;
                };
                Some(sites.get(site)?.len() as u32)
            })
            .unwrap_or(saved.mounts);
        let loud = self.hums.until(level.dimension_id(), pos, now, &self.rules);
        let store = saved.resite(source.source, &self.rules, now, mounts, loud)?;
        let Work::Timed { holds, .. } = source.source.work else {
            return None;
        };
        let taken: Result<u32, Option<crate::questbook_server::Error>> =
            host.transaction(|host, tx| {
                let taken = harvest(host, tx, player, source, store.amount, None).map_err(Some)?;
                let known = |old: Store| old.mounts == mounts && old.loud_until >= loud;
                if taken == 0 && matches!(read(&data), Saved::Known(old) if known(old)) {
                    return Ok(0); // Nothing to save: the same result can be worked out again.
                }
                let left = Store {
                    amount: store.amount - taken,
                    ..store
                };
                match entity.replace_data_quiet(host, write(data.clone(), &left)) {
                    Ok(true) => Ok(taken),
                    _ => Err(None),
                }
            });
        let Ok(taken) = taken else {
            if matches!(taken, Err(Some(_))) {
                crate::questbook_server::refused(host, player);
                return None;
            }
            eprintln!("Underforge: could not save the source at {pos:?}; nothing was taken");
            return None;
        };
        let (key, arguments) = if store.amount == 0 {
            let wait = store.wait(source.source, &self.rules)?;
            let key = match store.is_loud() {
                true => "underforge.source.empty_loud",
                false => "underforge.source.empty",
            };
            (key, vec![seconds(wait)])
        } else if taken == 0 {
            ("underforge.source.no_room", vec![])
        } else {
            let full = store.amount >= u32::from(holds);
            let key = match full {
                true => "underforge.source.full",
                false => "underforge.source.took",
            };
            (key, vec![number(taken), item_name(host, source.item)])
        };
        say(host, player, key, arguments);
        Some(())
    }

    /// One use of a source that is worked by hand. The product goes to the player whole or not
    /// at all.
    pub fn stroke(
        &self,
        host: &mut dyn ServerHost,
        player: PlayerRef,
        place: Place,
        source: Yield,
        now: u64,
    ) {
        let period = source.source.period;
        let state = {
            // One hand, one stroke: a second source starts again.
            let mut strokes = lock(&self.strokes);
            let entry = strokes.entry(player.uuid());
            let (at, stroke) = entry.or_insert((place, Stroke::begin(now)));
            if *at != place {
                (*at, *stroke) = (place, Stroke::begin(now));
            }
            stroke.keep(now, period)
        };
        let done = match state {
            Stroking::Going(done) => done,
            Stroking::Done => {
                let count = u32::from(source.source.gives.count);
                let avoid = player.selected_slot(host);
                let given = host.transaction(|host, tx| {
                    match harvest(host, tx, player, source, count, avoid) {
                        Ok(given) if given == count => Ok(()),
                        Ok(_) => Err(None),
                        Err(error) => Err(Some(error)),
                    }
                });
                let (key, arguments) = match given {
                    Ok(()) => (
                        "underforge.source.took",
                        vec![number(count), item_name(host, source.item)],
                    ),
                    Err(None) => ("underforge.source.no_room", vec![]),
                    Err(Some(_)) => return crate::questbook_server::refused(host, player),
                };
                say(host, player, key, arguments);
                return;
            }
        };
        if done.is_multiple_of(20) || done < 4 {
            let time = vec![number(done / 20), seconds(period.into())];
            say(host, player, "underforge.stroke.progress", time);
        }
    }

    /// A player's break of a source that this version cannot read is refused, so that nothing in
    /// it is lost.
    pub fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        let Some(player) = host.players().acting_player() else {
            return Flow::Continue;
        };
        let found = player
            .level(host)
            .and_then(|level| self.at(host, level, event.pos));
        if !found.is_some_and(|(_, _, data)| matches!(read(&data), Saved::Unknown)) {
            return Flow::Continue;
        }
        say(host, player, "underforge.source.newer", vec![]);
        Flow::Cancel
    }

    /// A tool in the main hand cuts rock in its own time, whatever the rock's hardness. Effects
    /// on the player still count.
    pub fn break_speed(&self, host: HostSide<'_>, event: &mut PlayerBreakSpeedEvent) {
        let host: &dyn mod_api::Host = match &host {
            HostSide::Server(host) => &**host,
            HostSide::Client(host) => &**host,
        };
        if let Some(speed) = self.cut_speed(host, event.player, event.pos) {
            event.new_speed = event.original_speed * speed;
        }
    }

    fn cut_speed(&self, host: &dyn mod_api::Host, player: u32, pos: [i32; 3]) -> Option<f32> {
        let entity: EntityRef = host.entity(player)?;
        let held = host.living(entity)?.hand_item(host, Hand::Main)?;
        let held = held.item().id(host);
        let ticks = self.tools.iter().find(|tool| tool.id == held)?.cut_ticks?;
        let level = entity.level(host)?;
        if !host.block_in_tag(level.block(host, pos)?, ROCK)? {
            return None;
        }
        let state: BlockState = level.block_state(host, pos)?;
        let states = host.block_states();
        // The game breaks `speed / hardness / 30` of a block in a tick, or a hundredth if the
        // block wants another tool.
        let part = match states.requires_correct_tool(state)? {
            true => 100.0,
            false => 30.0,
        };
        let hardness = states.destroy_speed(state).filter(|h| *h > 0.0)?;
        Some(hardness * part / ticks as f32)
    }
}

/// When each player last used one of our blocks with something in hand. Only the server knows that
/// the block took the click, so the client goes on to use the held item once, and that must do
/// nothing.
#[derive(Default)]
pub struct Clicks(Mutex<HashMap<u128, i64>>);

impl Clicks {
    /// The player who used a block, and the level. `None` if the player only looks on, or if this
    /// is the other hand's repeat of the same click.
    pub fn block(
        &self,
        host: &dyn ServerHost,
        click: &BlockClick<'_>,
    ) -> Option<(PlayerRef, LevelRef)> {
        let (player, level) = player_in(host, click.player)?;
        if click.stack.is_some() {
            let now = level.game_time(host)?;
            lock(&self.0).insert(click.player, now);
        }
        (click.hand == Hand::Main).then_some((player, level))
    }

    /// Whether the use of an item at `now` belongs to a click on a block. A slow client may send
    /// it late; each click counts for one use.
    pub fn take(&self, player: u128, now: i64) -> bool {
        let last = lock(&self.0).remove(&player);
        last.is_some_and(|last| (0..=20).contains(&(now - last)))
    }

    pub fn forget(&self, player: u128) {
        lock(&self.0).remove(&player);
    }
}

/// Rock that a treadle made loud, by where the stroke was and when it is still again. Each source
/// saves the end of its hum. This list only tells sources that are hung later, so a restart may
/// forget it.
#[derive(Default)]
pub struct Hums(Mutex<HumList>);

#[derive(Default)]
struct HumList {
    ends: HashMap<Place, u64>,
    new: Vec<Place>,
}

impl Hums {
    /// Another stroke at the same place starts its time again.
    pub fn stroke(&self, place: Place, now: u64, rules: &Rules) {
        let mut hums = lock(&self.0);
        hums.ends.retain(|_, end| *end > now);
        hums.ends.insert(place, now + u64::from(rules.hum_time));
        hums.new.push(place);
    }

    /// The next world has its own time.
    pub fn clear(&self) {
        *lock(&self.0) = HumList::default();
    }

    fn take_new(&self) -> Vec<Place> {
        std::mem::take(&mut lock(&self.0).new)
    }

    /// When the rock at `pos` is still again. 0 if it is still now. Hums do not add up.
    pub fn until(&self, dimension: &str, pos: [i32; 3], now: u64, rules: &Rules) -> u64 {
        let hums = lock(&self.0);
        let near = hums.ends.iter().filter(|((level, at), end)| {
            **end > now
                && *level == dimension
                && (0..3).all(|axis| at[axis].abs_diff(pos[axis]) <= rules.hum_radius)
        });
        near.map(|(_, end)| *end).max().unwrap_or(0)
    }
}

/// The player and the level, unless the player is a spectator.
pub fn player_in(host: &dyn ServerHost, player: u128) -> Option<(PlayerRef, LevelRef)> {
    let player = host.player(player)?;
    if player.is_spectator(host)? {
        return None;
    }
    Some((player, player.level(host)?))
}

/// A source worked by hand.
struct Stroked(Arc<Gather>, Yield);

#[mod_api::horizon_part]
impl BlockPart for Stroked {
    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let click = event.click;
        let (player, level) = self.0.clicks.block(host, click)?;
        if click.stack.is_some() {
            say(host, player, "underforge.stroke.empty_hand", vec![]);
            return Some(InteractionResult::Consume);
        }
        let now = game_time(host, level)?;
        let place = (click.dimension.key().id(), click.pos);
        self.0.stroke(host, player, place, self.1, now);
        Some(InteractionResult::SuccessServer)
    }
}

/// A timed source.
struct Mounted(Arc<Gather>);

#[mod_api::horizon_part]
impl BlockPart for Mounted {
    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let (player, level) = self.0.clicks.block(host, event.click)?;
        self.0.collect(host, player, level, event.click.pos);
        Some(InteractionResult::SuccessServer)
    }

    fn on_place(&self, _: &mut dyn LevelWriteHost, event: &mut OnPlaceEvent) -> Flow {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        self.0.note((event.dimension.key().id(), pos));
        Flow::Continue
    }

    fn on_block_state_change(&self, level: LevelSide<'_>, event: &mut OnBlockStateChangeEvent) {
        if matches!(level, LevelSide::Server(_)) && event.old == event.state {
            let pos = [event.pos.x, event.pos.y, event.pos.z];
            self.0.note((event.dimension.key().id(), pos));
        }
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Mounted {
    fn block_entity(&self, level: LevelSide<'_>, _: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        // Only the server counts. A client gets no copy of these numbers.
        matches!(level, LevelSide::Server(_)).then(|| {
            let now = self.0.clock.load(Relaxed);
            write(Compound::default(), &Store::new(now))
        })
    }

    fn pre_remove_side_effects(
        &self,
        level: &mut dyn LevelRandomHost,
        event: &mut PreRemoveSideEffectsEvent<'_>,
    ) {
        let kept = match read(&event.entity.nbt) {
            Saved::New => return,
            Saved::Known(store) => store,
            Saved::Unknown => {
                eprintln!(
                    "Underforge: the source removed at {:?} was from a newer version; its contents are lost",
                    event.pos
                );
                return;
            }
        };
        let gather = &self.0;
        let block = level.state_block(event.state);
        let mut sources = gather.timed.values();
        let Some(source) = sources.find(|y| block == Some(y.source.mount)) else {
            return;
        };
        let now = gather.clock.load(Relaxed);
        let store = kept.settle(source.source, &gather.rules, now);
        let mut left = store.unwrap_or(kept).amount;
        while left > 0 {
            // One product at a time is never more than a stack.
            let part = left.min(source.source.gives.count.into());
            event.drops.extend(ItemStack::new(source.item, part));
            left -= part;
        }
    }
}
