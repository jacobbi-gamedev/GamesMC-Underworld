//! A small world of blocks with their own data, whose chunks come and go as in the game.
use std::collections::{BTreeMap, BTreeSet};
use underforge_networks::grid::{Bank, Chunk, Grid, Part, Pos, Seen, Site};

const SITE: Site = Site { radius: 4, full: 2 };
const MAKER: Part = Part {
    kind: 0,
    makes: 40,
    holds: 0,
};
const WIRE: Part = Part {
    kind: 1,
    makes: 0,
    holds: 0,
};
const STORE: Part = Part {
    kind: 2,
    makes: 0,
    holds: 1000,
};

#[derive(Default)]
struct World {
    blocks: BTreeMap<Pos, (Part, u64)>,
    unloaded: BTreeSet<Chunk>,
    /// Stores whose data cannot be understood.
    sealed: BTreeSet<Pos>,
    refuse: bool,
    writes: usize,
}

fn chunk([x, _, z]: Pos) -> Chunk {
    [x.div_euclid(16), z.div_euclid(16)]
}

impl World {
    fn loaded(&self, pos: Pos) -> bool {
        !self.unloaded.contains(&chunk(pos))
    }

    fn look(&self, pos: Pos) -> Seen {
        match self.blocks.get(&pos) {
            _ if !self.loaded(pos) => Seen::Unloaded,
            Some((part, _)) => Seen::Part(*part),
            None => Seen::Other,
        }
    }

    fn total(&self) -> u64 {
        self.blocks.values().map(|(_, amount)| amount).sum()
    }

    fn at(&self, x: i32) -> u64 {
        self.blocks[&[x, 0, 0]].1
    }
}

impl Bank for World {
    fn read(&mut self, pos: Pos) -> Option<u64> {
        let (_, amount) = self.blocks.get(&pos)?;
        (self.loaded(pos) && !self.sealed.contains(&pos)).then_some(*amount)
    }

    fn write(&mut self, changes: &[(Pos, u64)]) -> bool {
        self.writes += 1;
        if self.refuse {
            return false;
        }
        for (pos, amount) in changes {
            assert!(self.loaded(*pos) && !self.sealed.contains(pos));
            self.blocks.get_mut(pos).unwrap().1 = *amount;
        }
        true
    }
}

struct Game {
    world: World,
    grid: Grid,
}

impl Game {
    fn new(blocks: &[(i32, Part, u64)]) -> Self {
        let mut game = Self {
            world: World::default(),
            grid: Grid::new(SITE),
        };
        for (x, part, amount) in blocks {
            game.place([*x, 0, 0], *part, *amount);
        }
        game.tick(false);
        game
    }

    fn place(&mut self, pos: Pos, part: Part, amount: u64) {
        self.world.blocks.insert(pos, (part, amount));
        self.grid.changed(pos);
    }

    fn take(&mut self, pos: Pos) -> u64 {
        self.grid.changed(pos);
        self.world.blocks.remove(&pos).map_or(0, |(_, n)| n)
    }

    fn unload(&mut self, chunk: Chunk) {
        if self.world.unloaded.insert(chunk) {
            self.grid.chunk_unloaded(chunk);
        }
    }

    /// As in the game, only stores announce themselves. The rest is found from them.
    fn load(&mut self, chunk: Chunk) {
        if self.world.unloaded.remove(&chunk) {
            self.grid.chunk_loaded(chunk);
            for (pos, (part, _)) in &self.world.blocks {
                if self::chunk(*pos) == chunk && part.holds > 0 {
                    self.grid.changed(*pos);
                }
            }
        }
    }

    /// As in the game, an idle grid is not visited.
    fn tick(&mut self, beat: bool) -> Vec<Pos> {
        if self.grid.is_idle() {
            return Vec::new();
        }
        let world = &self.world;
        self.grid.update(usize::MAX, |pos| world.look(pos));
        self.grid.settle(beat, &mut self.world)
    }

    fn beats(&mut self, count: usize) {
        for _ in 0..count {
            self.tick(true);
        }
    }

    fn restart(&mut self) {
        self.grid = Grid::new(SITE);
        for chunk in self.chunks() {
            self.world.unloaded.insert(chunk);
        }
        for chunk in self.chunks() {
            self.load(chunk);
        }
    }

    fn chunks(&self) -> BTreeSet<Chunk> {
        self.world.blocks.keys().map(|pos| chunk(*pos)).collect()
    }
}

#[test]
fn a_maker_fills_a_store_through_wires_and_then_everything_rests() {
    let mut game = Game::new(&[(0, MAKER, 0), (1, WIRE, 0), (2, WIRE, 0), (3, STORE, 970)]);
    assert_eq!(game.world.at(3), 970, "nothing is made between beats");
    game.beats(1);
    assert_eq!(game.world.at(3), 1000, "only what fits is made");
    assert_eq!(game.grid.work().made, 30);
    assert_eq!(game.grid.count(), (1, 0));
    let (work, writes) = (game.grid.work(), game.world.writes);
    game.beats(100);
    assert_eq!((game.grid.work(), game.world.writes), (work, writes));
}

#[test]
fn a_network_without_a_store_or_without_a_maker_rests() {
    let mut game = Game::new(&[(0, MAKER, 0), (1, WIRE, 0), (5, STORE, 7), (6, STORE, 0)]);
    assert_eq!((game.world.at(5), game.world.at(6)), (4, 3));
    assert_eq!(game.grid.count(), (1, 0));
    let work = game.grid.work();
    game.beats(100);
    assert_eq!(game.grid.work(), work);
}

#[test]
fn a_cut_stops_the_flow_and_a_repair_starts_it_again() {
    let mut game = Game::new(&[(0, MAKER, 0), (1, STORE, 0), (2, WIRE, 0), (3, STORE, 0)]);
    game.beats(3);
    assert_eq!((game.world.at(1), game.world.at(3)), (60, 60));
    game.take([2, 0, 0]);
    game.beats(2);
    assert_eq!((game.world.at(1), game.world.at(3)), (140, 60));
    game.place([2, 0, 0], WIRE, 0);
    game.tick(false);
    assert_eq!((game.world.at(1), game.world.at(3)), (100, 100));
    game.beats(1);
    assert_eq!(game.world.total(), 240);
}

#[test]
fn an_unloaded_part_keeps_its_amount_and_the_rest_goes_on() {
    let mut game = Game::new(&[
        (14, MAKER, 0),
        (15, STORE, 10),
        (16, WIRE, 0),
        (17, STORE, 10),
    ]);
    game.unload([1, 0]);
    game.beats(2);
    assert_eq!((game.world.at(15), game.world.at(17)), (90, 10));
    game.load([1, 0]);
    game.tick(false);
    assert_eq!((game.world.at(15), game.world.at(17)), (50, 50));
    // The wire is in the chunk that comes last, and nothing in it announces itself.
    game.take([17, 0, 0]);
    game.place([32, 0, 0], STORE, 0);
    for x in 17..32 {
        game.place([x, 0, 0], WIRE, 0);
    }
    game.unload([1, 0]);
    game.tick(false);
    assert_eq!(game.world.at(32), 0);
    game.load([1, 0]);
    game.tick(false);
    assert_eq!((game.world.at(15), game.world.at(32)), (25, 25));
}

#[test]
fn an_unreadable_store_is_left_alone() {
    let mut game = Game::new(&[(0, MAKER, 0), (1, STORE, 5), (2, STORE, 999)]);
    game.world.sealed.insert([2, 0, 0]);
    let before = game.world.at(2);
    game.beats(100);
    assert_eq!((game.world.at(1), game.world.at(2)), (1000, before));
    assert_eq!(game.grid.count(), (1, 0));
}

#[test]
fn a_refused_save_changes_nothing_and_stops_the_network_until_it_changes() {
    let mut game = Game::new(&[(0, MAKER, 0), (1, STORE, 5)]);
    game.world.refuse = true;
    assert_eq!(game.tick(true), [[1, 0, 0]]);
    game.world.refuse = false;
    assert!(game.tick(true).is_empty());
    assert_eq!((game.world.at(1), game.grid.work().made), (5, 0));
    game.grid.changed([1, 0, 0]);
    game.beats(2);
    assert_eq!((game.world.at(1), game.grid.work().made), (85, 80));
}

#[test]
fn a_store_above_a_lowered_limit_keeps_its_surplus() {
    let mut game = Game::new(&[(0, STORE, 1500), (1, STORE, 0)]);
    assert_eq!((game.world.at(0), game.world.at(1)), (1000, 500));
    game.beats(3);
    assert_eq!(game.world.total(), 1500);
}

#[test]
fn drawing_takes_once_from_any_part_and_starts_the_makers_again() {
    let mut game = Game::new(&[
        (0, MAKER, 0),
        (1, STORE, 1000),
        (2, WIRE, 0),
        (3, STORE, 1000),
    ]);
    assert!(game.grid.is_idle());
    assert_eq!(game.grid.draw([2, 0, 0], 1500, &mut game.world), 1500);
    assert_eq!(game.world.total(), 500);
    game.tick(true);
    assert_eq!((game.world.at(1), game.world.at(3)), (270, 270));
    // More than there is gives what there is.
    assert_eq!(game.grid.draw([0, 0, 0], 9999, &mut game.world), 540);
    game.tick(true);
    assert_eq!(game.world.total(), 40);
    assert_eq!(game.grid.draw([9, 0, 0], 10, &mut game.world), 0);
    game.world.refuse = true;
    assert_eq!(game.grid.draw([2, 0, 0], 10, &mut game.world), 0);
    assert_eq!(game.world.total(), 40);
}

#[test]
fn an_empty_network_is_asked_only_once_until_something_comes() {
    let mut game = Game::new(&[(0, WIRE, 0), (1, STORE, 0)]);
    let pos = [0, 0, 0];
    assert!(game.grid.may_give(pos));
    assert_eq!(game.grid.draw(pos, 10, &mut game.world), 0);
    assert!(!game.grid.may_give(pos) && game.grid.is_idle());
    game.place([1, 0, 0], STORE, 30);
    game.tick(false);
    assert!(game.grid.may_give(pos));
    assert_eq!(game.grid.draw(pos, 10, &mut game.world), 10);
    game.take([1, 0, 0]);
    game.tick(false);
    assert!(!game.grid.may_give(pos), "no store is left");
}

#[test]
fn makers_close_together_share_what_two_would_make() {
    let mut game = Game::new(&[(0, STORE, 0)]);
    let makers: [Pos; 5] = [[1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0]];
    for (count, each) in [(1, 40), (2, 40), (3, 26), (4, 20), (5, 16)] {
        game.place(makers[count - 1], MAKER, 0);
        game.tick(false);
        assert_eq!(game.grid.output([1, 0, 0]), each);
        let before = game.world.total();
        game.beats(1);
        assert_eq!(game.world.total() - before, each * count as u64);
    }
    // One that is not joined to a store does not count.
    game.place([3, 1, 3], MAKER, 0);
    game.tick(false);
    assert_eq!(game.grid.output([1, 0, 0]), 16);
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % limit
    }
}

/// The networks worked out from the blocks alone.
fn joined(world: &World) -> BTreeMap<Pos, usize> {
    let mut found = BTreeMap::new();
    let parts = world.blocks.keys().filter(|pos| world.loaded(**pos));
    let parts: Vec<Pos> = parts.copied().collect();
    for (number, start) in parts.iter().enumerate() {
        let mut next = vec![*start];
        while let Some(pos) = next.pop() {
            if found.contains_key(&pos) {
                continue;
            }
            found.insert(pos, number);
            next.extend(parts.iter().filter(|other| {
                let apart: u32 = (0..3).map(|i| pos[i].abs_diff(other[i])).sum();
                apart == 1
            }));
        }
    }
    found
}

#[test]
fn random_building_breaking_unloading_and_restarting_loses_and_doubles_nothing() {
    for seed in 1..=8 {
        let mut random = Random(0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(seed));
        let mut game = Game::new(&[]);
        let mut expected = 0;
        for step in 0..1500 {
            // Around the corner of four chunks, so that every network can be cut by one.
            let axis = |random: &mut Random| random.below(6) as i32 - 3;
            let pos = [axis(&mut random), axis(&mut random) / 2, axis(&mut random)];
            let chunk = [random.below(2) as i32 - 1, random.below(2) as i32 - 1];
            match random.below(12) {
                0..=5 if game.world.loaded(pos) => {
                    expected -= game.take(pos);
                    let part = [MAKER, WIRE, WIRE, STORE][random.below(4) as usize];
                    let amount = match part.holds {
                        0 => 0,
                        holds => random.below(holds + 1),
                    };
                    expected += amount;
                    game.place(pos, part, amount);
                }
                6..=8 if game.world.loaded(pos) => expected -= game.take(pos),
                9 => game.unload(chunk),
                10 => game.load(chunk),
                11 if step % 7 == 0 => game.restart(),
                _ => {}
            }
            let made = game.grid.work().made;
            let budget = 1 + random.below(40) as usize;
            let world = &game.world;
            game.grid.update(budget, |pos| world.look(pos));
            let stopped = game.grid.settle(step % 3 == 0, &mut game.world);
            assert!(stopped.is_empty());
            expected += (game.grid.work().made - made) as u64;
            if step % 4 == 0 {
                expected -= game.grid.draw(pos, random.below(300), &mut game.world);
            }
            assert_eq!(game.world.total(), expected, "seed {seed}, step {step}");

            if step % 25 == 0 {
                game.tick(false);
                let joined = joined(&game.world);
                for (pos, number) in &joined {
                    let members = joined.iter().filter(|(_, other)| *other == number);
                    let stores: Vec<Pos> = members
                        .map(|(pos, _)| *pos)
                        .filter(|pos| game.world.blocks[pos].0.holds > 0)
                        .collect();
                    let held: u64 = stores.iter().map(|pos| game.world.blocks[pos].1).sum();
                    // A network without a store may be unknown after a load.
                    let summary = game.grid.summary(*pos, &mut game.world);
                    if !stores.is_empty() {
                        let summary = summary.unwrap();
                        assert_eq!(summary.stores, stores.len(), "seed {seed}, step {step}");
                        assert_eq!(summary.held, u128::from(held));
                    }
                    assert!(game.world.blocks[pos].1 <= 1000);
                }
            }
        }
    }
}

#[test]
fn a_large_idle_network_costs_nothing_and_a_running_one_reads_only_its_stores() {
    let mut game = Game::new(&[(0, MAKER, 0), (10_001, STORE, 0)]);
    for x in 1..=10_000 {
        game.place([x, 0, 0], WIRE, 0);
    }
    game.tick(false);
    let looked = game.grid.work().looked;
    game.beats(25);
    assert_eq!(game.world.at(10_001), 1000);
    assert_eq!(game.grid.work().looked, looked);
    assert_eq!(game.grid.count(), (1, 0));
}
