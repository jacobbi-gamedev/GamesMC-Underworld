//! Power and fluid networks. Each medium has its own block lookup, grids and storage type.
//! `networks::grid` works out what is joined and when there is work. This file only listens to the
//! game, reads and writes the data of stores, and answers players.
use super::content::definitions::{Medium, Power, PowerWork, Rules};
use super::gather::{lock, number, say};
use super::networks::grid::{Bank, Chunk, Grid, Part, Pos, Seen, Site};
use mod_api::{
    BlockEntityCollectComponentsEvent, BlockEntityOnLoadEvent, BlockEntityPart, BlockKey,
    BlockPart, ChunkLoadEvent, ChunkUnloadEvent, Command, Compound, Flow, HostSide,
    HostTransaction, InteractionResult, LevelRef, LevelSide, LevelUnloadEvent,
    OnBlockStateChangeEvent, Registrar, RunModCommandEvent, ServerHost, Tag, Text,
    UseWithoutItemEvent,
};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

const VERSION: i32 = 1;
/// Saved with every store, so it never changes.
fn store(medium: Medium) -> &'static str {
    match medium {
        Medium::Power => "underforge:store",
        Medium::Dew => "underforge:dew_tank",
        Medium::Brine => "underforge:brine_tank",
    }
}
/// Ticks between two rounds of making.
const BEAT: i64 = 20;
/// Blocks looked at in one tick and level while networks are worked out.
const LOOKS_PER_TICK: usize = 4096;

/// What happened in the level of that name.
enum Event {
    Changed(String, Pos),
    Loaded(String, Chunk),
    Unloaded(String, Chunk),
    Closed(String),
}

/// What a store's data says.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Saved {
    Amount(u64),
    /// From a newer version, or damaged. It must stay as it is.
    Unknown,
}

pub fn read(data: &Compound) -> Saved {
    read_for(Medium::Power, data)
}

pub fn read_for(medium: Medium, data: &Compound) -> Saved {
    // A brand new block has no fields. Only pre-existing power saves may
    // carry stock without a fluid identity.
    match data.get(&"fluid".into()) {
        None if medium == Medium::Power || !data.contains_key(&"amount".into()) => {}
        Some(Tag::String(id)) if medium != Medium::Power && *id == store(medium).into() => {}
        _ => return Saved::Unknown,
    }
    match (data.get(&"version".into()), data.get(&"amount".into())) {
        (None, None) => Saved::Amount(0),
        (Some(Tag::Int(VERSION)), Some(Tag::Long(amount))) => {
            u64::try_from(*amount).map_or(Saved::Unknown, Saved::Amount)
        }
        _ => Saved::Unknown,
    }
}

/// Keeps what others stored in the same data.
pub fn write(data: Compound, amount: u64) -> Compound {
    write_for(Medium::Power, data, amount)
}

pub fn write_for(medium: Medium, mut data: Compound, amount: u64) -> Compound {
    if medium != Medium::Power {
        data.insert("fluid".into(), Tag::String(store(medium).into()));
    }
    // A limit fits in an `i32`, so the sum of an amount and what it takes in fits as well.
    let amount = Tag::Long(amount.try_into().unwrap_or(i64::MAX));
    data.insert("version".into(), Tag::Int(VERSION));
    data.insert("amount".into(), amount);
    data
}

/// The components that a store's item carries, so that placing it brings the contents back. An
/// empty store gives a plain item. Data that this version cannot read goes along as it is.
pub fn carried(data: &Compound) -> Option<Compound> {
    carried_for(Medium::Power, data)
}

pub fn carried_for(medium: Medium, data: &Compound) -> Option<Compound> {
    if read_for(medium, data) == Saved::Amount(0) {
        return None;
    }
    let mut data = data.clone();
    data.insert("id".into(), Tag::String(store(medium).into()));
    let mut components = Compound::default();
    components.insert("minecraft:block_entity_data".into(), Tag::Compound(data));
    Some(components)
}

/// When each level last had a beat. `/tick freeze` stops the game time but not our ticks, and a
/// beat that stands still must count once.
#[derive(Default)]
pub struct Beats(BTreeMap<String, i64>);

impl Beats {
    pub fn is_new(&mut self, dimension: &str, now: i64) -> bool {
        now % BEAT == 0 && self.0.insert(dimension.to_string(), now) != Some(now)
    }
}

pub struct Lines {
    medium: Medium,
    site: Site,
    parts: HashMap<BlockKey, Part>,
    /// By the name of the level.
    grids: Mutex<BTreeMap<String, Grid>>,
    beats: Mutex<Beats>,
    /// What happened since the last tick. Hooks only add to it, because some of them run while
    /// the world is being changed.
    events: Mutex<Vec<Event>>,
}

/// The stores of one level.
struct Stores<'a> {
    medium: Medium,
    host: &'a mut dyn ServerHost,
    level: LevelRef,
    parts: &'a HashMap<BlockKey, Part>,
}

impl Bank for Stores<'_> {
    fn read(&mut self, pos: Pos) -> Option<u64> {
        // The block may have been replaced a moment ago.
        let block = self.level.block(self.host, pos)?;
        self.parts.get(&block).filter(|part| part.holds > 0)?;
        let entity = self.host.block_entity(self.level, pos)?;
        match read_for(self.medium, &entity.data(self.host)?) {
            Saved::Amount(amount) => Some(amount),
            Saved::Unknown => None,
        }
    }

    fn write(&mut self, changes: &[(Pos, u64)]) -> bool {
        let level = self.level;
        let medium = self.medium;
        let written = self.host.transaction(|host, _| {
            for (pos, amount) in changes {
                let entity = host.block_entity(level, *pos).ok_or(())?;
                let data = write_for(medium, entity.data(host).ok_or(())?, *amount);
                if !matches!(entity.replace_data_quiet(host, data), Ok(true)) {
                    return Err(());
                }
            }
            Ok(())
        });
        written.is_ok()
    }
}

pub fn parts_for(medium: Medium, power: &[Power]) -> Vec<(&'static str, Part)> {
    let part = |(kind, power): (usize, &Power)| match power.work {
        PowerWork::Make { per_tick } => Part {
            kind,
            makes: per_tick * BEAT as u32,
            holds: 0,
        },
        PowerWork::Carry => Part {
            kind,
            makes: 0,
            holds: 0,
        },
        PowerWork::Hold { capacity } => Part {
            kind,
            makes: 0,
            holds: capacity.into(),
        },
    };
    power
        .iter()
        .enumerate()
        .filter(|(_, row)| row.medium == medium)
        .map(|pair| (pair.1.id, part(pair)))
        .collect()
}

impl Lines {
    pub fn register(
        r: &mut dyn Registrar,
        rules: Rules,
        power: &'static [Power],
        medium: Medium,
    ) -> Result<Arc<Self>, String> {
        let blocks: Vec<_> = parts_for(medium, power)
            .into_iter()
            .map(|(id, part)| (r.block_key(id), id, part))
            .collect();
        let lines = Arc::new(Self {
            medium,
            site: Site {
                radius: rules.site_radius,
                full: rules.site_full,
            },
            parts: blocks.iter().map(|&(key, _, part)| (key, part)).collect(),
            grids: Mutex::default(),
            beats: Mutex::default(),
            events: Mutex::default(),
        });
        let mut stores = Vec::new();
        for (block, id, part) in blocks {
            if part.holds > 0 {
                stores.push(id);
            } else {
                r.block_part(block, Joined(lines.clone()));
            }
        }
        if !stores.is_empty() {
            let name = store(medium).trim_start_matches("underforge:");
            let kind = r.block_entity_type(name).blocks(&stores).build();
            // This also attaches the block part to every store.
            r.block_entity_part(&kind, Joined(lines.clone()))
                .map_err(|error| format!("{error:?}"))?;
        }
        Ok(lines)
    }

    fn note(&self, event: Event) {
        lock(&self.events).push(event);
    }

    pub fn chunk_load(&self, event: &ChunkLoadEvent<'_>) {
        self.note(Event::Loaded(event.dimension.to_string(), event.chunk));
    }

    pub fn chunk_unload(&self, event: &ChunkUnloadEvent<'_>) {
        self.note(Event::Unloaded(event.dimension.to_string(), event.chunk));
    }

    pub fn level_unload(&self, event: &LevelUnloadEvent<'_>) {
        self.note(Event::Closed(event.dimension.to_string()));
    }

    /// The world is saved. The next one in this process starts from nothing.
    pub fn server_stopped(&self) {
        lock(&self.events).clear();
        lock(&self.grids).clear();
        *lock(&self.beats) = Beats::default();
    }

    /// Start of the tick of one level. Only then does the game accept changes to its block entities.
    /// Without a change and without a running network this does nothing.
    pub fn tick(&self, host: &mut dyn ServerHost) {
        let events = std::mem::take(&mut *lock(&self.events));
        let mut grids = lock(&self.grids);
        for event in events {
            match event {
                Event::Changed(dimension, pos) => {
                    let grid = grids.entry(dimension);
                    grid.or_insert_with(|| Grid::new(self.site)).changed(pos);
                }
                Event::Loaded(dimension, chunk) => {
                    if let Some(grid) = grids.get_mut(&dimension) {
                        grid.chunk_loaded(chunk);
                    }
                }
                Event::Unloaded(dimension, chunk) => {
                    if let Some(grid) = grids.get_mut(&dimension) {
                        grid.chunk_unloaded(chunk);
                    }
                }
                Event::Closed(dimension) => {
                    grids.remove(&dimension);
                }
            }
        }
        let dimension = host.dimension();
        if let Some(grid) = grids.get_mut(dimension).filter(|grid| !grid.is_idle()) {
            let Some(level) = host.level(dimension) else {
                return;
            };
            grid.update(LOOKS_PER_TICK, |pos| match level.block(host, pos) {
                None => Seen::Unloaded,
                Some(block) => match self.parts.get(&block) {
                    Some(part) => Seen::Part(*part),
                    None => Seen::Other,
                },
            });
            let now = level.game_time(host);
            let beat = now.is_some_and(|now| lock(&self.beats).is_new(dimension, now));
            let parts = &self.parts;
            for pos in grid.settle(
                beat,
                &mut Stores {
                    host,
                    level,
                    parts,
                    medium: self.medium,
                },
            ) {
                eprintln!(
                    "Underforge: could not save the {} at {pos:?} in {dimension}; its line rests until one of its blocks changes",
                    if self.medium == Medium::Power {
                        "power"
                    } else {
                        "fluid"
                    }
                );
            }
        }
    }

    /// Whether `draw` may find something in the line at a position. Cheap.
    pub fn may_give(&self, dimension: &str, near: Pos) -> bool {
        let grids = lock(&self.grids);
        grids.get(dimension).is_some_and(|grid| grid.may_give(near))
    }

    /// Takes up to `amount` beats out of the line at a position, for a machine next to it, and
    /// returns what it took. Only in the tick of that level. An outer transaction that is given up
    /// brings them back.
    pub fn draw(
        &self,
        host: &mut dyn ServerHost,
        level: LevelRef,
        dimension: &str,
        near: Pos,
        amount: u32,
    ) -> u32 {
        if self.medium != Medium::Power {
            return 0;
        }
        let mut grids = lock(&self.grids);
        let Some(grid) = grids.get_mut(dimension) else {
            return 0;
        };
        let parts = &self.parts;
        // At most `amount`, so this fits.
        let mut stores = Stores {
            host,
            level,
            parts,
            medium: self.medium,
        };
        grid.draw(near, amount.into(), &mut stores) as u32
    }

    /// Shows a player what a block of a line does or holds.
    fn tell(
        &self,
        host: &mut dyn ServerHost,
        click: &mod_api::BlockClick<'_>,
    ) -> Option<InteractionResult> {
        // With something in hand the click places or uses that.
        if click.stack.is_some() {
            return None;
        }
        let player = host.player(click.player)?;
        let level = player.level(host)?;
        let pos = click.pos;
        let part = *self.parts.get(&level.block(host, pos)?)?;
        let parts = &self.parts;
        let mut stores = Stores {
            host,
            level,
            parts,
            medium: self.medium,
        };
        let (key, arguments) = if part.holds > 0 {
            match stores.read(pos) {
                Some(amount) => (
                    "underforge.power.store",
                    vec![number(amount), number(part.holds)],
                ),
                None => ("underforge.power.newer", vec![]),
            }
        } else {
            let grids = lock(&self.grids);
            let grid = grids.get(&level.dimension().id(stores.host)?);
            let line = grid.and_then(|grid| Some((grid, grid.summary(pos, &mut stores)?)));
            match line.filter(|(_, line)| line.stores > 0) {
                None => ("underforge.power.no_store", vec![]),
                Some((_, line)) if part.makes == 0 => (
                    "underforge.power.line",
                    vec![number(line.held), number(line.holds)],
                ),
                Some((_, line)) if line.held >= line.holds => ("underforge.power.full", vec![]),
                Some((grid, _)) => ("underforge.power.runs", vec![number(grid.output(pos))]),
            }
        };
        let key = match (self.medium, key) {
            (Medium::Power, _) => key,
            (_, "underforge.power.store") => "underforge.fluid.store",
            (_, "underforge.power.line") => "underforge.fluid.line",
            (_, "underforge.power.runs") => "underforge.fluid.runs",
            (_, "underforge.power.no_store") => "underforge.fluid.no_store",
            _ => key,
        };
        say(host, player, key, arguments);
        Some(InteractionResult::SuccessServer)
    }

    pub fn command() -> Command {
        Command::op("underforge power", 2)
    }

    /// `/underforge power`: how many networks there are, and what they have done since they were
    /// loaded.
    pub fn run_command(&self, host: &mut dyn ServerHost, event: &RunModCommandEvent<'_>) -> Flow {
        if event.command.literals != ["underforge", "power"] {
            return Flow::Continue;
        }
        let mut lines: Vec<String> = lock(&self.grids)
            .iter()
            .map(|(dimension, grid)| {
                let ((stores, running), work) = (grid.count(), grid.work());
                format!(
                    "{dimension}: {stores} with a store, {running} running; looked at {} blocks, shared {} times, made {}",
                    work.looked,
                    work.shared,
                    work.made
                )
            })
            .collect();
        if lines.is_empty() {
            lines.push("No power networks".to_string());
        }
        for line in lines {
            // Only the answer is at stake.
            let _ = host.commands().feedback(Text::literal(line));
        }
        Flow::Cancel
    }
}

/// Any block of a line.
struct Joined(Arc<Lines>);

#[mod_api::horizon_part]
impl BlockPart for Joined {
    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        self.0.tell(host, event.click)
    }

    /// Hears the block that goes as well as the one that comes.
    fn on_block_state_change(&self, level: LevelSide<'_>, event: &mut OnBlockStateChangeEvent) {
        if matches!(level, LevelSide::Server(_)) {
            let pos = [event.pos.x, event.pos.y, event.pos.z];
            self.0
                .note(Event::Changed(event.dimension.key().id().to_string(), pos));
        }
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Joined {
    fn block_entity_on_load(&self, host: HostSide<'_>, event: &mut BlockEntityOnLoadEvent) {
        if let HostSide::Server(host) = host
            && let Some(dimension) = event.level.dimension().id(host)
        {
            self.0.note(Event::Changed(dimension, event.pos));
        }
    }

    fn block_entity_collect_components(
        &self,
        event: &mut BlockEntityCollectComponentsEvent<'_>,
    ) -> Option<Compound> {
        carried_for(self.0.medium, &event.entity.nbt)
    }
}
