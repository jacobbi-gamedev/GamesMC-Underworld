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
            return;
        };
        let Some(player) = host.player(event.uuid) else {
            return;
        };
        if let Err(refusal) = check(host, event.uuid, &recipe) {
            return refuse(host, player, refusal);
        }
        if let Some(session) = lock(&self.sessions).get_mut(&event.uuid) {
            let done = session.task.filter(|_| same).map_or(0, |task| task.done);
            session.task = Some(Task {
                recipe: index,
                done,
                again: event.mode == 1,
            });
        }
        self.redraw(host, event.uuid);
    }

    /// One tick of everybody's work.
    pub fn tick(&self, host: &mut dyn ServerHost) {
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
