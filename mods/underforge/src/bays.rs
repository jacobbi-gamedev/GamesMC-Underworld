//! Bays under pressure in the world: bracing, digging, treadle and cord. `terrain` says where the
//! bays are, `expansion` says what a step may change and `expansion::ledger` how it is paid once.
//!
//! Clicks and breaks only ask. One step a tick is checked again and done at the start of the
//! Overworld's tick, in the order in which players asked.
use super::content::{
    definitions::{BayCut, BayLine, Rules, Tool},
    loader::Tables,
    recipe::{Recipe, Station},
    yields::{Stroke, Stroking},
};
use super::expansion::{
    Cell, Edit, Face, Line, Place, Pressure, Queue, Refusal, Step, Warnings,
    ledger::{Cost, Ledger, Log, Payment, Pos, Work, chunk_of},
    plan,
};
use super::gather::{Clicks, Hums, ROCK, give, item_name, lock, number, player_in, say, seconds};
use super::start::{OVERWORLD, is_ours};
use super::terrain::{Bay, Spot};
use super::work::{self, RECIPES, check, take};
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentType, BlockClick, BlockKey, BlockState,
    BlockUpdateFlags, BreakBlockEvent, Compound, ExplosionDetonateEvent, Flow, Hand, Holder, Host,
    HostBlockStates, HostTransaction, InteractionResult, ItemPlace, ItemStack, LevelRef, PlayerRef,
    Registrar, RightClickBlockEvent, ServerHost, Tag, Text, Transaction,
};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: i32 = 1;
const PRESSURE: &str = "pressure";
/// How far a player may stand from what they work on, in blocks.
const REACH: f64 = 8.0;
/// How long a cord remembers the first brace, in ticks.
const TRACE: i64 = 200;
/// Ticks between two looks for players and chunks whose files were not compared yet.
const SETTLE: i64 = 20;
/// Where a cord keeps its beats, inside `minecraft:custom_data`.
const CORD: &str = "underforge:cord";

/// What a player asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    /// Broke rock that is not braced.
    Try,
    /// Broke the lip of a jammed face.
    Clear,
    Seat(usize),
    Unseat(usize),
    Cut(Line, &'static Tool),
}

#[derive(Clone, Copy)]
struct Order {
    bay: Bay,
    ask: Ask,
    /// What the player touched, for the reach.
    at: Pos,
}

/// Work that goes on while the use button is held.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    Seat(Bay, usize),
    Treadle(Pos),
    Listen,
}

struct Trace {
    bay: Bay,
    from: usize,
    at: i64,
}

#[derive(Clone, Copy)]
struct Blocks {
    seam: BlockKey,
    anchor: BlockKey,
    brace: BlockKey,
}

/// None of this is saved. After a restart players are warned again, and unfinished holding starts
/// again; nothing was paid for it yet.
pub struct Bays {
    rules: Rules,
    tables: Tables,
    blocks: Blocks,
    clicks: Arc<Clicks>,
    hums: Arc<Hums>,
    queue: Mutex<Queue<Order>>,
    warnings: Mutex<Warnings>,
    held: Mutex<HashMap<u128, (Held, Stroke)>>,
    traces: Mutex<HashMap<u128, Trace>>,
    /// When a click of the main hand was answered here, so that the other hand does not act too.
    answered: Mutex<HashMap<u128, i64>>,
    /// Players and chunks whose files agree.
    settled: Mutex<HashSet<(u128, [i32; 2])>>,
}

/// Why a step was not done. Nothing was paid.
enum Stop {
    /// Part of the bay, or the player, is not there.
    Unloaded,
    Refused(Refusal),
    /// Saved by a newer version. It stays as it is.
    Newer,
    Beats(u32),
    Pack(work::Refusal),
    /// The game did not take a write.
    Failed,
}

impl From<AttachmentError> for Stop {
    fn from(error: AttachmentError) -> Self {
        match error {
            AttachmentError::Decode => Self::Newer,
            AttachmentError::MissingHolder => Self::Unloaded,
            error => {
                eprintln!("Underforge: could not use the saved state of a bay: {error:?}");
                Self::Failed
            }
        }
    }
}

// The saved forms. A field that is missing or of another type means damage: like a newer version,
// it is refused and stays as it is.

fn tags<const N: usize>(fields: [(&str, Tag); N]) -> Compound {
    fields.map(|(name, tag)| (name.into(), tag)).into()
}

fn whole(from: &Compound, name: &str) -> Option<i32> {
    match from.get(&name.into()) {
        Some(Tag::Int(n)) => Some(*n),
        _ => None,
    }
}

fn long(from: &Compound, name: &str) -> Option<i64> {
    match from.get(&name.into()) {
        Some(Tag::Long(n)) => Some(*n),
        _ => None,
    }
}

fn list<T>(from: &Compound, name: &str, read: impl Fn(&Compound) -> Option<T>) -> Option<Vec<T>> {
    let Some(Tag::List(list)) = from.get(&name.into()) else {
        return None;
    };
    let rows = list.iter().map(|tag| match tag {
        Tag::Compound(row) => read(row),
        _ => None,
    });
    rows.collect()
}

fn rows<T>(from: &[T], write: impl Fn(&T) -> Compound) -> Tag {
    Tag::List(from.iter().map(|row| Tag::Compound(write(row))).collect())
}

fn pos_of(from: &Compound) -> Option<Pos> {
    match from.get(&"pos".into()) {
        Some(Tag::IntArray(pos)) => pos.as_slice().try_into().ok(),
        _ => None,
    }
}

fn player_tag(player: u128) -> Tag {
    Tag::LongArray(vec![(player >> 64) as i64, player as i64])
}

fn player_of(from: &Compound) -> Option<u128> {
    match from.get(&"player".into()) {
        Some(Tag::LongArray(parts)) => match parts[..] {
            [high, low] => Some(u128::from(high as u64) << 64 | u128::from(low as u64)),
            _ => None,
        },
        _ => None,
    }
}

fn known(from: &Compound) -> Option<()> {
    (whole(from, "version")? == VERSION).then_some(())
}

pub fn write_ledger(ledger: &Ledger) -> Compound {
    let item = |(id, count): &(String, u32)| {
        tags([
            ("id", Tag::String(id.as_str().into())),
            ("count", Tag::Int(*count as i32)),
        ])
    };
    let payments = rows(&ledger.payments, |p| {
        tags([
            ("number", Tag::Long(p.number)),
            ("pos", Tag::IntArray(p.pos.to_vec())),
            ("items", rows(&p.cost.items, item)),
            ("beats", Tag::Int(p.cost.beats as i32)),
        ])
    });
    tags([
        ("version", Tag::Int(VERSION)),
        ("settled", Tag::Long(ledger.settled)),
        ("payments", payments),
    ])
}

/// `None` for a newer version, or damage.
pub fn read_ledger(from: &Compound) -> Option<Ledger> {
    known(from)?;
    let count = |from: &Compound, name| u32::try_from(whole(from, name)?).ok();
    let item = |from: &Compound| match from.get(&"id".into()) {
        Some(Tag::String(id)) => Some((id.to_string_lossy().to_string(), count(from, "count")?)),
        _ => None,
    };
    let payments = list(from, "payments", |p| {
        Some(Payment {
            number: long(p, "number")?,
            pos: pos_of(p)?,
            cost: Cost {
                items: list(p, "items", item)?,
                beats: count(p, "beats")?,
            },
        })
    });
    Some(Ledger {
        settled: long(from, "settled")?,
        payments: payments?,
    })
}

pub fn write_log(log: &Log) -> Compound {
    let numbers = |&(player, number): &(u128, i64)| {
        tags([
            ("player", player_tag(player)),
            ("number", Tag::Long(number)),
        ])
    };
    let work = rows(&log.work, |work| {
        tags([
            ("player", player_tag(work.player)),
            ("number", Tag::Long(work.number)),
            ("pos", Tag::IntArray(work.pos.to_vec())),
        ])
    });
    tags([
        ("version", Tag::Int(VERSION)),
        ("seen", rows(&log.seen, numbers)),
        ("work", work),
        ("missing", rows(&log.missing, numbers)),
    ])
}

/// `None` for a newer version, or damage.
pub fn read_log(from: &Compound) -> Option<Log> {
    known(from)?;
    let numbers = |row: &Compound| Some((player_of(row)?, long(row, "number")?));
    Some(Log {
        seen: list(from, "seen", numbers)?,
        work: list(from, "work", |row| {
            Some(Work {
                player: player_of(row)?,
                number: long(row, "number")?,
                pos: pos_of(row)?,
            })
        })?,
        missing: list(from, "missing", numbers)?,
    })
}

/// In the player's file.
static LEDGER: AttachmentType<Ledger> = AttachmentType {
    namespace: "underforge",
    name: "bay_ledger",
    default: Ledger::default,
    codec: Some(AttachmentCodec {
        encode: |ledger| Ok(write_ledger(ledger)),
        decode: |saved| read_ledger(saved).ok_or(AttachmentError::Decode),
    }),
    copy_on_death: true,
    sync: false,
};

/// In the chunk's file.
static LOG: AttachmentType<Log> = AttachmentType {
    namespace: "underforge",
    name: "bay_log",
    default: Log::default,
    codec: Some(AttachmentCodec {
        encode: |log| Ok(write_log(log)),
        decode: |saved| read_log(saved).ok_or(AttachmentError::Decode),
    }),
    copy_on_death: false,
    sync: false,
};

fn load(
    host: &mut dyn ServerHost,
    player: u128,
    chunk: [i32; 2],
) -> Result<(Ledger, Log), AttachmentError> {
    let ledger = LEDGER.get_existing(host.attachments(), Holder::Player(player))?;
    let log = LOG.get_existing(host.attachments(), Holder::Chunk(chunk))?;
    Ok((ledger.unwrap_or_default(), log.unwrap_or_default()))
}

fn save(
    host: &mut dyn ServerHost,
    player: u128,
    chunk: [i32; 2],
    ledger: Ledger,
    log: Log,
) -> Result<(), AttachmentError> {
    LEDGER.set(host.attachments(), Holder::Player(player), ledger)?;
    LOG.set(host.attachments(), Holder::Chunk(chunk), log)
}

/// The beats of a cord. `None` if a newer version wrote them, or they are damaged.
pub fn beats(cord: &ItemStack) -> Option<u32> {
    let data = cord.components().map(|c| c.as_nbt());
    let data = data.and_then(|data| data.get(&"minecraft:custom_data".into()));
    let Some(Tag::Compound(data)) = data else {
        return Some(0);
    };
    match data.get(&CORD.into()) {
        None => Some(0),
        Some(Tag::Compound(cord)) => {
            known(cord)?;
            whole(cord, "beats")?.try_into().ok()
        }
        Some(_) => None,
    }
}

/// Keeps what others stored on the same item.
pub fn set_beats(cord: &mut ItemStack, beats: u32) -> bool {
    let name = "minecraft:custom_data";
    let old = cord.components().map(|c| c.as_nbt());
    let mut data = match old.and_then(|data| data.get(&name.into())) {
        Some(Tag::Compound(data)) => data.clone(),
        _ => Compound::new(),
    };
    let saved = tags([
        ("version", Tag::Int(VERSION)),
        ("beats", Tag::Int(beats as i32)),
    ]);
    data.insert(CORD.into(), Tag::Compound(saved));
    cord.apply_components(&tags([(name, Tag::Compound(data))]))
        .is_ok()
}

/// Changes the beats of the cord at `place` as part of `tx`. More than a cord gathers by itself is
/// allowed, so that beats given back are never lost.
fn change_beats(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    place: ItemPlace,
    change: i64,
) -> Result<u32, Stop> {
    let cord = place.stack(host).ok_or(Stop::Failed)?;
    let has = beats(&cord).ok_or(Stop::Newer)?;
    let left = u32::try_from(i64::from(has) + change).map_err(|_| Stop::Beats(has))?;
    let mut written = false;
    let edited = place.edit(host, tx, |cord| written = set_beats(cord, left));
    match edited && written {
        true => Ok(left),
        false => Err(Stop::Failed),
    }
}

/// Gives a lost payment back, whole or not at all. Beats go to any cord that the player carries.
pub fn refund(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    player: u128,
    cost: &Cost,
    cords: &[&str],
) -> bool {
    for (id, count) in &cost.items {
        let Some(item) = work::item(host, id) else {
            return false;
        };
        if give(host, tx, player, item, *count, None) != *count {
            return false;
        }
    }
    cost.beats == 0
        || find_cord(host, player, cords)
            .is_some_and(|cord| change_beats(host, tx, cord, cost.beats.into()).is_ok())
}

fn find_cord(host: &mut dyn ServerHost, player: u128, cords: &[&str]) -> Option<ItemPlace> {
    work::slots(player).find(|place| {
        let stack = place.stack(host);
        stack.is_some_and(|stack| {
            cords.contains(&stack.item().id(host).as_str()) && beats(&stack).is_some()
        })
    })
}

fn place_of(spot: Spot) -> Place {
    match spot {
        Spot::Seam(i) => Place::Seam(i),
        Spot::Anchor(i) => Place::Anchor(i),
    }
}

fn spot_of(place: Place) -> Spot {
    match place {
        Place::Seam(i) => Spot::Seam(i),
        Place::Anchor(i) => Spot::Anchor(i),
    }
}

const PRESSURES: [(Pressure, &str); 3] = [
    (Pressure::Quiet, "quiet"),
    (Pressure::Raised, "raised"),
    (Pressure::Jammed, "jammed"),
];

impl Blocks {
    fn cell(&self, host: &dyn Host, level: LevelRef, pos: Pos) -> Option<Cell> {
        let block = level.block(host, pos)?;
        Some(if block == self.seam {
            let shown = level.block_property(host, pos, PRESSURE)?;
            let found = PRESSURES.iter().find(|(_, name)| *name == shown);
            Cell::Seam(found.map_or(Pressure::Quiet, |(pressure, _)| *pressure))
        } else if block == self.anchor {
            Cell::Anchor
        } else if block == self.brace {
            Cell::Brace
        } else if block.id(host).ends_with("air") {
            Cell::Open
        } else {
            Cell::Other
        })
    }

    /// `None` if any part of the bay is not loaded. Asking never loads it.
    fn face(&self, host: &dyn Host, level: LevelRef, bay: Bay) -> Option<Face> {
        let mut face = Face {
            seams: [Cell::Open; 9],
            anchors: [Cell::Open; 2],
            hung: [false; 9],
        };
        for spot in Bay::spots() {
            let cell = self.cell(host, level, bay.pos(spot))?;
            match place_of(spot) {
                Place::Seam(i) => face.seams[i] = cell,
                Place::Anchor(i) => face.anchors[i] = cell,
            }
        }
        Some(face)
    }

    /// Marks the blocks that carry something on one of their sides.
    fn hang(&self, host: &dyn Host, level: LevelRef, bay: Bay, face: &mut Face) -> Option<()> {
        const SIDES: [(&str, Pos); 6] = [
            ("east", [1, 0, 0]),
            ("west", [-1, 0, 0]),
            ("up", [0, 1, 0]),
            ("down", [0, -1, 0]),
            ("south", [0, 0, 1]),
            ("north", [0, 0, -1]),
        ];
        for i in 0..9 {
            let at = bay.pos(Spot::Seam(i));
            for (name, side) in SIDES {
                let next = [0, 1, 2].map(|axis| at[axis] + side[axis]);
                level.block(host, next)?;
                // What hangs on a block faces away from it.
                let facing = level.block_property(host, next, "facing");
                face.hung[i] |= facing.is_some_and(|facing| facing == name);
            }
        }
        Some(())
    }

    fn state(&self, host: &dyn Host, cell: Cell) -> Option<BlockState> {
        let states = host.block_states();
        let of = |block| BlockState::of(&states, block, &[]).ok();
        match cell {
            Cell::Anchor => of(self.anchor),
            Cell::Brace => of(self.brace),
            Cell::Open => of(host.block_key("minecraft:air")?),
            Cell::Seam(pressure) => {
                let name = PRESSURES.iter().find(|(p, _)| *p == pressure)?.1;
                of(self.seam)?.with(&states, PRESSURE, name).ok()
            }
            Cell::Other => None,
        }
    }

    /// Writes the edits. `false` if the game refused the first one, so that nothing changed.
    fn write(&self, host: &mut dyn ServerHost, level: LevelRef, bay: Bay, edits: &[Edit]) -> bool {
        let states: Option<Vec<_>> = edits.iter().map(|e| self.state(host, e.to)).collect();
        let Some(states) = states else {
            return false;
        };
        let flags = BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS;
        for (n, (edit, state)) in edits.iter().zip(states).enumerate() {
            let pos = bay.pos(spot_of(edit.place));
            let old = level.block_state(host, pos);
            let done = level.set_block(host, pos, state, flags);
            if !matches!(done, Ok(true)) {
                eprintln!("Underforge: the game refused a block at {pos:?}: {done:?}");
                if n == 0 {
                    return false;
                }
            }
            if let (Cell::Open, Some(old)) = (edit.to, old) {
                let _ = level.block_break_effect(host, pos, old); // Only for the eye.
            }
        }
        true
    }
}

fn near(host: &dyn Host, player: PlayerRef, pos: Pos) -> bool {
    let from = player.entity().position(host);
    from.is_some_and(|from| {
        let square: f64 = (0..3)
            .map(|axis| (from[axis] - f64::from(pos[axis]) - 0.5).powi(2))
            .sum();
        square <= REACH * REACH
    })
}

/// The player in our Overworld.
fn present(host: &dyn ServerHost, player: u128) -> Option<(PlayerRef, LevelRef)> {
    let (player, level) = player_in(host, player)?;
    (host.level(OVERWORLD) == Some(level) && is_ours(host)).then_some((player, level))
}

fn main_hand(host: &mut dyn ServerHost, player: PlayerRef) -> Option<(ItemPlace, ItemStack)> {
    let place = ItemPlace::PlayerSlot {
        player: player.uuid(),
        slot: player.selected_slot(host)?.try_into().ok()?,
    };
    let stack = place.stack(host)?;
    Some((place, stack))
}

impl Bays {
    pub fn register(
        r: &mut dyn Registrar,
        rules: Rules,
        tables: Tables,
        clicks: Arc<Clicks>,
        hums: Arc<Hums>,
    ) -> Self {
        let blocks = Blocks {
            seam: r.block_key("underforge:seam"),
            anchor: r.block_key("underforge:anchor"),
            brace: r.block_key("underforge:brace"),
        };
        Self {
            rules,
            tables,
            blocks,
            clicks,
            hums,
            queue: Mutex::default(),
            warnings: Mutex::default(),
            held: Mutex::default(),
            traces: Mutex::default(),
            answered: Mutex::default(),
            settled: Mutex::default(),
        }
    }

    pub fn forget(&self, player: u128) {
        lock(&self.queue).forget(player);
        lock(&self.warnings).forget(player);
        lock(&self.held).remove(&player);
        lock(&self.traces).remove(&player);
        lock(&self.answered).remove(&player);
        lock(&self.settled).retain(|(other, _)| *other != player);
    }

    fn tool(&self, id: &str) -> Option<(&'static Tool, BayCut)> {
        let tool = self.tables.tools.iter().find(|tool| tool.id == id)?;
        Some((tool, tool.bay?))
    }

    /// Ids of the tools that keep beats.
    fn cords(&self) -> Vec<&'static str> {
        let tools = self.tables.tools.iter();
        tools.filter(|t| t.charge.is_some()).map(|t| t.id).collect()
    }

    /// The recipe for a brace. It has no item, so the usual check for stacks covers its inputs.
    fn brace(&self, host: &dyn Host) -> Option<Recipe> {
        let all = host.recipes_of_type(RECIPES);
        all.iter().find_map(|file| {
            let recipe = Recipe::read(&work::value(&file.json), &self.tables).ok()?;
            let ours = recipe.station == Station::Anchor && recipe.result.id == "underforge:brace";
            ours.then_some(recipe)
        })
    }

    fn ask(&self, player: u128, bay: Bay, ask: Ask, at: Pos) {
        lock(&self.queue).push(player, Order { bay, ask, at });
    }

    // Asking.

    /// A click on a block. Anything that is not named here goes on as usual, so that players can
    /// build against rock and braces.
    pub fn use_block(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RightClickBlockEvent<'_>,
    ) -> Flow {
        let click = event.click;
        let Some((player, level)) = present(host, click.player) else {
            return Flow::Continue;
        };
        let now = level.game_time(host).unwrap_or(0);
        if click.hand != Hand::Main {
            let last = lock(&self.answered).get(&click.player).copied();
            return match last.is_some_and(|last| (0..=2).contains(&(now - last))) {
                true => {
                    *event.cancellation_result = InteractionResult::Consume;
                    Flow::Cancel
                }
                false => Flow::Continue,
            };
        }
        let answer = match Bay::find(click.pos) {
            Some((bay, spot)) => self.use_bay(host, player, level, click, bay, spot, now),
            None => None,
        };
        let answer = answer.or_else(|| self.use_treadle(host, player, level, click, now));
        let answer = answer.or_else(|| self.listen(host, player, level, click, now));
        let Some(answer) = answer else {
            return Flow::Continue;
        };
        self.clicks.block(host, click);
        lock(&self.answered).insert(click.player, now);
        *event.cancellation_result = answer;
        Flow::Cancel
    }

    /// Keeps up `held` and says how far it is.
    fn hold(
        &self,
        host: &mut dyn ServerHost,
        player: PlayerRef,
        held: Held,
        now: i64,
        ticks: u32,
        progress: impl FnOnce(u64) -> (&'static str, Vec<Text>),
    ) -> Stroking {
        let now = now.try_into().unwrap_or(0);
        let state = {
            let mut all = lock(&self.held);
            let (what, stroke) = all
                .entry(player.uuid())
                .or_insert((held, Stroke::begin(now)));
            if *what != held {
                (*what, *stroke) = (held, Stroke::begin(now));
            }
            stroke.keep(now, ticks)
        };
        if let Stroking::Going(done) = state
            && (done.is_multiple_of(20) || done < 4)
        {
            let (key, arguments) = progress(done / 20);
            say(host, player, key, arguments);
        }
        state
    }

    #[allow(clippy::too_many_arguments)]
    fn use_bay(
        &self,
        host: &mut dyn ServerHost,
        player: PlayerRef,
        level: LevelRef,
        click: &BlockClick<'_>,
        bay: Bay,
        spot: Spot,
        now: i64,
    ) -> Option<InteractionResult> {
        let cell = self.blocks.cell(host, level, click.pos)?;
        if !matches!(cell, Cell::Seam(_) | Cell::Anchor | Cell::Brace) {
            return None;
        }
        let held = click.stack.map(|stack| stack.item().id(host));
        let tool = held.as_deref().and_then(|id| self.tool(id));
        let cord = tool.filter(|(_, cut)| cut.block.is_none());
        let recipe = self.brace(host);
        let part = |id: &str| {
            let mut inputs = recipe.iter().flat_map(|recipe| &recipe.inputs);
            inputs.any(|input| input.id == id)
        };
        let seating = cell == Cell::Anchor && held.as_deref().is_none_or(part);
        if held.is_some() && cord.is_none() && !seating {
            return None;
        }
        let Some(face) = self.blocks.face(host, level, bay) else {
            say(host, player, "underforge.bay.unloaded", vec![]);
            return Some(InteractionResult::Consume);
        };
        if let (Cell::Brace, Spot::Anchor(i), Some((tool, cut))) = (cell, spot, cord) {
            self.trace(host, player, bay, i, (tool, cut), click, &face, now);
            return Some(InteractionResult::SuccessServer);
        }
        if let (true, Spot::Anchor(i)) = (seating, spot) {
            let recipe = recipe?;
            let ready = match plan(&face, Step::Seat(i)) {
                Err(refusal) => Err(Stop::Refused(refusal)),
                Ok(_) => check(host, player.uuid(), &recipe).map_err(Stop::Pack),
            };
            if let Err(stop) = ready {
                self.explain(host, player, bay, stop);
                return Some(InteractionResult::Consume);
            }
            let progress = |done| {
                let time = vec![number(done), seconds(recipe.time.into())];
                ("underforge.bay.seating", time)
            };
            let held = Held::Seat(bay, i);
            if self.hold(host, player, held, now, recipe.time, progress) == Stroking::Done {
                self.ask(player.uuid(), bay, Ask::Seat(i), click.pos);
            }
            return Some(InteractionResult::SuccessServer);
        }
        let key = if face.finished() {
            "underforge.bay.finished"
        } else if face.jammed() {
            "underforge.bay.jammed"
        } else if face.braced() {
            "underforge.bay.braced"
        } else if cell == Cell::Brace {
            "underforge.bay.has_brace"
        } else {
            "underforge.bay.pressure"
        };
        say(host, player, key, vec![]);
        Some(InteractionResult::Consume)
    }

    /// A cord goes from one brace to the other.
    #[allow(clippy::too_many_arguments)]
    fn trace(
        &self,
        host: &mut dyn ServerHost,
        player: PlayerRef,
        bay: Bay,
        brace: usize,
        (tool, cut): (&'static Tool, BayCut),
        click: &BlockClick<'_>,
        face: &Face,
        now: i64,
    ) {
        let has = click.stack.and_then(beats);
        let stop = match (plan(face, Step::Cut(Line::Strip { from: brace })), has) {
            (_, None) => Some(Stop::Newer),
            // What hangs or stands on this strip may be clear of the one from the other side.
            (Err(refusal), _) if !matches!(refusal, Refusal::Blocked(_)) => {
                Some(Stop::Refused(refusal))
            }
            (_, Some(has)) if has < cut.beats => Some(Stop::Beats(has)),
            _ => None,
        };
        if let Some(stop) = stop {
            return self.explain(host, player, bay, stop);
        }
        let first = {
            let mut traces = lock(&self.traces);
            let old = traces.remove(&player.uuid());
            let fits = |old: &Trace| {
                old.bay == bay && old.from != brace && (0..=TRACE).contains(&(now - old.at))
            };
            let first = old.filter(fits).map(|old| old.from);
            if first.is_none() {
                let trace = Trace {
                    bay,
                    from: brace,
                    at: now,
                };
                traces.insert(player.uuid(), trace);
            }
            first
        };
        match first {
            Some(from) => {
                let line = match cut.line {
                    BayLine::Row => Line::Row,
                    BayLine::Strip => Line::Strip { from },
                };
                self.ask(player.uuid(), bay, Ask::Cut(line, tool), click.pos);
            }
            None => {
                let arguments = vec![number(has.unwrap_or(0)), number(cut.beats)];
                say(host, player, "underforge.bay.trace", arguments);
            }
        }
    }

    /// The nearest bay with rock in it, no further from `pos` than the rules allow.
    fn bay_near(&self, host: &dyn Host, level: LevelRef, pos: Pos) -> Option<(Bay, Option<Face>)> {
        let far = |bay: Bay| {
            let blocks = (0..9).map(|i| bay.pos(Spot::Seam(i)));
            let far = blocks.map(|at| (0..3).map(|i| at[i].abs_diff(pos[i])).max());
            far.min().flatten().unwrap_or(u32::MAX)
        };
        let mut near: Vec<_> = Bay::all().map(|bay| (far(bay), bay)).collect();
        near.retain(|(far, _)| *far <= self.rules.bay_reach);
        near.sort_by_key(|(far, bay)| (*far, bay.index()));
        near.into_iter()
            .map(|(_, bay)| (bay, self.blocks.face(host, level, bay)))
            .find(|(_, face)| face.is_none_or(|face| !face.finished()))
    }

    /// A stroke makes the rock loud, with or without a bay to cut.
    fn use_treadle(
        &self,
        host: &mut dyn ServerHost,
        player: PlayerRef,
        level: LevelRef,
        click: &BlockClick<'_>,
        now: i64,
    ) -> Option<InteractionResult> {
        let block = level.block(host, click.pos)?.id(host);
        let mut tools = self.tables.tools.iter();
        let (tool, cut) = tools.find_map(|tool| {
            let cut = tool.bay.filter(|bay| bay.block == Some(block.as_str()))?;
            Some((tool, cut))
        })?;
        match click.stack {
            None => {
                let name = work::item(host, tool.id).map(|item| item_name(host, item));
                let name = name.into_iter().collect();
                say(host, player, "underforge.bay.no_tool", name);
                return Some(InteractionResult::Consume);
            }
            Some(stack) if stack.item().id(host) != tool.id => return None,
            Some(_) => {}
        }
        let line = match cut.line {
            BayLine::Row => Line::Row,
            BayLine::Strip => Line::Strip { from: 0 },
        };
        let near = self.bay_near(host, level, click.pos).map(|(bay, face)| {
            let ready = match face {
                None => Err(Stop::Unloaded),
                Some(mut face) => match self.blocks.hang(host, level, bay, &mut face) {
                    None => Err(Stop::Unloaded),
                    Some(()) => plan(&face, Step::Cut(line)).map_err(Stop::Refused),
                },
            };
            (bay, ready)
        });
        let progress = |done| {
            let time = vec![number(done), seconds(cut.ticks.into())];
            ("underforge.bay.treadling", time)
        };
        let held = Held::Treadle(click.pos);
        let state = self.hold(host, player, held, now, cut.ticks, progress);
        if state == Stroking::Done {
            let place = (level.dimension_id(), click.pos);
            let ticks = now.try_into().unwrap_or(0);
            self.hums.stroke(place, ticks, &self.rules);
            let time = vec![seconds(self.rules.hum_time.into())];
            say(host, player, "underforge.hum.loud", time);
        }
        match near {
            Some((bay, Ok(_))) if state == Stroking::Done => {
                self.ask(player.uuid(), bay, Ask::Cut(line, tool), click.pos);
            }
            // One click is enough to learn why nothing will be cut. Somebody who holds on after a cut
            // is told halfway, between the messages of the strokes.
            Some((bay, Err(stop))) if matches!(state, Stroking::Going(0..4 | 40..60)) => {
                self.explain(host, player, bay, stop);
            }
            _ => {}
        }
        Some(InteractionResult::SuccessServer)
    }

    /// A cord held against plain rock gathers beats. Loud rock makes no difference to it yet.
    fn listen(
        &self,
        host: &mut dyn ServerHost,
        player: PlayerRef,
        level: LevelRef,
        click: &BlockClick<'_>,
        now: i64,
    ) -> Option<InteractionResult> {
        let id = click.stack?.item().id(host);
        let charge = self.tables.tools.iter().find(|t| t.id == id)?.charge?;
        let block = level.block(host, click.pos)?;
        if !host.block_in_tag(block, ROCK)? {
            return None;
        }
        let Some(has) = beats(click.stack?) else {
            say(host, player, "underforge.bay.newer", vec![]);
            return Some(InteractionResult::Consume);
        };
        let full = |has: u32| vec![number(has), number(charge.holds)];
        if has >= charge.holds {
            say(host, player, "underforge.bay.charged", full(has));
            return Some(InteractionResult::Consume);
        }
        let progress = |done| {
            let time = vec![
                number(done),
                seconds(charge.ticks.into()),
                number(charge.gain),
            ];
            ("underforge.bay.listening", time)
        };
        if self.hold(host, player, Held::Listen, now, charge.ticks, progress) == Stroking::Done {
            let gain = charge.gain.min(charge.holds - has);
            let (place, _) = main_hand(host, player)?;
            let changed =
                host.transaction(|host, tx| change_beats(host, tx, place, i64::from(gain)));
            match changed {
                Ok(has) => say(host, player, "underforge.bay.charged", full(has)),
                Err(_) => eprintln!("Underforge: the game refused the beats of a cord"),
            }
        }
        Some(InteractionResult::SuccessServer)
    }

    /// A finished break of a block. Only braced rock breaks; everything else about a bay is a step.
    pub fn break_block(&self, host: &mut dyn ServerHost, event: &BreakBlockEvent<'_>) -> Flow {
        let Some((bay, spot)) = Bay::find(event.pos) else {
            return Flow::Continue;
        };
        if host.dimension() != OVERWORLD || !is_ours(host) {
            return Flow::Continue;
        }
        let Some(level) = host.level(OVERWORLD) else {
            return Flow::Continue;
        };
        let cell = self.blocks.cell(host, level, event.pos);
        if !matches!(cell, Some(Cell::Seam(_) | Cell::Anchor | Cell::Brace)) {
            return Flow::Continue;
        }
        let player = host.players().acting_player();
        let Some(face) = self.blocks.face(host, level, bay) else {
            if let Some(player) = player {
                self.explain(host, player, bay, Stop::Unloaded);
            }
            return Flow::Cancel;
        };
        let ask = match spot {
            _ if face.finished() => return Flow::Continue,
            Spot::Seam(_) if face.jammed() => Ask::Clear,
            Spot::Seam(_) if face.braced() => return Flow::Continue,
            Spot::Seam(_) => Ask::Try,
            Spot::Anchor(i) if face.anchors[i] == Cell::Brace => Ask::Unseat(i),
            Spot::Anchor(_) => {
                if let Some(player) = player {
                    say(host, player, "underforge.bay.anchor_needed", vec![]);
                }
                return Flow::Cancel;
            }
        };
        if let Some(player) = player {
            self.ask(player.uuid(), bay, ask, event.pos);
        }
        Flow::Cancel
    }

    /// An explosion opens no bay and takes no brace from one.
    pub fn keep_from_exploding(&self, host: &dyn Host, event: &mut ExplosionDetonateEvent<'_>) {
        if event.dimension != OVERWORLD || !is_ours(host) {
            return;
        }
        let Some(level) = host.level(OVERWORLD) else {
            return;
        };
        event.blocks.retain(|&pos| {
            let Some((bay, _)) = Bay::find(pos) else {
                return true;
            };
            let cell = self.blocks.cell(host, level, pos);
            let finished = |face: Face| face.finished();
            !matches!(cell, Some(Cell::Seam(_) | Cell::Anchor | Cell::Brace))
                || self.blocks.face(host, level, bay).is_some_and(finished)
        });
    }

    // Doing.

    /// The start of the Overworld's tick, the only time at which chunks can be written by name.
    pub fn tick(&self, host: &mut dyn ServerHost) {
        if host.dimension() != OVERWORLD || !is_ours(host) {
            return;
        }
        let Some(level) = host.level(OVERWORLD) else {
            return;
        };
        if level.game_time(host).unwrap_or(0) % SETTLE == 0 {
            self.settle_all(host, level);
        }
        let next = lock(&self.queue).pop();
        if let Some((player, order)) = next {
            let Some((player, _)) = present(host, player) else {
                return;
            };
            if let Err(stop) = self.run(host, player, level, order) {
                self.explain(host, player, order.bay, stop);
            }
        }
    }

    /// Does one step, if it is still possible. Paying and changing the world happen together.
    fn run(
        &self,
        host: &mut dyn ServerHost,
        player: PlayerRef,
        level: LevelRef,
        Order { bay, ask, at }: Order,
    ) -> Result<(), Stop> {
        if !near(host, player, at) {
            return Ok(());
        }
        let uuid = player.uuid();
        let now = level.game_time(host).and_then(|now| now.try_into().ok());
        let now = now.ok_or(Stop::Unloaded)?;
        let mut face = self.blocks.face(host, level, bay).ok_or(Stop::Unloaded)?;
        let step = match ask {
            // Somebody braced or jammed it since.
            Ask::Try if face.braced() => return Ok(()),
            Ask::Try => lock(&self.warnings).next(uuid, bay.index(), now),
            Ask::Clear => Step::Clear,
            Ask::Seat(i) => Step::Seat(i),
            Ask::Unseat(i) => Step::Unseat(i),
            Ask::Cut(line, tool) => {
                let held = main_hand(host, player);
                if held.is_none_or(|(_, stack)| stack.item().id(host) != tool.id) {
                    return Ok(());
                }
                self.blocks
                    .hang(host, level, bay, &mut face)
                    .ok_or(Stop::Unloaded)?;
                Step::Cut(line)
            }
        };
        let edits = plan(&face, step).map_err(Stop::Refused)?;
        let after = face.with(&edits);
        let write = |host: &mut dyn ServerHost| {
            let done = self.blocks.write(host, level, bay, &edits);
            done.then_some(()).ok_or(Stop::Failed)
        };
        match (step, ask) {
            (Step::Warn, _) => {
                if !edits.is_empty() {
                    write(host)?;
                }
                lock(&self.warnings).warned(uuid, bay.index(), now);
                say(host, player, "underforge.bay.warn", vec![]);
            }
            (Step::Jam | Step::Clear, _) => {
                write(host)?;
                lock(&self.warnings).reset(bay.index());
                let key = match step {
                    Step::Jam => "underforge.bay.jam",
                    _ => "underforge.bay.cleared",
                };
                say(host, player, key, vec![]);
            }
            (Step::Unseat(_), _) => {
                write(host)?;
                say(host, player, "underforge.bay.unseated", vec![]);
            }
            (Step::Seat(i), _) => {
                let recipe = self.brace(host).ok_or(Stop::Failed)?;
                check(host, uuid, &recipe).map_err(Stop::Pack)?;
                let items = recipe.inputs.iter().map(|i| (i.id.clone(), i.count));
                let cost = Cost {
                    items: items.collect(),
                    beats: 0,
                };
                let pos = bay.pos(Spot::Anchor(i));
                self.settle(host, player, level, chunk_of(pos))?;
                host.transaction(|host, tx| {
                    take(host, tx, uuid, &recipe).map_err(Stop::Pack)?;
                    self.pay(host, uuid, pos, cost)?;
                    write(host)
                })?;
                if after.braced() {
                    // Two braces take the load: the lip goes back and warnings start anew.
                    let calm = after.turn(Pressure::Quiet);
                    if !calm.is_empty() {
                        self.blocks.write(host, level, bay, &calm);
                    }
                    lock(&self.warnings).reset(bay.index());
                }
                let seated = after.anchors.iter().filter(|a| **a == Cell::Brace);
                let seated = vec![number(seated.count())];
                say(host, player, "underforge.bay.seated", seated);
            }
            (Step::Cut(_), Ask::Cut(_, tool)) => {
                let price = tool.bay.map_or(0, |bay| bay.beats);
                let first = edits.first().ok_or(Stop::Failed)?;
                let mut left = 0;
                if price == 0 {
                    write(host)?;
                } else {
                    let Place::Seam(i) = first.place else {
                        return Err(Stop::Failed);
                    };
                    let pos = bay.pos(Spot::Seam(i % 3));
                    self.settle(host, player, level, chunk_of(pos))?;
                    let (cord, _) = main_hand(host, player).ok_or(Stop::Failed)?;
                    left = host.transaction(|host, tx| {
                        let left = change_beats(host, tx, cord, -i64::from(price))?;
                        let cost = Cost {
                            items: vec![],
                            beats: price,
                        };
                        self.pay(host, uuid, pos, cost)?;
                        write(host)?;
                        Ok::<_, Stop>(left)
                    })?;
                }
                match tool.charge {
                    Some(charge) => {
                        let left = vec![number(left), number(charge.holds)];
                        say(host, player, "underforge.bay.strips", left);
                    }
                    None => {
                        let open = vec![number(after.open_rows())];
                        say(host, player, "underforge.bay.rows", open);
                    }
                }
            }
            (Step::Cut(_), _) => {}
        }
        Ok(())
    }

    /// Writes a payment into both files. The caller takes the cost in the same transaction.
    fn pay(
        &self,
        host: &mut dyn ServerHost,
        player: u128,
        pos: Pos,
        cost: Cost,
    ) -> Result<(), Stop> {
        let chunk = chunk_of(pos);
        let (mut ledger, mut log) = load(host, player, chunk)?;
        let clock = SystemTime::now().duration_since(UNIX_EPOCH);
        let clock = clock.map_or(0, |time| time.as_millis() as i64);
        ledger.pay(&mut log, player, clock, pos, cost);
        Ok(save(host, player, chunk, ledger, log)?)
    }

    /// Compares files for players who came, and for chunks that were loaded, since the last time.
    fn settle_all(&self, host: &mut dyn ServerHost, level: LevelRef) {
        let mut chunks: Vec<_> = Bay::all()
            .flat_map(|bay| Bay::spots().map(move |spot| chunk_of(bay.pos(spot))))
            .collect();
        chunks.sort_unstable();
        chunks.dedup();
        for player in level.online_players(host).unwrap_or_default() {
            for &chunk in &chunks {
                let known = lock(&self.settled).contains(&(player.uuid(), chunk));
                let middle = [chunk[0] * 16, super::terrain::LANDING[1], chunk[1] * 16];
                if !known && level.is_loaded(host, middle) {
                    // A newer version stays as it is; it is named when somebody works here.
                    let _ = self.settle(host, player, level, chunk);
                }
            }
        }
    }

    /// Puts right what a crash parted between this player and this chunk.
    fn settle(
        &self,
        host: &mut dyn ServerHost,
        player: PlayerRef,
        level: LevelRef,
        chunk: [i32; 2],
    ) -> Result<(), Stop> {
        let uuid = player.uuid();
        if lock(&self.settled).contains(&(uuid, chunk)) {
            return Ok(());
        }
        let (ledger, log) = load(host, uuid, chunk)?;
        let found = ledger.compare(&log, uuid, chunk);
        let cords = self.cords();
        let mut waiting = false;
        for payment in found.lost {
            let done = host.transaction(|host, tx| {
                if !refund(host, tx, uuid, &payment.cost, &cords) {
                    return Err(Stop::Failed);
                }
                let (mut ledger, mut log) = load(host, uuid, chunk)?;
                ledger.refunded(&mut log, uuid, payment.number);
                Ok(save(host, uuid, chunk, ledger, log)?)
            });
            if done.is_err() {
                waiting = true; // For room in the pack, or for a cord.
                continue;
            }
            eprintln!("Underforge: gave back a lost payment for {:?}", payment.pos);
            say(host, player, "underforge.bay.refund", vec![]);
        }
        for work in found.unpaid {
            self.undo(host, player, level, &work, &cords)?;
        }
        if !waiting {
            lock(&self.settled).insert((uuid, chunk));
        }
        Ok(())
    }

    /// Takes back a brace that was never paid for. A strip cannot be closed again without covering
    /// what stands there now, so its beats are collected if the player still carries them.
    fn undo(
        &self,
        host: &mut dyn ServerHost,
        player: PlayerRef,
        level: LevelRef,
        work: &Work,
        cords: &[&str],
    ) -> Result<(), Stop> {
        let Some((bay, spot)) = Bay::find(work.pos) else {
            return Ok(());
        };
        let chunk = chunk_of(work.pos);
        let here = self.blocks.cell(host, level, work.pos);
        let edit = match (spot, here) {
            (_, None) => return Err(Stop::Unloaded),
            (Spot::Anchor(i), Some(Cell::Brace)) => Some(Edit {
                place: Place::Anchor(i),
                to: Cell::Anchor,
            }),
            _ => None,
        };
        host.transaction(|host, tx| {
            if let Spot::Seam(_) = spot {
                let tools = self.tables.tools.iter().filter_map(|tool| tool.bay);
                let price = tools.map(|cut| cut.beats).max().unwrap_or(0);
                let cord = find_cord(host, player.uuid(), cords);
                let paid = cord.map(|cord| change_beats(host, tx, cord, -i64::from(price)));
                let paid = matches!(paid, Some(Ok(_)));
                eprintln!(
                    "Underforge: strip at {:?} was not paid for; collected: {paid}",
                    work.pos
                );
            }
            let (_, mut log) = load(host, player.uuid(), chunk)?;
            log.cleared(work);
            LOG.set(host.attachments(), Holder::Chunk(chunk), log)?;
            match edit {
                Some(edit) if !self.blocks.write(host, level, bay, &[edit]) => Err(Stop::Failed),
                _ => Ok(()),
            }
        })?;
        if edit.is_some() {
            eprintln!("Underforge: brace at {:?} was not paid for", work.pos);
            say(host, player, "underforge.bay.undone", vec![]);
        }
        Ok(())
    }

    fn explain(&self, host: &mut dyn ServerHost, player: PlayerRef, bay: Bay, stop: Stop) {
        let (key, arguments) = match stop {
            Stop::Unloaded => ("unloaded", vec![]),
            Stop::Newer => ("newer", vec![]),
            Stop::Beats(has) => {
                let mut tools = self.tables.tools.iter().filter_map(|tool| tool.bay);
                let price = tools.find(|cut| cut.beats > 0).map_or(0, |cut| cut.beats);
                ("no_beats", vec![number(has), number(price)])
            }
            Stop::Pack(refusal) => return work::refuse(host, player, refusal),
            Stop::Failed => return,
            Stop::Refused(refusal) => match refusal {
                Refusal::Finished => ("finished", vec![]),
                Refusal::Jammed => ("jammed", vec![]),
                Refusal::Unbraced => ("pressure", vec![]),
                Refusal::NoAnchor => ("has_brace", vec![]),
                Refusal::Blocked(i) => ("blocked", vec![self.blocker(host, bay, i)]),
                // Somebody else was faster.
                Refusal::NotJammed | Refusal::NoBrace => return,
            },
        };
        say(host, player, &format!("underforge.bay.{key}"), arguments);
    }

    /// The name of what stands at this place of a bay, or hangs on it.
    fn blocker(&self, host: &dyn Host, bay: Bay, seam: usize) -> Text {
        let pos = bay.pos(Spot::Seam(seam));
        let level = host.level(OVERWORLD);
        let block = level.and_then(|level| level.block(host, pos));
        match block {
            Some(block) if block != self.blocks.seam => {
                let id = block.id(host).replace(':', ".");
                Text::translate(format!("block.{id}"), vec![])
            }
            _ => Text::translate("underforge.bay.hanging", vec![]),
        }
    }
}
