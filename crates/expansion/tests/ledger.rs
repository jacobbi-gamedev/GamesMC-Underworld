//! Players and chunks are saved apart. Whatever a crash brings back, each brace is paid once.
use underforge_expansion::ledger::*;

const PRICE: i64 = 4;
const PLAYERS: usize = 2;
/// Anchors, each in a chunk of its own.
const PLACES: [Pos; 4] = [[8, 33, 1], [8, 33, -1], [-8, 33, 1], [16, 33, 1]];

fn cost() -> Cost {
    Cost {
        items: vec![("underforge:fibre".into(), PRICE as u32)],
        beats: 0,
    }
}

#[derive(Clone, Default)]
struct Player {
    ledger: Ledger,
    /// Can go below zero: only the changes matter here.
    fibre: i64,
    /// Every payment that this player remembers and was not given back.
    paid: Vec<i64>,
}

#[derive(Clone, Default)]
struct Chunk {
    log: Log,
    /// The brace that stands here: who built it, with which payment.
    brace: Option<(usize, i64)>,
    /// Every payment for a brace that this chunk remembers.
    built: Vec<(usize, i64)>,
}

/// The same numbers on every machine.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

/// Without `room` the player cannot take anything back yet.
fn settle(id: usize, player: &mut Player, chunk: &mut Chunk, at: [i32; 2], room: bool) {
    let found = player.ledger.compare(&chunk.log, id as u128, at);
    for payment in found.lost.into_iter().filter(|_| room) {
        player.fibre += PRICE;
        player.paid.retain(|number| *number != payment.number);
        player
            .ledger
            .refunded(&mut chunk.log, id as u128, payment.number);
    }
    for work in found.unpaid {
        if chunk.brace == Some((id, work.number)) {
            chunk.brace = None;
        }
        chunk.log.cleared(&work);
    }
    let again = player.ledger.compare(&chunk.log, id as u128, at);
    assert!(again.unpaid.is_empty() && (again.lost.is_empty() || !room));
}

#[test]
fn any_mix_of_old_and_new_files_is_put_right() {
    let mut crashes = 0;
    for seed in 1..400 {
        let mut dice = Dice(seed * 0x9E37_79B9);
        let mut players = [Player::default(), Player::default()];
        let mut chunks = PLACES.map(|_| Chunk::default());
        let keys = PLACES.map(chunk_of);
        let (mut old_players, mut old_chunks) = (players.clone(), chunks.clone());
        for turn in 0..200 {
            let id = dice.roll(PLAYERS);
            let c = dice.roll(chunks.len());
            let (player, chunk) = (&mut players[id], &mut chunks[c]);
            match dice.roll(12) {
                0..6 => {
                    settle(id, player, chunk, keys[c], dice.roll(3) > 0);
                    if chunk.brace.is_none() {
                        let log = &mut chunk.log;
                        player.ledger.pay(log, id as u128, turn, PLACES[c], cost());
                        let number = player.ledger.payments.last().unwrap().number;
                        player.fibre -= PRICE;
                        player.paid.push(number);
                        chunk.brace = Some((id, number));
                        chunk.built.push((id, number));
                    }
                }
                // Somebody breaks it. It gives nothing back.
                6..8 => chunk.brace = None,
                8 => old_players[id] = player.clone(),
                9 | 10 => old_chunks[c] = chunk.clone(),
                _ => {
                    crashes += 1;
                    players = old_players.clone();
                    chunks = old_chunks.clone();
                }
            }
        }
        for (id, player) in players.iter_mut().enumerate() {
            for (chunk, key) in chunks.iter_mut().zip(keys) {
                settle(id, player, chunk, key, true);
            }
            assert_eq!(player.fibre, -PRICE * player.paid.len() as i64);
            // Nobody paid for a brace that never was.
            for number in &player.paid {
                let built = |chunk: &Chunk| chunk.built.contains(&(id, *number));
                assert!(chunks.iter().any(built), "seed {seed}, payment {number}");
            }
        }
        // And no brace stands that nobody paid.
        for (builder, number) in chunks.iter().filter_map(|chunk| chunk.brace) {
            assert!(players[builder].paid.contains(&number), "seed {seed}");
        }
    }
    assert!(crashes > 1000);
}

#[test]
fn a_payment_that_the_world_forgot_comes_back_once() {
    let (mut ledger, mut log) = (Ledger::default(), Log::default());
    ledger.pay(&mut log, 7, 1000, PLACES[0], cost());
    let chunk = chunk_of(PLACES[0]);
    assert_eq!(ledger.compare(&log, 7, chunk), Difference::default());
    let found = ledger.compare(&Log::default(), 7, chunk);
    assert_eq!((found.lost.len(), found.unpaid.len()), (1, 0));
    assert_eq!(found.lost[0].cost, cost());
    // Not from a chunk that has nothing to do with it.
    let other = chunk_of(PLACES[1]);
    let found = ledger.compare(&Log::default(), 7, other);
    assert_eq!(found, Difference::default());
    let (paid, mut log) = (ledger.clone(), Log::default());
    ledger.refunded(&mut log, 7, 1000);
    assert_eq!(ledger.compare(&log, 7, chunk), Difference::default());
    // The chunk goes on and is saved, but the player's file is not: it still lists the payment.
    ledger.pay(&mut log, 7, 2000, PLACES[0], cost());
    assert_eq!(paid.compare(&log, 7, chunk).lost, paid.payments);
}

#[test]
fn work_that_nobody_paid_is_named_once_and_only_to_its_player() {
    let mut log = Log::default();
    Ledger::default().pay(&mut log, 7, 1000, PLACES[0], cost());
    let chunk = chunk_of(PLACES[0]);
    let found = Ledger::default().compare(&log, 7, chunk);
    assert_eq!((found.lost.len(), found.unpaid.len()), (0, 1));
    let found = Ledger::default().compare(&log, 8, chunk);
    assert_eq!(found, Difference::default());
    let work = log.work[0];
    log.cleared(&work);
    let found = Ledger::default().compare(&log, 7, chunk);
    assert_eq!(found, Difference::default());
    // The number of the lost time is not used again, even if the clock stands still.
    let mut ledger = Ledger::default();
    ledger.pay(&mut log, 7, 1000, PLACES[0], cost());
    assert_eq!(ledger.payments[0].number, 1001);
}

#[test]
fn both_sides_stay_small() {
    let (mut ledger, mut log) = (Ledger::default(), Log::default());
    for i in 0..1000 {
        ledger.pay(&mut log, 7, 0, PLACES[0], cost());
        log.work.iter().for_each(|w| assert_eq!(w.number, i + 1));
    }
    assert_eq!(ledger.payments.len(), Ledger::KEPT);
    assert_eq!((log.seen.len(), log.work.len()), (1, 1));
    let found = ledger.compare(&log, 7, chunk_of(PLACES[0]));
    assert_eq!(found, Difference::default());
}
