//! Pays for a change of the world exactly once, even across a crash.
//!
//! A player and a chunk are saved in different files, at different times. After a crash one can be
//! newer than the other: a brace stands but was never paid for, or it was paid for and is gone. So
//! each payment gets a number that is written down twice, with the money in the player's [`Ledger`]
//! and with the block in the chunk's [`Log`]. Each file is whole in itself, so comparing the two
//! tells which side is missing.
//!
//! A file is always one moment of its past. Therefore a chunk that has seen number `n` of a player
//! has seen all the earlier ones at that chunk too, except for those that it lists as missing.

/// A block position: x, y, z.
pub type Pos = [i32; 3];

/// What one step takes from a player.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Cost {
    /// Item ids with their counts.
    pub items: Vec<(String, u32)>,
    /// Beats of a cord.
    pub beats: u32,
}

/// A payment, in the player's file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Payment {
    pub number: i64,
    /// The block that was paid for. For a strip, its top.
    pub pos: Pos,
    pub cost: Cost,
}

/// The latest payments of one player, oldest first.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Ledger {
    /// Payments up to this number are too old to be listed. They count as settled.
    pub settled: i64,
    pub payments: Vec<Payment>,
}

/// Work that was done, in the chunk's file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Work {
    pub player: u128,
    pub number: i64,
    pub pos: Pos,
}

/// What was paid for in one chunk. Its size is limited by the anchors and strips in the chunk and
/// by the players who ever paid there.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Log {
    /// The latest number of each player.
    pub seen: Vec<(u128, i64)>,
    /// The latest work at each position.
    pub work: Vec<Work>,
    /// Payments that never arrived here. Some wait to be given back. For the others, the player's
    /// file can still list them if the next crash comes before it is saved. Only crashes add to it.
    pub missing: Vec<(u128, i64)>,
}

/// What to put right between a player and a chunk.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Difference {
    /// Paid, but the chunk never saw it: give the cost back.
    pub lost: Vec<Payment>,
    /// Done, but this player never paid: undo it, or collect the cost.
    pub unpaid: Vec<Work>,
}

pub fn chunk_of(pos: Pos) -> [i32; 2] {
    [pos[0] >> 4, pos[2] >> 4]
}

impl Ledger {
    /// Payments that are listed. A brace takes four seconds and the game saves every five minutes,
    /// so both files are safe before a payment leaves the list.
    pub const KEPT: usize = 128;

    /// The number of the next payment. `clock` is the time of day in any unit that only grows, so
    /// that a number is never used again after a crash took the ledger back.
    fn next(&self, log: &Log, player: u128, clock: i64) -> i64 {
        let own = self.payments.last().map_or(self.settled, |p| p.number);
        let seen = log.seen(player);
        clock.max(own.max(self.settled).max(seen) + 1)
    }

    /// Writes one payment down on both sides. Settle this player and chunk first; what cannot be
    /// given back yet stays due.
    pub fn pay(&mut self, log: &mut Log, player: u128, clock: i64, pos: Pos, cost: Cost) {
        let number = self.next(log, player, clock);
        for payment in self.compare(log, player, chunk_of(pos)).lost {
            log.miss(player, payment.number);
        }
        self.payments.push(Payment { number, pos, cost });
        if self.payments.len() > Self::KEPT {
            self.settled = self.payments.remove(0).number;
        }
        log.seen.retain(|(other, _)| *other != player);
        log.seen.push((player, number));
        log.work.retain(|work| work.pos != pos);
        log.work.push(Work {
            player,
            number,
            pos,
        });
    }

    /// Compares the two sides for one chunk.
    pub fn compare(&self, log: &Log, player: u128, chunk: [i32; 2]) -> Difference {
        let seen = log.seen(player);
        let lost = |p: &&Payment| {
            let missing = log.missing.contains(&(player, p.number));
            chunk_of(p.pos) == chunk && (p.number > seen || missing)
        };
        let paid = |number| self.payments.iter().any(|p| p.number == number);
        let unpaid = |w: &&Work| w.player == player && w.number > self.settled && !paid(w.number);
        Difference {
            lost: self.payments.iter().filter(lost).cloned().collect(),
            unpaid: log.work.iter().filter(unpaid).copied().collect(),
        }
    }

    /// The cost of this payment was given back.
    pub fn refunded(&mut self, log: &mut Log, player: u128, number: i64) {
        self.payments.retain(|p| p.number != number);
        log.miss(player, number);
    }
}

impl Log {
    fn seen(&self, player: u128) -> i64 {
        let seen = self.seen.iter().find(|(other, _)| *other == player);
        seen.map_or(i64::MIN, |(_, number)| *number)
    }

    fn miss(&mut self, player: u128, number: i64) {
        if !self.missing.contains(&(player, number)) {
            self.missing.push((player, number));
        }
    }

    /// This work was undone, or its cost was collected.
    pub fn cleared(&mut self, done: &Work) {
        self.work.retain(|work| work != done);
    }
}
