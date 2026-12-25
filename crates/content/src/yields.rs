//! What sources give: progress of a timed source between two visits, and strokes by hand.
//!
//! A timed source never ticks. It remembers when it was last counted, and the gain is worked out
//! when someone needs it. Times are game time in ticks.
use super::definitions::{Rules, Source, Work, carry_progress};

/// What a timed source saves. The adapter adds a version.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Store {
    /// Items it holds now. Never above `holds`, unless the definition was lowered later.
    pub amount: u32,
    /// The game time up to which `amount` and `elapsed` are counted.
    pub since: u64,
    /// Ticks spent on the unfinished product at `since`.
    pub elapsed: u64,
    /// Mounts at its site, itself included.
    pub mounts: u32,
}

impl Store {
    pub fn new(now: u64) -> Self {
        Self {
            amount: 0,
            since: now,
            elapsed: 0,
            mounts: 1,
        }
    }

    /// Counts everything made until `now`. A full source stops, and starts its next product only
    /// when there is room again. If the time went backwards, nothing is gained or lost.
    /// `None` if the source is not timed or its period does not fit; the store is then unchanged.
    #[must_use]
    pub fn settle(self, source: &Source, rules: &Rules, now: u64) -> Option<Self> {
        let Work::Timed { holds, .. } = source.work else {
            return None;
        };
        let period = source.period_at(self.mounts, false, rules.site_full)?;
        let total = self.elapsed.checked_add(now.saturating_sub(self.since))?;
        let made = total.checked_div(period)?;
        let each = u32::from(source.gives.count);
        let room = u32::from(holds).saturating_sub(self.amount) / each;
        let full = made >= u64::from(room);
        let made = if full { room } else { made as u32 };
        Some(Self {
            amount: self.amount + made * each,
            since: now,
            elapsed: if full { 0 } else { total % period },
            mounts: self.mounts,
        })
    }

    /// The same source at a site of another size, from `now` on. What was made until then counts
    /// at the old speed.
    #[must_use]
    pub fn resite(self, source: &Source, rules: &Rules, now: u64, mounts: u32) -> Option<Self> {
        let settled = self.settle(source, rules, now)?;
        let old = source.period_at(self.mounts, false, rules.site_full)?;
        let new = source.period_at(mounts, false, rules.site_full)?;
        Some(Self {
            elapsed: carry_progress(settled.elapsed, old, new)?,
            mounts,
            ..settled
        })
    }

    /// Ticks until the next product, for a settled store that is not full.
    pub fn wait(&self, source: &Source, rules: &Rules) -> Option<u64> {
        let period = source.period_at(self.mounts, false, rules.site_full)?;
        Some(period.saturating_sub(self.elapsed))
    }
}

/// For each of `mounts`, how many of them share its site: those at most `radius` away on every
/// axis, itself included.
pub fn share(mounts: &[[i32; 3]], radius: u32) -> Vec<u32> {
    let near = |a: &[i32; 3], b: &[i32; 3]| (0..3).all(|i| a[i].abs_diff(b[i]) <= radius);
    mounts
        .iter()
        .map(|one| mounts.iter().filter(|other| near(one, other)).count() as u32)
        .collect()
}

/// Work that a player keeps up by hand, such as stroking the reed. The game repeats a held use
/// every few ticks; a longer pause starts again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stroke {
    started: u64,
    last: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stroking {
    /// Ticks done of the period.
    Going(u64),
    Done,
}

impl Stroke {
    /// The longest pause between two uses that still counts as holding on, in ticks.
    pub const PAUSE: u64 = 10;

    pub fn begin(now: u64) -> Self {
        Self {
            started: now,
            last: now,
        }
    }

    /// The hand is still on it at `now`. After `Done` the next stroke has begun.
    pub fn keep(&mut self, now: u64, period: u32) -> Stroking {
        if now < self.last || now - self.last > Self::PAUSE {
            *self = Self::begin(now);
        }
        self.last = now;
        let done = now - self.started;
        if done < u64::from(period) {
            return Stroking::Going(done);
        }
        self.started = now;
        Stroking::Done
    }
}
