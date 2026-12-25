//! Networks of blocks in one level: which loaded blocks are joined, and when to share.
//!
//! The blocks are the truth. A [`Grid`] is worked out from them again after every load and is
//! never saved. Quantities stay in their blocks behind a [`Bank`] and pass through the [`Graph`]
//! only while one network is shared out, so a block that unloads takes nothing with it that is
//! not already in its own data. A network that has no work is not touched at all.
use super::Graph;
use std::collections::{BTreeMap, BTreeSet};

pub type Pos = [i32; 3];
/// The x and z of a chunk, in chunks.
pub type Chunk = [i32; 2];

/// What a block does in a network. One that neither makes nor holds only joins others.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Part {
    /// Makers of the same kind crowd each other.
    pub kind: usize,
    /// Units made in each beat.
    pub makes: u32,
    /// Units it can hold.
    pub holds: u64,
}

/// What stands at a position.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Seen {
    Unloaded,
    Other,
    Part(Part),
}

/// Makers of one kind that are at most `radius` apart on every axis share what `full` make.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub radius: u32,
    pub full: u32,
}

/// The quantities in the blocks.
pub trait Bank {
    /// `None` if the block cannot be read. It then takes no part and stays as it is.
    fn read(&mut self, pos: Pos) -> Option<u64>;
    /// Stores all of these or none, and says whether it did.
    fn write(&mut self, changes: &[(Pos, u64)]) -> bool;
}

#[derive(Debug)]
struct Cell {
    id: u32,
    part: Part,
    net: Option<u32>,
}

#[derive(Debug, Default)]
struct Net {
    members: Vec<Pos>,
    makers: Vec<Pos>,
    stores: Vec<Pos>,
    /// The stores were empty when somebody last drew from them. Sharing looks again.
    dry: bool,
}

/// The state of one network.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Summary {
    pub makers: usize,
    pub stores: usize,
    /// Units in the stores that can be read, and what those can hold.
    pub held: u128,
    pub holds: u128,
}

/// What a grid has done since it was made.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Work {
    pub looked: u64,
    pub shared: u64,
    pub made: u128,
}

#[derive(Debug)]
pub struct Grid {
    site: Site,
    graph: Graph,
    cells: BTreeMap<Pos, Cell>,
    places: BTreeMap<u32, Pos>,
    makers: BTreeSet<Pos>,
    nets: BTreeMap<u32, Net>,
    last_id: u32,
    last_net: u32,
    /// Positions to look at.
    changed: BTreeSet<Pos>,
    /// Unloaded positions next to a part.
    edge: BTreeSet<Pos>,
    /// Parts whose network must be worked out.
    loose: BTreeSet<Pos>,
    /// Networks to share out once.
    due: BTreeSet<u32>,
    /// Networks that make something in each beat.
    running: BTreeSet<u32>,
    work: Work,
}

fn neighbours([x, y, z]: Pos) -> impl Iterator<Item = Pos> {
    // A step out of the number range finds no block.
    [
        x.checked_sub(1).map(|x| [x, y, z]),
        x.checked_add(1).map(|x| [x, y, z]),
        y.checked_sub(1).map(|y| [x, y, z]),
        y.checked_add(1).map(|y| [x, y, z]),
        z.checked_sub(1).map(|z| [x, y, z]),
        z.checked_add(1).map(|z| [x, y, z]),
    ]
    .into_iter()
    .flatten()
}

fn chunk_of([x, _, z]: Pos) -> Chunk {
    [x >> 4, z >> 4]
}

/// The first and last position whose x is within a chunk, in the order of the sets.
fn columns([x, _]: Chunk) -> std::ops::RangeInclusive<Pos> {
    let low = x.saturating_mul(16);
    [low, i32::MIN, i32::MIN]..=[low.saturating_add(15), i32::MAX, i32::MAX]
}

impl Grid {
    pub fn new(site: Site) -> Self {
        Self {
            site,
            graph: Graph::new(),
            cells: BTreeMap::new(),
            places: BTreeMap::new(),
            makers: BTreeSet::new(),
            nets: BTreeMap::new(),
            last_id: 0,
            last_net: 0,
            changed: BTreeSet::new(),
            edge: BTreeSet::new(),
            loose: BTreeSet::new(),
            due: BTreeSet::new(),
            running: BTreeSet::new(),
            work: Work::default(),
        }
    }

    /// Whether nothing happens until something changes.
    pub fn is_idle(&self) -> bool {
        self.changed.is_empty()
            && self.loose.is_empty()
            && self.due.is_empty()
            && self.running.is_empty()
    }

    /// Something at `pos` appeared, went, or got other contents.
    pub fn changed(&mut self, pos: Pos) {
        self.changed.insert(pos);
    }

    /// Networks that stopped at the border of this chunk may go on in it.
    pub fn chunk_loaded(&mut self, chunk: Chunk) {
        let found = self.edge.range(columns(chunk)).copied();
        self.changed
            .extend(found.filter(|pos| chunk_of(*pos) == chunk));
    }

    /// Forgets the parts in a chunk. Their quantities are in their own data.
    pub fn chunk_unloaded(&mut self, chunk: Chunk) {
        let found = self.cells.range(columns(chunk)).map(|(pos, _)| *pos);
        let gone: Vec<Pos> = found.filter(|pos| chunk_of(*pos) == chunk).collect();
        for pos in &gone {
            self.remove(*pos);
        }
        for pos in gone {
            self.note_edge(pos);
        }
    }

    fn note_edge(&mut self, pos: Pos) {
        if neighbours(pos).any(|near| self.cells.contains_key(&near)) {
            self.edge.insert(pos);
        } else {
            self.edge.remove(&pos);
        }
    }

    /// Looks at up to `budget` positions. A network that takes longer is found in pieces, which is
    /// safe, because joining moves nothing by itself.
    pub fn update(&mut self, budget: usize, mut look: impl FnMut(Pos) -> Seen) {
        for _ in 0..budget {
            let Some(pos) = self.changed.pop_first() else {
                break;
            };
            self.work.looked += 1;
            match look(pos) {
                Seen::Unloaded => {
                    self.remove(pos);
                    self.note_edge(pos);
                    continue;
                }
                Seen::Other => self.remove(pos),
                Seen::Part(part) => self.put(pos, part),
            }
            self.edge.remove(&pos);
        }
        while let Some(pos) = self.loose.pop_first() {
            self.form(pos);
        }
    }

    fn put(&mut self, pos: Pos, part: Part) {
        if let Some(cell) = self.cells.get(&pos) {
            if cell.part == part {
                if let Some(net) = cell.net {
                    self.wake(net);
                }
                return;
            }
            self.remove(pos);
        }
        while self.places.contains_key(&self.last_id) {
            self.last_id = self.last_id.wrapping_add(1);
        }
        let id = self.last_id;
        if self.graph.add(id, part.holds, 0).is_err() {
            return;
        }
        let net = None;
        self.cells.insert(pos, Cell { id, part, net });
        self.places.insert(id, pos);
        self.loose.insert(pos);
        if part.makes > 0 {
            self.makers.insert(pos);
        }
        for near in neighbours(pos) {
            match self.cells.get(&near) {
                Some(other) => {
                    // Both exist and were not linked, so this cannot fail.
                    let _ = self.graph.connect(id, other.id);
                    self.dissolve(near);
                }
                None => {
                    self.changed.insert(near);
                }
            }
        }
    }

    fn remove(&mut self, pos: Pos) {
        self.dissolve(pos);
        self.loose.remove(&pos);
        self.makers.remove(&pos);
        if let Some(cell) = self.cells.remove(&pos) {
            self.places.remove(&cell.id);
            // What it held is in the block's own data.
            let _ = self.graph.remove(cell.id);
        }
    }

    /// Marks the network at `pos` to be worked out again.
    fn dissolve(&mut self, pos: Pos) {
        let Some(id) = self.cells.get(&pos).and_then(|cell| cell.net) else {
            return;
        };
        self.due.remove(&id);
        self.running.remove(&id);
        for member in self.nets.remove(&id).unwrap_or_default().members {
            if let Some(cell) = self.cells.get_mut(&member) {
                cell.net = None;
                self.loose.insert(member);
            }
        }
    }

    fn form(&mut self, start: Pos) {
        let Some(cell) = self.cells.get(&start) else {
            return;
        };
        while self.nets.contains_key(&self.last_net) {
            self.last_net = self.last_net.wrapping_add(1);
        }
        let id = self.last_net;
        let mut net = Net::default();
        for node in self.graph.component(cell.id).unwrap_or_default() {
            let Some(pos) = self.places.get(&node) else {
                continue;
            };
            let Some(cell) = self.cells.get_mut(pos) else {
                continue;
            };
            cell.net = Some(id);
            self.loose.remove(pos);
            net.members.push(*pos);
            if cell.part.makes > 0 {
                net.makers.push(*pos);
            }
            if cell.part.holds > 0 {
                net.stores.push(*pos);
            }
        }
        self.nets.insert(id, net);
        self.wake(id);
    }

    /// Lets a network share once. If it can make something, it runs until it is full.
    fn wake(&mut self, id: u32) {
        let Some(net) = self.nets.get(&id).filter(|net| !net.stores.is_empty()) else {
            return;
        };
        self.due.insert(id);
        if !net.makers.is_empty() {
            self.running.insert(id);
        }
    }

    /// Shares out every network that changed. With `beat`, those that run also make their units.
    /// Returns a store of each network whose result could not be saved. Such a network keeps what
    /// it had and rests until one of its blocks changes.
    pub fn settle(&mut self, beat: bool, bank: &mut impl Bank) -> Vec<Pos> {
        let mut nets = std::mem::take(&mut self.due);
        if beat {
            nets.extend(&self.running);
        }
        let nets = nets.into_iter();
        nets.filter_map(|id| self.share(id, beat, bank)).collect()
    }

    fn share(&mut self, id: u32, beat: bool, bank: &mut impl Bank) -> Option<Pos> {
        let net = self.nets.get(&id)?;
        self.work.shared += 1;
        let mut made = 0;
        if beat && self.running.contains(&id) {
            made = net.makers.iter().map(|pos| self.output(*pos)).sum();
        }
        // Each store with its node, what it held and what of that is above its limit, which can
        // only happen after the limit was lowered. That part stays where it is.
        let mut stores = Vec::with_capacity(net.stores.len());
        let mut left = made;
        for pos in &net.stores {
            let (Some(cell), Some(held)) = (self.cells.get(pos), bank.read(*pos)) else {
                continue;
            };
            let _ = self.graph.extract(cell.id, u64::MAX);
            let fits = self.graph.insert(cell.id, held).unwrap_or(0);
            left -= self.graph.insert(cell.id, left).unwrap_or(0);
            stores.push((*pos, cell.id, held, held - fits));
        }
        self.graph
            .balance(stores.iter().map(|(_, node, ..)| *node).collect());
        let mut room = false;
        let mut changes = Vec::new();
        for (pos, node, held, over) in stores {
            let amount = self.graph.amount(node).unwrap_or(0);
            let limit = self.cells.get(&pos).map_or(0, |cell| cell.part.holds);
            room |= amount < limit;
            if amount + over != held {
                changes.push((pos, amount + over));
            }
        }
        let runs = room && !net.makers.is_empty();
        if let Some(net) = self.nets.get_mut(&id) {
            net.dry = false;
        }
        if let Some((pos, _)) = changes.first()
            && !bank.write(&changes)
        {
            self.running.remove(&id);
            return Some(*pos);
        }
        self.work.made += u128::from(made - left);
        if runs {
            self.running.insert(id);
        } else {
            self.running.remove(&id);
        }
        None
    }

    /// What a maker gives in a beat at its site, rounded down. Only makers that have a store in
    /// reach count.
    pub fn output(&self, pos: Pos) -> u64 {
        let Some(maker) = self.cells.get(&pos) else {
            return 0;
        };
        let radius = self.site.radius;
        let reach = radius.min(i32::MAX as u32) as i32;
        let low = [pos[0].saturating_sub(reach), i32::MIN, i32::MIN];
        let high = [pos[0].saturating_add(reach), i32::MAX, i32::MAX];
        let count = self.makers.range(low..=high).filter(|other| {
            let near = (0..3).all(|axis| pos[axis].abs_diff(other[axis]) <= radius);
            let cell = self.cells.get(*other).filter(|_| near);
            let cell = cell.filter(|cell| cell.part.kind == maker.part.kind);
            let net = cell.and_then(|cell| self.nets.get(&cell.net?));
            net.is_some_and(|net| !net.stores.is_empty())
        });
        let full = u64::from(self.site.full.max(1));
        let count = (count.count() as u64).max(full);
        // The product of two u32 fits.
        u64::from(maker.part.makes) * full / count
    }

    /// Whether `draw` may find something here. Cheap, for those who ask in each beat.
    pub fn may_give(&self, pos: Pos) -> bool {
        let net = self.cells.get(&pos).and_then(|cell| cell.net);
        let net = net.and_then(|net| self.nets.get(&net));
        net.is_some_and(|net| !net.dry && !net.stores.is_empty())
    }

    /// Takes up to `amount` out of the stores of the network at `pos` and returns what it took,
    /// which is nothing if the result could not be saved. The rest is shared at the next settling.
    pub fn draw(&mut self, pos: Pos, amount: u64, bank: &mut impl Bank) -> u64 {
        if amount == 0 || !self.may_give(pos) {
            return 0;
        }
        let Some(id) = self.cells.get(&pos).and_then(|cell| cell.net) else {
            return 0;
        };
        let Some(net) = self.nets.get_mut(&id) else {
            return 0;
        };
        let mut left = amount;
        let mut changes = Vec::new();
        for store in &net.stores {
            let held = bank.read(*store).unwrap_or(0);
            let part = held.min(left);
            if part > 0 {
                changes.push((*store, held - part));
                left -= part;
            }
            if left == 0 {
                break;
            }
        }
        if changes.is_empty() {
            net.dry = true;
            return 0;
        }
        if !bank.write(&changes) {
            return 0;
        }
        self.wake(id);
        amount - left
    }

    /// The network at `pos`, or `None` if no known part is there.
    pub fn summary(&self, pos: Pos, bank: &mut impl Bank) -> Option<Summary> {
        let net = self.nets.get(&self.cells.get(&pos)?.net?)?;
        let mut found = Summary {
            makers: net.makers.len(),
            stores: net.stores.len(),
            ..Summary::default()
        };
        for store in &net.stores {
            if let Some(held) = bank.read(*store) {
                found.held += u128::from(held);
                let limit = self.cells.get(store).map_or(0, |cell| cell.part.holds);
                found.holds += u128::from(limit);
            }
        }
        Some(found)
    }

    /// Networks with a store, and how many of those run.
    pub fn count(&self) -> (usize, usize) {
        let stores = self.nets.values().filter(|net| !net.stores.is_empty());
        (stores.count(), self.running.len())
    }

    pub fn work(&self) -> Work {
        self.work
    }
}
