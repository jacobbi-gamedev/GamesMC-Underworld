//! Making things: the recipe type `underforge:work`, and the window in which a player chooses one.
//!
//! The window is a plain chest window whose slots are only pictures: a click moves nothing and
//! reaches the server. Items stay in the player's pack until the work is done, so closing the
//! window, leaving or a crash loses nothing.
use super::content::{
    loader::Tables,
    recipe::{Amount, Recipe, Station, Value},
};
use super::gather::{Clicks, give, item_name, lock, number, player_in, say, seconds};
use mod_api::{
    BlockPart, CraftingRecipeCodec, Flow, HostTransaction, Identifier, InteractionResult, ItemKey,
    ItemPlace, ItemResource, ItemStack, MenuClickedEvent, MenuReplace, PlayerRef, RecipeSerializer,
    Registrar, RightClickItemEvent, ServerHost, Text, Transaction, UseItemOnEvent,
    UseWithoutItemEvent, serde_json,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const RECIPES: &str = "underforge:work";
/// How far a player may stand from the middle of a station while working, in blocks.
const REACH: f64 = 8.0;
/// The off hand, after the 36 slots of the main inventory.
const OFF_HAND: i32 = -106;

/// Where somebody works.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    Hand,
    Block {
        id: &'static str,
        dimension: &'static str,
        pos: [i32; 3],
    },
}

/// Ticks count only while the window is open, so none of this is saved.
#[derive(Clone, Copy)]
struct Task {
    recipe: usize,
    done: u32,
    /// Go on as long as there are ingredients.
    again: bool,
}

struct Session {
    window: i32,
    at: At,
    recipes: Arc<[Recipe]>,
    task: Option<Task>,
}

pub struct Work {
    tables: Tables,
    sessions: Mutex<HashMap<u128, Session>>,
    clicks: Arc<Clicks>,
}

/// Why nothing was made. Nothing was taken either.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Missing {
        item: ItemKey,
        needs: u32,
        has: u32,
    },
    NoRoom,
    QuestUnavailable,
    /// The game does not know an item.
    Unknown,
}

pub fn value(json: &serde_json::Value) -> Value {
    use serde_json::Value as Json;
    match json {
        Json::Object(fields) => {
            let fields = fields.iter().map(|(k, v)| (k.clone(), value(v)));
            Value::Object(fields.collect())
        }
        Json::Array(list) => Value::List(list.iter().map(value).collect()),
        Json::String(text) => Value::Text(text.clone()),
        Json::Number(n) => n.as_i64().map_or(Value::Other, Value::Integer),
        _ => Value::Other,
    }
}

/// Reads a recipe file. An error names the field; Horizon logs it with the file and leaves the
/// recipe out.
pub fn parse(json: &str, tables: &Tables) -> Result<Recipe, String> {
    let json: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Recipe::read(&value(&json), tables)
}

struct Serializer(Tables);

impl RecipeSerializer for Serializer {
    type Value = String;

    fn codec(&self) -> Option<CraftingRecipeCodec<String>> {
        Some(CraftingRecipeCodec::wire())
    }

    fn decode(&self, json: &str) -> Result<String, String> {
        parse(json, &self.0).map(|_| json.to_string())
    }

    fn write(&self, value: &String) -> Result<String, String> {
        Ok(value.clone())
    }
}

pub fn item(host: &dyn mod_api::Host, id: &str) -> Option<ItemKey> {
    host.item_key(&Identifier::parse(id).ok()?)
}

pub fn slots(player: u128) -> impl Iterator<Item = ItemPlace> {
    let slots = (0..36).chain([OFF_HAND]);
    slots.map(move |slot| ItemPlace::PlayerSlot { player, slot })
}

fn count(host: &mut dyn ServerHost, player: u128, item: ItemKey) -> u32 {
    let mut found = 0;
    for place in slots(player) {
        let stack = place.stack(host).filter(|stack| stack.item() == item);
        found += stack.map_or(0, |stack| stack.count());
    }
    found
}

/// The first ingredient that a player lacks.
pub fn check(host: &mut dyn ServerHost, player: u128, recipe: &Recipe) -> Result<(), Refusal> {
    for Amount { id, count: needs } in &recipe.inputs {
        let item = item(host, id).ok_or(Refusal::Unknown)?;
        let (needs, has) = (*needs, count(host, player, item));
        if has < needs {
            return Err(Refusal::Missing { item, needs, has });
        }
    }
    Ok(())
}

/// Takes the ingredients. After an error the caller must give up the transaction.
pub fn take(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    player: u128,
    recipe: &Recipe,
) -> Result<(), Refusal> {
    for Amount { id, count: needs } in &recipe.inputs {
        let item = item(host, id).ok_or(Refusal::Unknown)?;
        let mut left = *needs;
        for place in slots(player) {
            let stack = place.stack(host).filter(|stack| stack.item() == item);
            if let Some(stack) = stack.filter(|_| left > 0) {
                let part = left.min(stack.count());
                left -= place
                    .extract(host, tx, &ItemResource::of(&stack), part)
                    .min(part);
            }
        }
        if left > 0 {
            let (needs, has) = (*needs, needs - left);
            return Err(Refusal::Missing { item, needs, has });
        }
    }
    Ok(())
}

/// Takes the ingredients and gives the result, or changes nothing.
pub fn make(host: &mut dyn ServerHost, player: u128, recipe: &Recipe) -> Result<ItemKey, Refusal> {
    check(host, player, recipe)?;
    let result = item(host, &recipe.result.id).ok_or(Refusal::Unknown)?;
    host.transaction(|host, tx| {
        take(host, tx, player, recipe)?;
        let wanted = recipe.result.count;
        if give(host, tx, player, result, wanted, None) != wanted {
            return Err(Refusal::NoRoom);
        }
        let event = match recipe.result.id.as_str() {
            "underforge:wedge" => "craft_wedge",
            "underforge:bar" => "craft_bar",
            "underforge:strand" => "weave_strand",
            _ => return Ok(result),
        };
        crate::questbook_server::advance(host, player, event, wanted)
            .map_err(|_| Refusal::QuestUnavailable)?;
        Ok(result)
    })
}

impl Work {
    pub fn register(r: &mut dyn Registrar, tables: Tables, clicks: Arc<Clicks>) -> Arc<Self> {
        r.register_recipe_type(RECIPES);
        r.register_read_only_recipe_serializer(RECIPES, RECIPES, Serializer(tables));
        let work = Arc::new(Self {
            tables,
            sessions: Mutex::default(),
            clicks,
        });
        // A machine with slots gets its own menu.
        for machine in tables.machines.iter().filter(|m| m.slots.is_none()) {
            let block = r.block_key(machine.id);
            r.block_part(block, WorkBlock(work.clone(), machine.id));
        }
        work
    }

    pub fn forget(&self, player: u128) {
        lock(&self.sessions).remove(&player);
    }

    pub fn close(&self, player: u128, window: i32) {
        let mut sessions = lock(&self.sessions);
        if sessions.get(&player).is_some_and(|s| s.window == window) {
            sessions.remove(&player);
        }
    }

    /// The game builds its list of recipes when it is first asked, which takes a noticeable moment.
    pub fn prepare(&self, host: &dyn mod_api::Host) {
        host.recipes_of_type(RECIPES);
    }

    /// The usable recipes of a station, ordered by tier and then by file.
    fn recipes(&self, host: &dyn mod_api::Host, at: At) -> Vec<Recipe> {
        let all = host.recipes_of_type(RECIPES);
        let mut found: Vec<Recipe> = all
            .iter()
            .filter_map(|file| {
                let recipe = Recipe::read(&value(&file.json), &self.tables).ok()?;
                let here = match (&recipe.station, at) {
                    (Station::Hand, At::Hand) => true,
                    (Station::At(station), At::Block { id, .. }) => station == id,
                    _ => false,
                };
                let size = |id: &str| host.max_stack_size(item(host, id)?);
                if let Err(error) = here.then(|| recipe.check_stacks(size))? {
                    eprintln!("Underforge: recipe {} left out: {error}", file.id);
                    return None;
                }
                Some(recipe)
            })
            .collect();
        found.sort_by_key(|recipe| recipe.tier);
        found.truncate(54);
        found
    }

    fn picture(host: &dyn mod_api::Host, recipe: &Recipe, active: bool) -> Option<ItemStack> {
        let mut stack = ItemStack::new(item(host, &recipe.result.id)?, recipe.result.count)?;
        let mut lines: Vec<Text> = Vec::new();
        for Amount { id, count } in &recipe.inputs {
            let name = item_name(host, item(host, id)?);
            lines.push(Text::translate(
                "underforge.work.input",
                vec![number(count), name],
            ));
        }
        let time = vec![seconds(recipe.time.into())];
        lines.push(Text::translate("underforge.work.time", time));
        // Without its lines the picture still shows what is made.
        let _ = stack.set_display(host, None, &lines);
        if active {
            stack.set_glint_override(host, Some(true));
        }
        Some(stack)
    }

    fn open(&self, host: &mut dyn ServerHost, player: PlayerRef, at: At) {
        let recipes = self.recipes(host, at);
        if recipes.is_empty() {
            say(host, player, "underforge.work.nothing", vec![]);
            return;
        }
        let title = match at {
            At::Hand => Text::translate("underforge.work.hand", vec![]),
            At::Block { id, .. } => {
                Text::translate(format!("block.{}", id.replace(':', ".")), vec![])
            }
        };
        let rows = recipes.len().div_ceil(9) as u8;
        let pictures = recipes.iter().map(|r| Self::picture(host, r, false));
        let pictures = pictures.collect();
        // The host closes the old window during this call, so no lock may be held here.
        match host.open_menu(player.uuid(), rows, title, pictures, MenuReplace::InPlace) {
            Ok(Some(window)) => {
                let session = Session {
                    window,
                    at,
                    recipes: recipes.into(),
                    task: None,
                };
                lock(&self.sessions).insert(player.uuid(), session);
            }
            Ok(None) => {}
            Err(error) => eprintln!("Underforge: could not show the recipes: {error:?}"),
        }
    }

    /// Using something that hand recipes need shows what can be made. Food is eaten instead.
    pub fn use_item(&self, host: &mut dyn ServerHost, event: &mut RightClickItemEvent<'_>) -> Flow {
        let click = event.click;
        let held = click.stack.item();
        let id = held.id(host);
        if !self.tables.has_item(&id) {
            return Flow::Continue;
        }
        let food = host
            .item_default_component(held, "minecraft:consumable")
            .is_some();
        if !food {
            let recipes = self.recipes(host, At::Hand);
            let mut inputs = recipes.iter().flat_map(|recipe| &recipe.inputs);
            if !inputs.any(|input| input.id == id) {
                return Flow::Continue;
            }
        }
        let Some((player, level)) = player_in(host, click.player) else {
            return Flow::Continue;
        };
        let now = level.game_time(host).unwrap_or(0);
        let clicked = self.clicks.take(click.player, now);
        if food && !clicked {
            return Flow::Continue;
        }
        // Nobody can use an item while a window is open, so then it is late as well.
        if !clicked && !lock(&self.sessions).contains_key(&click.player) {
            self.open(host, player, At::Hand);
        }
        *event.cancellation_result = InteractionResult::Consume;
        Flow::Cancel
    }

    fn redraw(&self, host: &mut dyn ServerHost, player: u128) {
        let Some((window, recipes, active)) = lock(&self.sessions)
            .get(&player)
            .map(|s| (s.window, s.recipes.clone(), s.task.map(|task| task.recipe)))
        else {
            return;
        };
        let pictures = recipes.iter().enumerate();
        let pictures = pictures.map(|(i, r)| Self::picture(host, r, active == Some(i)));
        let pictures = pictures.collect();
        // Only the shine is at stake.
        let _ = host.menu_set_items(player, window, pictures);
    }

    /// A click on a picture starts that work. With shift it repeats until something runs out.
    pub fn click(&self, host: &mut dyn ServerHost, event: &MenuClickedEvent) {
        if !looks_on(host, event.uuid) && self.choose(host, event) {
            self.redraw(host, event.uuid);
        }
    }

    /// Whether it starts something.
    fn choose(&self, host: &mut dyn ServerHost, event: &MenuClickedEvent) -> bool {
        let chosen = {
            let sessions = lock(&self.sessions);
            let session = sessions.get(&event.uuid);
            let session = session.filter(|s| s.window == event.window);
            let index = usize::try_from(event.slot).ok();
            session.zip(index).and_then(|(session, index)| {
                let recipe = session.recipes.get(index)?.clone();
                let same = session.task.is_some_and(|task| task.recipe == index);
                Some((index, recipe, same))
            })
        };
        let (Some((index, recipe, same)), 0 | 1) = (chosen, event.mode) else {
            return false;
        };
        let Some(player) = host.player(event.uuid) else {
            return false;
        };
        if let Err(refusal) = check(host, event.uuid, &recipe) {
            refuse(host, player, refusal);
            return false;
        }
        if let Some(session) = lock(&self.sessions).get_mut(&event.uuid) {
            let done = session.task.filter(|_| same).map_or(0, |task| task.done);
            session.task = Some(Task {
                recipe: index,
                done,
                again: event.mode == 1,
            });
        }
        true
    }

    /// One tick of everybody's work.
    pub fn tick(&self, host: &mut dyn ServerHost) {
        for (player, session) in lock(&self.sessions).iter_mut() {
            if session.task.is_some() && looks_on(host, *player) {
                session.task = None;
            }
        }
        self.advance(host);
    }

    fn advance(&self, host: &mut dyn ServerHost) {
        let working: Vec<_> = {
            let mut sessions = lock(&self.sessions);
            let working = sessions.iter_mut().filter_map(|(player, session)| {
                let task = session.task.as_mut()?;
                task.done += 1;
                let recipe = session.recipes.get(task.recipe)?.clone();
                Some((*player, session.at, recipe, *task))
            });
            working.collect()
        };
        for (uuid, at, recipe, task) in working {
            let player = host.player(uuid).filter(|player| within(host, *player, at));
            let Some(player) = player else {
                lock(&self.sessions).remove(&uuid);
                host.close_menu(uuid);
                continue;
            };
            if task.done < recipe.time {
                if task.done % 20 == 1
                    && let Some(result) = item(host, &recipe.result.id)
                {
                    let name = item_name(host, result);
                    let time = seconds(recipe.time.into());
                    let arguments = vec![name, number(task.done / 20), time];
                    say(host, player, "underforge.work.progress", arguments);
                }
                continue;
            }
            let made = make(host, uuid, &recipe);
            let again = task.again && made.is_ok() && check(host, uuid, &recipe).is_ok();
            if let Some(session) = lock(&self.sessions).get_mut(&uuid) {
                session.task = again.then_some(Task { done: 0, ..task });
            }
            match made {
                Ok(result) => {
                    let name = item_name(host, result);
                    say(host, player, "underforge.work.done", vec![name]);
                }
                Err(refusal) => refuse(host, player, refusal),
            }
            if !again {
                self.redraw(host, uuid);
            }
        }
    }
}

pub fn refuse(host: &mut dyn ServerHost, player: PlayerRef, refusal: Refusal) {
    match refusal {
        Refusal::Missing { item, needs, has } => {
            let arguments = vec![number(needs), item_name(host, item), number(has)];
            say(host, player, "underforge.work.missing", arguments);
        }
        Refusal::NoRoom => say(host, player, "underforge.source.no_room", vec![]),
        Refusal::QuestUnavailable => crate::questbook_server::refused(host, player),
        Refusal::Unknown => {}
    }
}

/// Somebody who became a spectator keeps the open window, and the game lets them click in it.
fn looks_on(host: &dyn ServerHost, player: u128) -> bool {
    let player = host.player(player);
    player.is_some_and(|player| player.is_spectator(host) == Some(true))
}

/// Whether the station is still there and close enough.
fn within(host: &dyn ServerHost, player: PlayerRef, at: At) -> bool {
    let At::Block { id, dimension, pos } = at else {
        return true;
    };
    let near = || {
        let level = player.level(host)?;
        let there = host.level(dimension)? == level;
        let same = level.block(host, pos)?.id(host) == id;
        let from = player.entity().position(host)?;
        let square: f64 = (0..3)
            .map(|axis| (from[axis] - f64::from(pos[axis]) - 0.5).powi(2))
            .sum();
        Some(there && same && square <= REACH * REACH)
    };
    near().unwrap_or(false)
}

/// A station without slots, such as the heel.
struct WorkBlock(Arc<Work>, &'static str);

impl WorkBlock {
    fn work(&self, host: &mut dyn ServerHost, click: &mod_api::BlockClick<'_>) {
        if let Some((player, _)) = self.0.clicks.block(host, click) {
            let at = At::Block {
                id: self.1,
                dimension: click.dimension.key().id(),
                pos: click.pos,
            };
            self.0.open(host, player, at);
        }
    }
}

#[mod_api::horizon_part]
impl BlockPart for WorkBlock {
    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        self.work(host, event.click);
        Some(InteractionResult::Consume)
    }

    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        self.work(host, event.click);
        Some(InteractionResult::Consume)
    }
}

/// The game itself checks the reach of a click and whose window it is for. These tests send what
/// passes there, or what a later change of the game might let through. FakeHost cannot draw a window or
/// tell a spectator, so finished work and spectators are tried in `client-input.json`.
#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::Tag;
    use mod_api::testing::FakeHost;

    const PLAYER: u128 = 7;
    const WINDOW: i32 = 5;
    const ITEMS: [&str; 3] = ["underforge:fibre", "underforge:grit", "underforge:light"];

    /// A player with three times the ingredients of a light, and a window that offers it.
    fn working() -> (FakeHost, Work) {
        let mut host = FakeHost::new();
        let ids = ITEMS.map(|id| Identifier::parse(id).unwrap());
        host.registries.resolve_items(ids).unwrap();
        for id in ITEMS {
            let size = Tag::Int(64);
            host.registries
                .item_component(id, "minecraft:max_stack_size", size);
        }
        host.join(PLAYER, 1);
        for (slot, id) in [(0, ITEMS[0]), (1, ITEMS[1])] {
            let stack = ItemStack::new(item(&host, id).unwrap(), 3).unwrap();
            let player = host.players.get_mut(PLAYER).unwrap();
            player.slots.insert(slot, stack);
        }
        let light = r#"{"type": "underforge:work", "format": 1, "station": "hand", "tier": 1,
            "inputs": [{"id": "underforge:fibre"}, {"id": "underforge:grit"}],
            "result": {"id": "underforge:light"}, "time": 40}"#;
        let work = Work {
            tables: Tables::GENERATED,
            sessions: Mutex::default(),
            clicks: Arc::default(),
        };
        let session = Session {
            window: WINDOW,
            at: At::Hand,
            recipes: vec![parse(light, &Tables::GENERATED).unwrap()].into(),
            task: None,
        };
        lock(&work.sessions).insert(PLAYER, session);
        (host, work)
    }

    fn click(host: &mut FakeHost, work: &Work, change: impl FnOnce(&mut MenuClickedEvent)) -> bool {
        let mut event = MenuClickedEvent {
            uuid: PLAYER,
            window: WINDOW,
            slot: 0,
            button: 0,
            mode: 0,
        };
        change(&mut event);
        work.choose(host, &event)
    }

    fn ticks(host: &mut FakeHost, work: &Work, count: usize) {
        for _ in 0..count {
            work.advance(host);
        }
    }

    fn pack(host: &mut FakeHost) -> [u32; 3] {
        ITEMS.map(|id| {
            let item = item(host, id).unwrap();
            count(host, PLAYER, item)
        })
    }

    #[test]
    fn a_click_that_fits_no_picture_starts_nothing() {
        let (mut host, work) = working();
        host.join(8, 2);
        for slot in [-999, -1, 1, 36, 53, i32::MIN, i32::MAX] {
            assert!(!click(&mut host, &work, |event| event.slot = slot));
        }
        for mode in [-1, 2, 3, 4, 5, 6, i32::MAX] {
            assert!(!click(&mut host, &work, |event| event.mode = mode));
        }
        // An older window, one that is not open yet, another player's and a stranger's.
        for window in [0, WINDOW - 1, WINDOW + 1] {
            assert!(!click(&mut host, &work, |event| event.window = window));
        }
        for uuid in [8, 9] {
            assert!(!click(&mut host, &work, |event| event.uuid = uuid));
        }
        ticks(&mut host, &work, 50);
        assert_eq!(pack(&mut host), [3, 3, 0]);
    }

    #[test]
    fn a_closed_window_takes_no_late_click_and_a_late_close_does_not_end_the_next() {
        let (mut host, work) = working();
        work.close(PLAYER, WINDOW - 1);
        assert!(click(&mut host, &work, |_| {}));
        ticks(&mut host, &work, 20);
        work.close(PLAYER, WINDOW);
        assert!(!click(&mut host, &work, |_| {}));
        ticks(&mut host, &work, 50);
        assert_eq!(pack(&mut host), [3, 3, 0]);
    }
}
