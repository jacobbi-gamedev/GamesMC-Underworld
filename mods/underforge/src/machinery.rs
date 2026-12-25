//! Machines in the world. The generated table says which blocks they are, and `machines` decides
//! what happens in them. This file only listens to the game, moves items, saves, and fetches power.
//! `machine_ui` draws the window.
use super::content::{
    definitions::{Machine, Side},
    loader::Tables,
    recipe::{Amount, Recipe as File, Station},
};
use super::gather::{Clicks, lock};
use super::machine_ui;
use super::machines::{
    Piece, Pos, Recipe, Slot, Spec, State, Status, Yard, accepts, around, turned,
};
use super::power::Lines;
use super::work::{RECIPES, item, value};
use mod_api::{
    BlockEntityCollectComponentsEvent, BlockEntityOnLoadEvent, BlockEntityPart, BlockEntityRef,
    BlockKey, BlockPart, CanPlaceItemEvent, ChunkUnloadEvent, ClientHost, Command, Compound,
    ContentsChangedEvent, Flow, Host, HostSide, HostTransaction, InteractionResult, ItemKey,
    ItemStack, LevelRef, LevelSide, LevelUnloadEvent, ModContainer, OnBlockStateChangeEvent,
    Registrar, RunModCommandEvent, Screen, ScreenDrawV2Event, ScreenEvent, ScreenTooltipEvent,
    ServerHost, Tag, TagsUpdateCause, Text, UseItemOnEvent,
};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

const VERSION: i32 = 1;
/// Saved with every machine, so it never changes.
const MACHINE: &str = "underforge:machine";
/// Ticks between two looks at the machines that are awake. Power moves in the same rhythm.
const BEAT: u32 = 20;

/// The one function that a machine may add. Of the ticks that passed since the last look it returns
/// how many count as work.
pub type Behaviour = fn(&dyn Host, LevelRef, Pos, u32) -> u32;

/// Every behaviour by the name that definitions use. `BEHAVIOURS` in `scripts/content.py` lists the
/// same names.
pub const BEHAVIOURS: &[(&str, Behaviour)] = &[];

/// What a machine can make.
#[derive(Default)]
pub struct Book {
    pub recipes: Vec<Recipe<ItemKey>>,
    /// The stack size of each product.
    sizes: HashMap<ItemKey, u32>,
}

impl Book {
    /// The usable recipes of a machine, in the order of their files.
    pub fn read(host: &dyn Host, tables: &Tables, station: &str) -> Self {
        let mut book = Self::default();
        for file in host.recipes_of_type(RECIPES).iter() {
            let Ok(recipe) = File::read(&value(&file.json), tables) else {
                continue;
            };
            if recipe.station != Station::At(station.to_string()) {
                continue;
            }
            let size = |id: &str| host.max_stack_size(item(host, id)?);
            if let Err(error) = recipe.check_stacks(size) {
                eprintln!("Underforge: recipe {} left out: {error}", file.id);
                continue;
            }
            let of = |amount: &Amount| Some((item(host, &amount.id)?, amount.count));
            let inputs: Option<Vec<_>> = recipe.inputs.iter().map(of).collect();
            if let (Some(inputs), Some(result)) = (inputs, of(&recipe.result)) {
                let size = host.max_stack_size(result.0).unwrap_or(0);
                book.sizes.insert(result.0, size);
                book.recipes.push(Recipe {
                    key: file.id.clone(),
                    inputs,
                    result,
                    time: recipe.time,
                });
            }
        }
        book.recipes.sort_by(|a, b| a.key.cmp(&b.key));
        book
    }

    fn size(&self, item: ItemKey) -> u32 {
        self.sizes.get(&item).copied().unwrap_or(0)
    }
}

/// What a machine's data says.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Saved {
    State(State),
    /// From a newer version, or damaged. It must stay as it is.
    Unknown,
}

pub fn read(data: &Compound) -> Saved {
    let number = |field: &str| match data.get(&field.into()) {
        Some(Tag::Int(n)) => u32::try_from(*n).ok(),
        _ => None,
    };
    match (data.get(&"version".into()), data.get(&"energy".into())) {
        (None, None) => return Saved::State(State::default()),
        (Some(Tag::Int(VERSION)), Some(_)) => {}
        _ => return Saved::Unknown,
    }
    let piece = match data.get(&"recipe".into()) {
        None => Some(None),
        Some(Tag::String(recipe)) if recipe.to_string_lossy().is_empty() => Some(None),
        Some(Tag::String(recipe)) => number("time").zip(number("done")).map(|(time, done)| {
            Some(Piece {
                recipe: recipe.to_string_lossy().to_string(),
                time,
                done,
            })
        }),
        Some(_) => None,
    };
    match (number("energy"), piece) {
        (Some(energy), Some(piece)) => Saved::State(State { energy, piece }),
        _ => Saved::Unknown,
    }
}

/// The fields to merge into a machine's data. An ended piece is written as an empty one, because
/// merging removes nothing.
pub fn write(state: &State) -> Compound {
    let int = |n: u32| Tag::Int(n.try_into().unwrap_or(i32::MAX));
    let (recipe, time, done) = match &state.piece {
        Some(piece) => (piece.recipe.as_str(), piece.time, piece.done),
        None => ("", 0, 0),
    };
    let mut data = Compound::default();
    data.insert("version".into(), Tag::Int(VERSION));
    data.insert("energy".into(), int(state.energy));
    data.insert("recipe".into(), Tag::String(recipe.into()));
    data.insert("time".into(), int(time));
    data.insert("done".into(), int(done));
    data
}

/// The components of a machine's item. It keeps its energy; the game drops the items from the slots,
/// and an unfinished piece ends. A machine without energy gives a plain item. Data that this version
/// cannot read goes along, except for the items.
pub fn carried(data: &Compound) -> Option<Compound> {
    let mut data = match read(data) {
        Saved::State(State { energy: 0, .. }) => return None,
        Saved::State(State { energy, .. }) => write(&State {
            energy,
            piece: None,
        }),
        Saved::Unknown => data.clone(),
    };
    data.remove(&"Items".into());
    data.insert("id".into(), Tag::String(MACHINE.into()));
    let mut components = Compound::default();
    components.insert("minecraft:block_entity_data".into(), Tag::Compound(data));
    Some(components)
}

/// What happened in the level of that name.
enum Event {
    Changed(String, Pos),
    Unloaded(String, [i32; 2]),
    Closed(String),
    /// The recipes were read again.
    Recipes,
}

/// A machine as the table defines it.
struct Kind {
    machine: &'static Machine,
    spec: Spec,
    slots: usize,
    behaviour: Option<Behaviour>,
    book: Mutex<Arc<Book>>,
}

/// The machines of one level.
#[derive(Default)]
struct Place {
    yard: Yard,
    /// Where machines that ran dry could get power. They are not looked at until there is some.
    dry: BTreeMap<Pos, Vec<Pos>>,
}

pub struct Machinery {
    tables: Tables,
    kinds: HashMap<BlockKey, Kind>,
    lines: Arc<Lines>,
    clicks: Arc<Clicks>,
    /// By the name of the level.
    places: Mutex<BTreeMap<String, Place>>,
    /// What happened since the last tick. Hooks only add to it, because some of them run while the
    /// world is being changed.
    events: Mutex<Vec<Event>>,
}

fn sides(machine: &Machine) -> [Side; 6] {
    let sides = &machine.sides;
    [
        sides.front,
        sides.back,
        sides.left,
        sides.right,
        sides.top,
        sides.bottom,
    ]
}

/// The slots as the game's hoppers see them. The faces are those of a block that faces north; the
/// game turns them with it.
pub fn container(machine: &Machine) -> Option<ModContainer> {
    let slots = machine.slots?;
    let first = usize::from(slots.input);
    let count = first + usize::from(slots.output);
    let reached = |side| match side {
        Side::Input => (0..first).collect(),
        Side::Output => (first..count).collect(),
        Side::None | Side::Energy => Vec::new(),
    };
    Some(ModContainer {
        slots: count,
        faces: turned(sides(machine), None).map(reached),
        inputs: (0..first).collect(),
        outputs: (first..count).collect(),
        menu: Some(machine.id.to_string()),
    })
}

fn look(entity: BlockEntityRef, host: &dyn Host, slots: usize) -> Option<Vec<Slot<ItemKey>>> {
    let slots = (0..slots as u32).map(|i| Some(plain(entity.item_slot(host, i).ok()?.as_ref())));
    slots.collect()
}

fn plain(stack: Option<&ItemStack>) -> Slot<ItemKey> {
    match stack {
        None => Slot::Empty,
        Some(stack) if stack.is_stackable_with(&ItemStack::of(stack.item())) => {
            Slot::Plain(stack.item(), stack.count())
        }
        Some(_) => Slot::Special,
    }
}

impl Machinery {
    /// Attaches to every machine of the table that has slots and energy.
    pub fn register(
        r: &mut dyn Registrar,
        tables: Tables,
        behaviours: &[(&str, Behaviour)],
        lines: Arc<Lines>,
        clicks: Arc<Clicks>,
    ) -> Result<Arc<Self>, String> {
        let mut kinds = HashMap::new();
        let mut ids = Vec::new();
        for machine in tables.machines {
            let Some(container) = container(machine) else {
                continue;
            };
            let Some(energy) = machine.energy else {
                eprintln!("Underforge: {} has slots but no energy", machine.id);
                continue;
            };
            let find = |name: &str| behaviours.iter().find(|(other, _)| *other == name);
            let behaviour = match machine.behaviour {
                None => None,
                Some(name) => match find(name) {
                    Some((_, behaviour)) => Some(*behaviour),
                    None => return Err(format!("{}: no behaviour {name}", machine.id)),
                },
            };
            let spec = Spec {
                inputs: container.inputs.len(),
                capacity: energy.capacity,
                per_tick: energy.per_tick,
            };
            let block = r.block_key(machine.id);
            let kind = Kind {
                machine,
                spec,
                slots: container.slots,
                behaviour,
                book: Mutex::default(),
            };
            r.block_container(&block, container);
            r.block_container_facing(&block, "facing");
            kinds.insert(block, kind);
            ids.push(machine.id);
        }
        let machinery = Arc::new(Self {
            tables,
            kinds,
            lines,
            clicks,
            places: Mutex::default(),
            events: Mutex::default(),
        });
        if !ids.is_empty() {
            let name = MACHINE.split_once(':').map_or(MACHINE, |(_, name)| name);
            let kind = r.block_entity_type(name).blocks(&ids).build();
            // This also attaches the block part to every machine.
            let part = Part(machinery.clone(), machine_ui::Books::default());
            r.block_entity_part(&kind, part)
                .map_err(|error| format!("{error:?}"))?;
        }
        Ok(machinery)
    }

    fn note(&self, event: Event) {
        lock(&self.events).push(event);
    }

    pub fn chunk_unload(&self, event: &ChunkUnloadEvent<'_>) {
        self.note(Event::Unloaded(event.dimension.to_string(), event.chunk));
    }

    pub fn level_unload(&self, event: &LevelUnloadEvent<'_>) {
        self.note(Event::Closed(event.dimension.to_string()));
    }

    pub fn tags_updated(&self, cause: TagsUpdateCause) {
        if matches!(cause, TagsUpdateCause::ServerDataLoad { .. }) {
            self.note(Event::Recipes);
        }
    }

    /// The world is saved. The next one in this process starts from nothing.
    pub fn server_stopped(&self) {
        lock(&self.events).clear();
        lock(&self.places).clear();
    }

    /// Start of the tick of one level, after its lines were settled. Without a change and without a
    /// machine that is awake this does nothing.
    pub fn tick(&self, host: &mut dyn ServerHost) {
        let events = std::mem::take(&mut *lock(&self.events));
        let mut places = lock(&self.places);
        let dimension = host.dimension();
        let level = host.level(dimension);
        // All levels share the game time.
        let now = level.and_then(|level| level.game_time(host)).unwrap_or(0);
        for event in events {
            match event {
                Event::Changed(dimension, pos) => {
                    let place = places.entry(dimension).or_default();
                    place.yard.wake(pos, now);
                    place.dry.remove(&pos);
                }
                Event::Unloaded(dimension, chunk) => {
                    if let Some(place) = places.get_mut(&dimension) {
                        place.yard.forget_chunk(chunk);
                        let gone = |pos: &Pos| [pos[0] >> 4, pos[2] >> 4] == chunk;
                        place.dry.retain(|pos, _| !gone(pos));
                    }
                }
                Event::Closed(dimension) => {
                    places.remove(&dimension);
                }
                Event::Recipes => {
                    for kind in self.kinds.values() {
                        let book = Book::read(host, &self.tables, kind.machine.id);
                        *lock(&kind.book) = Arc::new(book);
                    }
                    for place in places.values_mut() {
                        place.yard.wake_all(now);
                        place.dry.clear();
                    }
                }
            }
        }
        let place = places.get_mut(dimension);
        let place = place.filter(|place| now % i64::from(BEAT) == 0 && !place.yard.is_idle());
        let (Some(place), Some(level)) = (place, level) else {
            return;
        };
        for (pos, ticks) in place.yard.due(now, BEAT) {
            if let Some(near) = place.dry.get(&pos)
                && !near
                    .iter()
                    .any(|near| self.lines.may_give(dimension, *near))
            {
                continue;
            }
            place.dry.remove(&pos);
            match self.work(host, dimension, level, pos, ticks) {
                None => place.yard.forget(pos),
                Some((Status::NoPower, near)) => {
                    place.dry.insert(pos, near);
                }
                Some((status, _)) if !status.waits_for_time() => place.yard.sleep(pos),
                Some(_) => {}
            }
        }
    }

    /// Lets one machine work, and returns its state and where it can get power. `None` if no machine
    /// is there, or if its chunk is not loaded.
    fn work(
        &self,
        host: &mut dyn ServerHost,
        dimension: &str,
        level: LevelRef,
        pos: Pos,
        ticks: u32,
    ) -> Option<(Status, Vec<Pos>)> {
        let kind = self.kinds.get(&level.block(host, pos)?)?;
        let entity = host.block_entity(level, pos)?;
        let Saved::State(before) = read(&entity.data(host)?) else {
            let _ = entity.set_data_slots(host, vec![Status::Newer as i32, 0, 0, 0]);
            return Some((Status::Newer, Vec::new()));
        };
        let held = look(entity, host, kind.slots)?;
        let facing = level.block_property(host, pos, "facing");
        let faces = turned(sides(kind.machine), facing.as_deref());
        let near = around(pos).into_iter().zip(faces);
        let near = near.filter(|(_, side)| *side == Side::Energy);
        let near: Vec<Pos> = near.filter_map(|(pos, _)| pos).collect();
        let book = lock(&kind.book).clone();
        let (spec, recipes, size) = (kind.spec, &book.recipes, |item| book.size(item));

        let mut state = before.clone();
        let mut slots = held.clone();
        let worked = host.transaction(|host, tx| {
            let mut wants = state.wants(spec, recipes, &slots, size);
            for near in &near {
                let part = self.lines.draw(host, level, dimension, *near, wants);
                state.energy += part;
                wants -= part;
            }
            let counted = match kind.behaviour {
                Some(behaviour) => behaviour(host, level, pos, ticks).min(ticks),
                None => ticks,
            };
            let mut status = state.advance(spec, recipes, &mut slots, size, counted);
            if status == Status::Working && counted == 0 && ticks > 0 {
                status = Status::Held;
            }
            for (i, (now, then)) in slots.iter().zip(&held).enumerate() {
                if now == then {
                    continue;
                }
                let stack = match *now {
                    Slot::Plain(item, count) => Some(ItemStack::new(item, count).ok_or(())?),
                    _ => None,
                };
                let set = entity.set_item_slot(host, tx, i as u32, stack);
                set.map_err(|_| ())?;
            }
            if state != before && !matches!(entity.merge_data_quiet(host, write(&state)), Ok(true))
            {
                return Err(());
            }
            Ok(status)
        });
        let Ok(status) = worked else {
            eprintln!(
                "Underforge: could not save the machine at {pos:?} in {dimension}; it rests until something changes"
            );
            return Some((Status::Newer, near));
        };
        if slots != held {
            // Comparators read the slots again. Only that is at stake.
            let _ = entity.set_changed(host);
        }
        let (done, time) = state.piece.map_or((0, 0), |piece| (piece.done, piece.time));
        let shown = [status as u32, done, time, state.energy];
        let shown = shown.map(|n| n.try_into().unwrap_or(i32::MAX));
        // The window can only be out of date for a moment.
        let _ = entity.set_data_slots(host, shown.to_vec());
        Some((status, near))
    }

    pub fn command() -> Command {
        Command::op("underforge machines", 2)
    }

    /// `/underforge machines`: how many are loaded, and how many of those are looked at.
    pub fn run_command(&self, host: &mut dyn ServerHost, event: &RunModCommandEvent<'_>) -> Flow {
        if event.command.literals != ["underforge", "machines"] {
            return Flow::Continue;
        }
        let places = lock(&self.places);
        let line = |(dimension, place): (&String, &Place)| {
            let (loaded, awake) = place.yard.count();
            let dry = place.dry.len();
            format!("{dimension}: {loaded} machines, {awake} awake, {dry} of them without power")
        };
        let mut lines: Vec<String> = places.iter().map(line).collect();
        drop(places);
        if lines.is_empty() {
            lines.push("No machines".to_string());
        }
        for line in lines {
            // Only the answer is at stake.
            let _ = host.commands().feedback(Text::literal(line));
        }
        Flow::Cancel
    }
}

/// Any machine, with the recipes that this client shows.
struct Part(Arc<Machinery>, machine_ui::Books);

impl Part {
    fn machine(&self, id: &str) -> Option<&'static Machine> {
        let mut machines = self.0.tables.machines.iter();
        machines.find(|machine| machine.id == id)
    }
}

#[mod_api::horizon_part]
impl BlockPart for Part {
    /// The window opens as usual. The item in hand must not open its own on top.
    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        self.0.clicks.block(host, event.click);
        None
    }

    fn contents_changed(&self, host: &mut dyn ServerHost, event: &mut ContentsChangedEvent) {
        if let Some(dimension) = event.level.dimension().id(host) {
            let pos = [event.pos.x, event.pos.y, event.pos.z];
            self.0.note(Event::Changed(dimension, pos));
        }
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
impl BlockEntityPart for Part {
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
        carried(&event.entity.nbt)
    }

    fn can_place_item(&self, event: &mut CanPlaceItemEvent<'_>) -> Option<bool> {
        let kind = self.0.kinds.get(&event.state.block())?;
        let slots = event.entity.items.iter().take(kind.spec.inputs);
        let slots: Vec<_> = slots.map(|stack| plain(stack.as_ref())).collect();
        let Slot::Plain(item, _) = plain(Some(event.stack)) else {
            return Some(false);
        };
        let book = lock(&kind.book).clone();
        // A machine that nobody used yet may have no list of slots.
        let empty = vec![Slot::Empty; kind.spec.inputs];
        let slots = if slots.len() < empty.len() {
            &empty
        } else {
            &slots
        };
        Some(accepts(&book.recipes, slots, event.slot as usize, item))
    }

    fn screen(&self, host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        let machine = self.machine(event.block)?;
        self.1.refresh(host, &self.0.tables, machine);
        machine_ui::screen(machine)
    }

    fn screen_draw_v2(&self, host: &dyn ClientHost, event: &mut ScreenDrawV2Event<'_>) {
        if let Some(machine) = self.machine(event.block) {
            let book = self.1.get(machine.id);
            machine_ui::draw(host, machine, &book, event.data, event.draw, event.origin);
        }
    }

    fn screen_tooltip(&self, host: &dyn ClientHost, event: &mut ScreenTooltipEvent<'_>) {
        if let Some(machine) = self.machine(event.block) {
            let book = self.1.get(machine.id);
            event
                .lines
                .extend(machine_ui::tooltip(host, machine, &book, event.at));
        }
    }
}
