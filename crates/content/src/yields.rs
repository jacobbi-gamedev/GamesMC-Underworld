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
    /// Ticks spent on the unfinished product at `since`, at the speed of that moment.
    pub elapsed: u64,
    /// Mounts at its site, itself included.
    pub mounts: u32,
    /// The game time at which the rock around it is still again.
    pub loud_until: u64,
}

impl Store {
    pub fn new(now: u64) -> Self {
        Self {
            amount: 0,
            since: now,
            elapsed: 0,
            mounts: 1,
            loud_until: 0,
        }
    }

    pub fn is_loud(&self) -> bool {
        self.since < self.loud_until
    }

    fn period(&self, source: &Source, rules: &Rules) -> Option<u64> {
        source.period_at(self.mounts, self.is_loud(), rules.site_full)
    }

    /// Counts everything made until `now`. A full source stops, and starts its next product only
    /// when there is room again. If the time went backwards, nothing is gained or lost.
    /// `None` if the source is not timed or its period does not fit; the store is then unchanged.
    #[must_use]
    pub fn settle(self, source: &Source, rules: &Rules, now: u64) -> Option<Self> {
        if self.is_loud() && self.loud_until <= now {
            let still = Self {
                since: self.loud_until,
                ..self
            };
            let loud = self.count(source, self.period(source, rules)?, self.loud_until)?;
            let new = still.period(source, rules)?;
            let elapsed = carry_progress(loud.elapsed, self.period(source, rules)?, new)?;
            return Self { elapsed, ..loud }.count(source, new, now);
        }
        self.count(source, self.period(source, rules)?, now)
    }

    /// Counts until `now` at one speed.
    fn count(self, source: &Source, period: u64, now: u64) -> Option<Self> {
        let Work::Timed { holds, .. } = source.work else {
            return None;
        };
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
            // A clock that went back takes the hum along, or it would last longer.
            loud_until: self
                .loud_until
                .saturating_sub(self.since.saturating_sub(now)),
        })
    }

    /// The same source from `now` on, at a site of `mounts` and in rock that is loud until
    /// `loud_until` at least. What was made until then counts at the old speed.
    #[must_use]
    pub fn resite(
        self,
        source: &Source,
        rules: &Rules,
        now: u64,
        mounts: u32,
        loud_until: u64,
    ) -> Option<Self> {
        let old = self.settle(source, rules, now)?;
        let new = Self {
            mounts,
            loud_until: old.loud_until.max(loud_until),
            ..old
        };
        let (from, to) = (old.period(source, rules)?, new.period(source, rules)?);
        Some(Self {
            elapsed: carry_progress(old.elapsed, from, to)?,
            ..new
        })
    }

    /// Ticks until the next product, for a settled store that is not full.
    pub fn wait(&self, source: &Source, rules: &Rules) -> Option<u64> {
        let left = self.period(source, rules)?.saturating_sub(self.elapsed);
        let loud = self.loud_until.saturating_sub(self.since);
        if loud == 0 || left <= loud {
            return Some(left);
        }
        // The hum ends first, and the rest goes at the other speed.
        let end = self.settle(source, rules, self.loud_until)?;
        Some(loud + end.wait(source, rules)?)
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
