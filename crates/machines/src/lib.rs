//! What every working machine does, without the game: which recipe its items fit, how work goes on
//! and stops, and what is taken and made.
//!
//! Ingredients stay in their slots until a piece is done and then become the product in one step.
//! A machine that stops half way therefore has nothing inside that could be lost.
#![forbid(unsafe_code)]
use std::collections::{BTreeMap, BTreeSet};

pub type Pos = [i32; 3];

/// What one slot holds. `I` names an item.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Slot<I> {
    Empty,
    Plain(I, u32),
    /// An item with data of its own, such as a name. No recipe takes it or adds to it.
    Special,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Recipe<I> {
    /// Its file. Work that was begun with another one starts again.
    pub key: String,
    /// Different items, each with a count of at least 1.
    pub inputs: Vec<(I, u32)>,
    pub result: (I, u32),
    /// Ticks for one piece, at least 1.
    pub time: u32,
}

/// The fixed numbers of a machine. Its input slots come first, then the output slots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Spec {
    pub inputs: usize,
    pub capacity: u32,
    /// Energy for a tick of work. Without it no tick counts.
    pub per_tick: u32,
}

/// The piece in work.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Piece {
    pub recipe: String,
    pub time: u32,
    pub done: u32,
}

/// What a machine saves besides its slots.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct State {
    pub energy: u32,
    pub piece: Option<Piece>,
}

/// Why a machine works or not. Windows get the number, so it never changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    /// Nothing is in it.
    Empty = 0,
    /// No recipe takes exactly these items.
    NoRecipe = 1,
    /// More of something is needed.
    Missing = 2,
    /// The product does not fit.
    Full = 3,
    NoPower = 4,
    Working = 5,
    /// Its own behaviour lets no time pass.
    Held = 6,
    /// Its data is from a newer version.
    Newer = 7,
}

impl Status {
    pub const ALL: [Self; 8] = [
        Self::Empty,
        Self::NoRecipe,
        Self::Missing,
        Self::Full,
        Self::NoPower,
        Self::Working,
        Self::Held,
        Self::Newer,
    ];

    /// Whether time or power alone can change it. All others wait for something to happen to the
    /// slots, so the machine can sleep.
    pub fn waits_for_time(self) -> bool {
        matches!(self, Self::NoPower | Self::Working | Self::Held)
    }
}

/// The items in the input slots, added up. `None` if one is special.
fn held<I: Copy + Eq>(slots: &[Slot<I>]) -> Option<Vec<(I, u32)>> {
    let mut sum: Vec<(I, u32)> = Vec::new();
    for slot in slots {
        match *slot {
            Slot::Empty => {}
            Slot::Special => return None,
            Slot::Plain(item, count) => match sum.iter_mut().find(|(other, _)| *other == item) {
                Some((_, all)) => *all = all.saturating_add(count),
                None => sum.push((item, count)),
            },
        }
    }
    Some(sum)
}

fn takes<I: Eq>(recipe: &Recipe<I>, item: &I) -> bool {
    recipe.inputs.iter().any(|(input, _)| input == item)
}

/// Whether automation may put `item` into input slot `index`. One item never fills two slots, and
/// some recipe must take it together with what is already there, so a hopper cannot block a machine.
pub fn accepts<I: Copy + Eq>(
    recipes: &[Recipe<I>],
    inputs: &[Slot<I>],
    index: usize,
    item: I,
) -> bool {
    let elsewhere = inputs
        .iter()
        .enumerate()
        .any(|(i, slot)| matches!(slot, Slot::Plain(other, _) if *other == item && i != index));
    let here = match inputs.get(index) {
        Some(Slot::Empty) => true,
        Some(Slot::Plain(other, _)) => *other == item,
        _ => false,
    };
    let Some(held) = held(inputs).filter(|_| here && !elsewhere) else {
        return false;
    };
    let mut fitting = recipes.iter().filter(|recipe| takes(recipe, &item));
    fitting.any(|recipe| held.iter().all(|(other, _)| takes(recipe, other)))
}

/// Puts all of `count` into the slots and joins equal stacks first, or changes nothing.
fn put<I: Copy + Eq>(slots: &mut [Slot<I>], item: I, count: u32, size: u32) -> bool {
    let room = |slot: &Slot<I>| match *slot {
        Slot::Empty => size,
        Slot::Plain(other, has) if other == item => size.saturating_sub(has),
        _ => 0,
    };
    if slots.iter().map(|slot| u64::from(room(slot))).sum::<u64>() < u64::from(count) {
        return false;
    }
    let mut left = count;
    for empty in [false, true] {
        for slot in slots.iter_mut() {
            if left == 0 || (*slot == Slot::Empty) != empty {
                continue;
            }
            let part = left.min(room(slot));
            if part > 0 {
                let has = match *slot {
                    Slot::Plain(_, has) => has,
                    _ => 0,
                };
                *slot = Slot::Plain(item, has + part);
                left -= part;
            }
        }
    }
    true
}

fn take<I: Copy + Eq>(slots: &mut [Slot<I>], item: I, count: u32) {
    let mut left = count;
    for slot in slots {
        if let Slot::Plain(other, has) = *slot
            && other == item
        {
            let part = left.min(has);
            left -= part;
            *slot = if has == part {
                Slot::Empty
            } else {
                Slot::Plain(item, has - part)
            };
        }
    }
}

/// The recipe that the slots are ready for, or why there is none.
fn ready<'a, I: Copy + Eq>(
    spec: Spec,
    recipes: &'a [Recipe<I>],
    slots: &[Slot<I>],
    size: impl Fn(I) -> u32,
) -> Result<&'a Recipe<I>, Status> {
    let (inputs, outputs) = slots.split_at(spec.inputs.min(slots.len()));
    let held = held(inputs).ok_or(Status::NoRecipe)?;
    if held.is_empty() {
        return Err(Status::Empty);
    }
    let mut fitting = recipes
        .iter()
        .filter(|recipe| held.iter().all(|(item, _)| takes(recipe, item)))
        .peekable();
    if fitting.peek().is_none() {
        return Err(Status::NoRecipe);
    }
    let recipe = fitting
        .find(|recipe| {
            let mut inputs = recipe.inputs.iter();
            inputs.all(|(item, needs)| held.iter().any(|(has, n)| has == item && n >= needs))
        })
        .ok_or(Status::Missing)?;
    let (item, count) = recipe.result;
    if !put(&mut outputs.to_vec(), item, count, size(item)) {
        return Err(Status::Full);
    }
    Ok(recipe)
}

impl State {
    /// The energy to fetch now. A machine that cannot work fetches none.
    pub fn wants<I: Copy + Eq>(
        &self,
        spec: Spec,
        recipes: &[Recipe<I>],
        slots: &[Slot<I>],
        size: impl Fn(I) -> u32,
    ) -> u32 {
        match ready(spec, recipes, slots, size) {
            Ok(_) => spec.capacity.saturating_sub(self.energy),
            Err(_) => 0,
        }
    }

    /// Lets `ticks` pass. Each tick of work uses exactly `per_tick`, and each finished piece takes
    /// its ingredients and gives its product once. Time left over goes to the next piece.
    ///
    /// A full output or missing power keeps the piece. Ingredients that are gone, or a recipe that
    /// changed, end it; that loses the time and power it took, never an item.
    pub fn advance<I: Copy + Eq>(
        &mut self,
        spec: Spec,
        recipes: &[Recipe<I>],
        slots: &mut [Slot<I>],
        size: impl Fn(I) -> u32,
        ticks: u32,
    ) -> Status {
        let mut left = ticks;
        loop {
            let recipe = match ready(spec, recipes, slots, &size) {
                Ok(recipe) => recipe,
                Err(status) => {
                    if status != Status::Full {
                        self.piece = None;
                    }
                    return status;
                }
            };
            let time = recipe.time.max(1);
            let begun = self.piece.take();
            let mut piece = begun
                .filter(|piece| piece.recipe == recipe.key && piece.time == time)
                .unwrap_or_else(|| Piece {
                    recipe: recipe.key.clone(),
                    time,
                    done: 0,
                });
            let powered = match spec.per_tick {
                0 => u32::MAX,
                per_tick => self.energy / per_tick,
            };
            let part = left.min(powered).min(time.saturating_sub(piece.done));
            // At most `energy`, so this fits.
            self.energy -= part * spec.per_tick;
            piece.done += part;
            left -= part;
            if piece.done >= time {
                let (inputs, outputs) = slots.split_at_mut(spec.inputs.min(slots.len()));
                let (item, count) = recipe.result;
                // `ready` has seen the room.
                put(outputs, item, count, size(item));
                for (item, count) in &recipe.inputs {
                    take(inputs, *item, *count);
                }
                continue;
            }
            self.piece = Some(piece);
            return if left > 0 || self.energy < spec.per_tick && ticks == 0 {
                Status::NoPower
            } else {
                Status::Working
            };
        }
    }
}

/// The sides of a placed machine in the game's order: down, up, north, south, west, east. `sides`
/// are front, back, left, right, top and bottom, with left and right as somebody sees them who
/// looks at the front. A block without a direction faces north.
pub fn turned<T: Copy>(sides: [T; 6], facing: Option<&str>) -> [T; 6] {
    let [front, back, left, right, top, bottom] = sides;
    let [north, south, west, east] = match facing {
        Some("south") => [back, front, left, right],
        Some("west") => [left, right, front, back],
        Some("east") => [right, left, back, front],
        _ => [front, back, right, left],
    };
    [bottom, top, north, south, west, east]
}

/// The positions next to `pos`, in the same order. A step out of the number range finds none.
pub fn around([x, y, z]: Pos) -> [Option<Pos>; 6] {
    [
        y.checked_sub(1).map(|y| [x, y, z]),
        y.checked_add(1).map(|y| [x, y, z]),
        z.checked_sub(1).map(|z| [x, y, z]),
        z.checked_add(1).map(|z| [x, y, z]),
        x.checked_sub(1).map(|x| [x, y, z]),
        x.checked_add(1).map(|x| [x, y, z]),
    ]
}

/// The loaded machines of one level, and which of them have something to do. The others cost
/// nothing, however many there are.
#[derive(Debug, Default)]
pub struct Yard {
    known: BTreeSet<Pos>,
    /// Up to when the time of each was counted.
    awake: BTreeMap<Pos, i64>,
}

impl Yard {
    /// A machine appeared, or something happened to it.
    pub fn wake(&mut self, pos: Pos, now: i64) {
        self.known.insert(pos);
        self.awake.entry(pos).or_insert(now);
    }

    pub fn wake_all(&mut self, now: i64) {
        for pos in &self.known {
            self.awake.entry(*pos).or_insert(now);
        }
    }

    pub fn sleep(&mut self, pos: Pos) {
        self.awake.remove(&pos);
    }

    pub fn forget(&mut self, pos: Pos) {
        self.known.remove(&pos);
        self.awake.remove(&pos);
    }

    /// Forgets the machines of a chunk, given by its x and z in chunks.
    pub fn forget_chunk(&mut self, [x, z]: [i32; 2]) {
        let low = x.saturating_mul(16);
        let columns = [low, i32::MIN, i32::MIN]..=[low.saturating_add(15), i32::MAX, i32::MAX];
        let found = self.known.range(columns).filter(|pos| pos[2] >> 4 == z);
        for pos in found.copied().collect::<Vec<_>>() {
            self.forget(pos);
        }
    }

    pub fn is_idle(&self) -> bool {
        self.awake.is_empty()
    }

    /// Everything awake, with the ticks since it was last counted. More than `most` are not made
    /// up for, such as after the clock was set.
    pub fn due(&mut self, now: i64, most: u32) -> Vec<(Pos, u32)> {
        let count = |(pos, since): (&Pos, &mut i64)| {
            let ticks = now.saturating_sub(*since).clamp(0, most.into()) as u32;
            *since = now;
            (*pos, ticks)
        };
        self.awake.iter_mut().map(count).collect()
    }

    /// How many are loaded, and how many of those are awake.
    pub fn count(&self) -> (usize, usize) {
        (self.known.len(), self.awake.len())
    }
}
