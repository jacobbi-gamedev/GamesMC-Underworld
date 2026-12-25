//! The window of a machine, laid out from its definition alone. Colours and shapes follow
//! docs/design/visual-identity.md.
use super::content::{definitions::Machine, loader::Tables};
use super::gather::lock;
use super::machinery::Book;
use super::machines::Status;
use mod_api::{ClientHost, DrawContext, Host, ItemKey, Screen};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const INK: u32 = 0xFF15_131B;
const DEEP: u32 = 0xFF25_212D;
const SLATE: u32 = 0xFF3B_3644;
const EDGE: u32 = 0xFF84_7B8A;
const DUST: u32 = 0xFFBD_B2B4;
const BONE: u32 = 0xFFED_E3CF;
const LAMP: u32 = 0xFFF0_9A2E;

const WIDTH: f32 = 176.0;
const SLOT: f32 = 18.0;
/// The first row of slots.
const TOP: f32 = 20.0;
const LEFT: f32 = 8.0;
/// Products shown below the slots.
const SHOWN: usize = 7;

/// The recipes of this client by machine, read when a window opens.
#[derive(Default)]
pub struct Books(Mutex<HashMap<&'static str, Arc<Book>>>);

impl Books {
    pub fn refresh(&self, host: &dyn Host, tables: &Tables, machine: &'static Machine) {
        let book = Arc::new(Book::read(host, tables, machine.id));
        lock(&self.0).insert(machine.id, book);
    }

    pub fn get(&self, machine: &str) -> Arc<Book> {
        lock(&self.0).get(machine).cloned().unwrap_or_default()
    }
}

/// Where everything stands, from the numbers of slots.
struct Layout {
    inputs: usize,
    outputs: usize,
    /// The left edges of the output slots and of the progress bar between both groups.
    output_x: f32,
    bar: [f32; 2],
    middle: f32,
    power_y: f32,
    makes_y: f32,
    state_y: f32,
    pack_y: f32,
}

fn columns(slots: usize) -> usize {
    slots.clamp(1, 3)
}

impl Layout {
    fn of(machine: &Machine) -> Option<Self> {
        let slots = machine.slots?;
        let (inputs, outputs) = (usize::from(slots.input), usize::from(slots.output));
        let rows = inputs.max(outputs).div_ceil(3) as f32;
        let output_x = WIDTH - LEFT - columns(outputs) as f32 * SLOT;
        let bar_x = LEFT + columns(inputs) as f32 * SLOT + 6.0;
        let power_y = TOP + rows * SLOT + 6.0;
        Some(Self {
            inputs,
            outputs,
            output_x,
            bar: [bar_x, output_x - 6.0 - bar_x],
            middle: TOP + rows * SLOT / 2.0,
            power_y,
            makes_y: power_y + 14.0,
            state_y: power_y + 36.0,
            pack_y: power_y + 64.0,
        })
    }

    /// The top left corner of each slot's item.
    fn slots(&self) -> Vec<[f32; 2]> {
        let group = |x: f32, count: usize| {
            (0..count).map(move |i| {
                let (column, row) = ((i % 3) as f32, (i / 3) as f32);
                [x + column * SLOT + 1.0, TOP + row * SLOT + 1.0]
            })
        };
        let inputs = group(LEFT, self.inputs);
        inputs.chain(group(self.output_x, self.outputs)).collect()
    }

    fn product(&self, index: usize) -> [f32; 2] {
        [LEFT + 38.0 + index as f32 * SLOT, self.makes_y]
    }
}

pub fn screen(machine: &Machine) -> Option<Screen> {
    let layout = Layout::of(machine)?;
    Some(Screen {
        width: WIDTH,
        height: layout.pack_y + 84.0,
        slots: layout.slots().into_iter().map(Some).collect(),
        inventory_y: layout.pack_y,
        inventory_x: 8.0,
        own_labels: true,
        own_background: true,
        ..Screen::default()
    })
}

/// The text of a key in the player's language, with each `%s` filled in.
fn words(host: &dyn ClientHost, key: &str, arguments: &[&str]) -> String {
    let mut text = host.translate(key).unwrap_or_else(|| key.to_string());
    for argument in arguments {
        text = text.replacen("%s", argument, 1);
    }
    text
}

fn name(host: &dyn ClientHost, item: ItemKey) -> String {
    let id = item.id(host).replace(':', ".");
    let block = host.translate(&format!("block.{id}"));
    let found = block.or_else(|| host.translate(&format!("item.{id}")));
    found.unwrap_or(id)
}

/// The key of a state's lines: a word, and below it the reason.
fn state(data: &[i32]) -> Status {
    let number = data.first().and_then(|n| usize::try_from(*n).ok());
    let found = number.and_then(|n| Status::ALL.get(n));
    found.copied().unwrap_or(Status::Empty)
}

fn key(status: Status) -> &'static str {
    match status {
        Status::Empty => "empty",
        Status::NoRecipe => "no_recipe",
        Status::Missing => "missing",
        Status::Full => "full",
        Status::NoPower => "no_power",
        Status::Working => "working",
        Status::Held => "held",
        Status::Newer => "newer",
    }
}

/// Only whole segments are lit. The first one lights with the first unit, and the last one only
/// when everything is there.
fn segments(done: u64, all: u64, count: u64) -> u64 {
    match (done * count).checked_div(all) {
        Some(0) if done > 0 => 1,
        Some(lit) => lit.min(count),
        None => 0,
    }
}

fn gauge(draw: &mut dyn DrawContext, [x, y, w, h]: [f32; 4], lit: u64, count: u64) {
    draw.fill([x, y, w, h], INK);
    let step = (w - 1.0) / count as f32;
    for i in 0..count {
        let from = (i as f32 * step).round();
        let to = ((i + 1) as f32 * step).round();
        let colour = if i < lit { LAMP } else { DEEP };
        let rect = [x + 1.0 + from, y + 1.0, to - from - 1.0, h - 2.0];
        draw.fill(rect, colour);
    }
}

fn frame(draw: &mut dyn DrawContext, [x, y]: [f32; 2]) {
    draw.fill([x - 1.0, y - 1.0, SLOT, SLOT], INK);
    draw.fill([x, y, SLOT - 1.0, SLOT - 1.0], EDGE);
    draw.fill([x, y, SLOT - 2.0, SLOT - 2.0], DEEP);
}

pub fn draw(
    host: &dyn ClientHost,
    machine: &Machine,
    book: &Book,
    data: &[i32],
    draw: &mut dyn DrawContext,
    [x, y]: [f32; 2],
) {
    let Some(layout) = Layout::of(machine) else {
        return;
    };
    let height = layout.pack_y + 84.0;
    // A panel with cut corners, lit from above.
    draw.fill([x + 2.0, y, WIDTH - 4.0, height], INK);
    draw.fill([x, y + 2.0, WIDTH, height - 4.0], INK);
    draw.fill([x + 2.0, y + 1.0, WIDTH - 4.0, height - 2.0], SLATE);
    draw.fill([x + 1.0, y + 2.0, WIDTH - 2.0, height - 4.0], SLATE);
    draw.fill([x + 2.0, y + 1.0, WIDTH - 4.0, 1.0], EDGE);
    draw.fill([x + 2.0, y + height - 2.0, WIDTH - 4.0, 1.0], DEEP);
    let title = words(
        host,
        &format!("block.{}", machine.id.replace(':', ".")),
        &[],
    );
    draw.text(&title, [x + LEFT, y + 7.0], BONE, false);

    for [left, top] in layout.slots() {
        frame(draw, [x + left, y + top]);
    }
    for i in 0..36 {
        let (column, row) = ((i % 9) as f32, (i / 9) as f32);
        // The hot bar stands a little apart.
        let gap = if i >= 27 { 4.0 } else { 0.0 };
        let top = layout.pack_y + row * SLOT + gap;
        frame(draw, [x + 8.0 + column * SLOT, y + top]);
    }

    let number = |i: usize| data.get(i).map_or(0, |n| (*n).max(0) as u64);
    let (done, time, energy) = (number(1), number(2), number(3));
    let [bar_x, bar_w] = layout.bar;
    let bar = [x + bar_x, y + layout.middle - 4.0, bar_w, 8.0];
    gauge(draw, bar, segments(done, time, 10), 10);

    let capacity = machine.energy.map_or(0, |energy| energy.capacity);
    let top = y + layout.power_y;
    draw.fill([x + LEFT, top, 7.0, 7.0], INK);
    draw.fill([x + LEFT + 1.0, top + 1.0, 5.0, 5.0], LAMP);
    let beats = [energy.to_string(), capacity.to_string()];
    let beats = words(host, "underforge.machine.beats", &[&beats[0], &beats[1]]);
    let width = draw.text_width(&beats);
    draw.text(&beats, [x + WIDTH - LEFT - width, top], BONE, false);
    let rest = WIDTH - 2.0 * LEFT - 11.0 - width - 5.0;
    let lit = segments(energy, capacity.into(), 8);
    gauge(draw, [x + LEFT + 11.0, top, rest, 7.0], lit, 8);

    let makes = words(host, "underforge.machine.makes", &[]);
    draw.text(&makes, [x + LEFT, y + layout.makes_y + 4.0], DUST, false);
    for (i, recipe) in book.recipes.iter().take(SHOWN).enumerate() {
        let [left, top] = layout.product(i);
        draw.item(recipe.result.0, [x + left, y + top], 16.0);
    }

    let status = state(data);
    let top = y + layout.state_y;
    draw.fill([x + LEFT - 1.0, top, WIDTH - 2.0 * LEFT + 2.0, 23.0], INK);
    let mark = [x + LEFT + 3.0, top + 4.0];
    match status {
        Status::Working => draw.fill([mark[0], mark[1], 6.0, 6.0], BONE),
        // Something is in the way.
        Status::Full | Status::NoPower | Status::Held | Status::Newer => {
            draw.fill([mark[0], mark[1], 2.0, 6.0], BONE);
            draw.fill([mark[0] + 4.0, mark[1], 2.0, 6.0], BONE);
        }
        // It waits for items.
        Status::Empty | Status::NoRecipe | Status::Missing => {
            draw.fill([mark[0], mark[1], 6.0, 6.0], BONE);
            draw.fill([mark[0] + 1.0, mark[1] + 1.0, 4.0, 4.0], INK);
        }
    }
    let line = format!("underforge.machine.{}", key(status));
    let word = words(host, &line, &[]);
    draw.text(&word, [x + LEFT + 13.0, top + 3.0], BONE, false);
    let why = words(host, &format!("{line}.why"), &[]);
    draw.text(&why, [x + LEFT + 3.0, top + 13.0], DUST, false);
}

/// What a product needs, for the pointer over its picture.
pub fn tooltip(
    host: &dyn ClientHost,
    machine: &Machine,
    book: &Book,
    [x, y]: [f32; 2],
) -> Vec<String> {
    let Some(layout) = Layout::of(machine) else {
        return Vec::new();
    };
    let over = |i: &usize| {
        let [left, top] = layout.product(*i);
        (left..left + 16.0).contains(&x) && (top..top + 16.0).contains(&y)
    };
    let shown = book.recipes.iter().take(SHOWN).enumerate();
    let Some((_, recipe)) = shown.into_iter().find(|(i, _)| over(i)) else {
        return Vec::new();
    };
    let amount = |(item, count): (ItemKey, u32)| {
        let arguments = [count.to_string(), name(host, item)];
        words(
            host,
            "underforge.work.input",
            &[&arguments[0], &arguments[1]],
        )
    };
    let mut lines = vec![amount(recipe.result)];
    lines.extend(recipe.inputs.iter().map(|input| amount(*input)));
    let seconds = recipe.time.div_ceil(20).to_string();
    lines.push(words(host, "underforge.work.time", &[&seconds]));
    let beats = machine.energy.map_or(0, |energy| energy.per_tick);
    let beats = (u64::from(beats) * u64::from(recipe.time)).to_string();
    lines.push(words(host, "underforge.machine.costs", &[&beats]));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gauge_shows_the_first_unit_and_is_full_only_at_the_end() {
        let lit = |done| segments(done, 200, 10);
        assert_eq!(
            [lit(0), lit(1), lit(199), lit(200), lit(900)],
            [0, 1, 9, 10, 10]
        );
        assert_eq!(segments(5, 0, 10), 0);
    }
}
