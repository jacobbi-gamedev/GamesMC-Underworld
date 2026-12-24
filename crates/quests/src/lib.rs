//! Server-owned quest progress. Commit a complete snapshot before replying to a claim.
use std::collections::{BTreeMap, BTreeSet};

mod generated;
pub use generated::{FINGERPRINT, QUESTS};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Quest {
    pub id: &'static str,
    pub requires: &'static [&'static str],
    pub event: &'static str,
    pub count: u32,
    pub reward: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidQuest(&'static str),
    DuplicateQuest(&'static str),
    MissingPrerequisite(&'static str),
    DuplicatePrerequisite(&'static str),
    Cycle,
    UnknownQuest,
    InvalidEvent,
    SequenceGap,
    Incomplete,
    AlreadyClaimed,
    CreditOverflow,
    UnsupportedVersion,
    CatalogMismatch,
    WrongPlayer,
    InvalidSave,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Progress {
    pub count: u32,
    pub claimed: bool,
}

#[derive(Debug)]
pub struct Catalog {
    quests: BTreeMap<&'static str, Quest>,
    by_event: BTreeMap<&'static str, Vec<Quest>>,
}

impl Catalog {
    /// Only the generated definitions correspond to the fingerprint in saves.
    pub fn generated() -> Result<Self, Error> {
        Self::new(QUESTS)
    }

    /// Validate every component of the graph, regardless of declaration order.
    fn new(definitions: &[Quest]) -> Result<Self, Error> {
        let mut quests = BTreeMap::new();
        for &q in definitions {
            if q.id.is_empty()
                || q.id.chars().any(char::is_whitespace)
                || q.event.is_empty()
                || q.count == 0
                || q.reward == 0
            {
                return Err(Error::InvalidQuest(q.id));
            }
            if quests.insert(q.id, q).is_some() {
                return Err(Error::DuplicateQuest(q.id));
            }
        }
        let mut remaining = BTreeMap::<_, usize>::new();
        for q in definitions {
            let mut seen = BTreeSet::new();
            for &id in q.requires {
                if !quests.contains_key(id) {
                    return Err(Error::MissingPrerequisite(id));
                }
                if !seen.insert(id) {
                    return Err(Error::DuplicatePrerequisite(id));
                }
                *remaining.entry(id).or_default() += 1;
            }
        }
        // Peel leaves first. Dependents must see pre-event parent counts.
        let mut ready: Vec<_> = quests
            .values()
            .filter(|q| !remaining.contains_key(q.id))
            .copied()
            .collect();
        let mut by_event = BTreeMap::<_, Vec<Quest>>::new();
        let mut visited = 0;
        while let Some(q) = ready.pop() {
            visited += 1;
            by_event.entry(q.event).or_default().push(q);
            for &id in q.requires {
                let pending = remaining
                    .get_mut(id)
                    .ok_or(Error::MissingPrerequisite(id))?;
                *pending -= 1;
                if *pending == 0 {
                    ready.push(*quests.get(id).ok_or(Error::MissingPrerequisite(id))?);
                }
            }
        }
        if visited != quests.len() {
            return Err(Error::Cycle);
        }
        Ok(Self { quests, by_event })
    }

    pub fn start(&self, player: u128) -> Player<'_> {
        Player {
            catalog: self,
            player,
            sequence: 0,
            credits: 0,
            states: self
                .quests
                .keys()
                .map(|&id| (id, Progress::default()))
                .collect(),
        }
    }

    /// Build a separate record so a failed load cannot reset live progress.
    pub fn load(&self, player: u128, saved: &str) -> Result<Player<'_>, Error> {
        let mut lines = saved.lines();
        let mut header = lines.next().ok_or(Error::InvalidSave)?.split('\t');
        if header.next() != Some("UFQ1") {
            return Err(Error::UnsupportedVersion);
        }
        if header.next() != Some(FINGERPRINT) {
            return Err(Error::CatalogMismatch);
        }
        if number::<u128>(header.next())? != player {
            return Err(Error::WrongPlayer);
        }
        let mut result = self.start(player);
        result.sequence = number(header.next())?;
        let credits: u64 = number(header.next())?;
        if header.next().is_some() {
            return Err(Error::InvalidSave);
        }
        // Exactly one row per stable ID, including empty rows. Reject
        // truncation, duplicate or unknown IDs and inconsistent credits.
        for (&id, quest) in &self.quests {
            let mut fields = lines.next().ok_or(Error::InvalidSave)?.split('\t');
            if fields.next() != Some(id) {
                return Err(Error::InvalidSave);
            }
            let count: u32 = number(fields.next())?;
            let claimed = match fields.next() {
                Some("0") => false,
                Some("1") if count == quest.count => true,
                _ => return Err(Error::InvalidSave),
            };
            if fields.next().is_some() || count > quest.count || (count > 0 && result.sequence == 0)
            {
                return Err(Error::InvalidSave);
            }
            if claimed {
                result.credits = result
                    .credits
                    .checked_add(u64::from(quest.reward))
                    .ok_or(Error::CreditOverflow)?;
            }
            result.states.insert(id, Progress { count, claimed });
        }
        if lines.next().is_some() || result.credits != credits {
            return Err(Error::InvalidSave);
        }
        for quest in self.quests.values() {
            if result.progress(quest.id).is_some_and(|p| p.count > 0) && !result.unlocked(quest) {
                return Err(Error::InvalidSave);
            }
        }
        Ok(result)
    }
}

fn number<T: std::str::FromStr>(field: Option<&str>) -> Result<T, Error> {
    let text = field.ok_or(Error::InvalidSave)?;
    if !text.bytes().all(|c| c.is_ascii_digit()) {
        return Err(Error::InvalidSave);
    }
    text.parse().map_err(|_| Error::InvalidSave)
}

/// One authenticated player's record, scoped by the caller to a single world.
#[derive(Debug)]
pub struct Player<'a> {
    catalog: &'a Catalog,
    player: u128,
    sequence: u64,
    credits: u64,
    states: BTreeMap<&'static str, Progress>,
}

impl Player<'_> {
    pub fn progress(&self, id: &str) -> Option<Progress> {
        self.states.get(id).copied()
    }

    pub fn credits(&self) -> u64 {
        self.credits
    }

    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    fn unlocked(&self, quest: &Quest) -> bool {
        quest.requires.iter().all(|&id| {
            self.catalog
                .quests
                .get(id)
                .zip(self.states.get(id))
                .is_some_and(|(q, p)| p.count == q.count)
        })
    }

    /// Record one trusted event. Start at 1 per player. Replays return false.
    /// A valid event consumes its sequence even when all listeners are locked.
    pub fn record(&mut self, sequence: u64, event: &str, amount: u32) -> Result<bool, Error> {
        if sequence == 0 || amount == 0 {
            return Err(Error::InvalidEvent);
        }
        if sequence <= self.sequence {
            return Ok(false);
        }
        if sequence - self.sequence != 1 {
            return Err(Error::SequenceGap);
        }
        let listeners = self
            .catalog
            .by_event
            .get(event)
            .ok_or(Error::InvalidEvent)?;
        for quest in listeners {
            if self.unlocked(quest)
                && let Some(state) = self.states.get_mut(quest.id)
            {
                state.count = state.count.saturating_add(amount).min(quest.count);
            }
        }
        self.sequence = sequence;
        Ok(true)
    }

    /// Return the amount credited to this ledger. Do not grant it externally.
    pub fn claim(&mut self, id: &str) -> Result<u32, Error> {
        let quest = self.catalog.quests.get(id).ok_or(Error::UnknownQuest)?;
        let state = self.states.get_mut(id).ok_or(Error::UnknownQuest)?;
        if state.claimed {
            return Err(Error::AlreadyClaimed);
        }
        if state.count != quest.count {
            return Err(Error::Incomplete);
        }
        self.credits = self
            .credits
            .checked_add(u64::from(quest.reward))
            .ok_or(Error::CreditOverflow)?;
        state.claimed = true;
        Ok(quest.reward)
    }

    /// Version 1 stores stable IDs in lexical order. The fingerprint identifies
    /// the generated data for this build. Use QUESTS for production saves.
    pub fn save(&self) -> String {
        let mut out = format!(
            "UFQ1\t{FINGERPRINT}\t{}\t{}\t{}\n",
            self.player, self.sequence, self.credits
        );
        for (id, state) in &self.states {
            out.push_str(&format!(
                "{id}\t{}\t{}\n",
                state.count,
                u8::from(state.claimed)
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: Quest = Quest {
        id: "a",
        requires: &[],
        event: "cut",
        count: 2,
        reward: 7,
    };
    const CHILD: Quest = Quest {
        id: "b",
        requires: &["a"],
        ..ROOT
    };

    #[test]
    fn rejects_disconnected_cycles_and_broken_edges() {
        let cycle = [
            ROOT,
            Quest {
                id: "c",
                requires: &["b"],
                ..ROOT
            },
            Quest {
                requires: &["c"],
                ..CHILD
            },
        ];
        assert_eq!(Catalog::new(&cycle).unwrap_err(), Error::Cycle);
        assert_eq!(
            Catalog::new(&[Quest {
                requires: &["a"],
                ..ROOT
            }])
            .unwrap_err(),
            Error::Cycle
        );
        assert_eq!(
            Catalog::new(&[CHILD]).unwrap_err(),
            Error::MissingPrerequisite("a")
        );
        assert_eq!(
            Catalog::new(&[ROOT, ROOT]).unwrap_err(),
            Error::DuplicateQuest("a")
        );
        assert_eq!(
            Catalog::new(&[
                ROOT,
                Quest {
                    requires: &["a", "a"],
                    ..CHILD
                }
            ])
            .unwrap_err(),
            Error::DuplicatePrerequisite("a")
        );
        assert_eq!(
            Catalog::new(&[Quest { count: 0, ..ROOT }]).unwrap_err(),
            Error::InvalidQuest("a")
        );
    }

    #[test]
    fn one_event_cannot_unlock_and_advance_a_child() {
        let catalog = Catalog::new(&[CHILD, ROOT]).unwrap();
        let mut player = catalog.start(4);
        assert_eq!(player.record(2, "cut", 1), Err(Error::SequenceGap));
        assert_eq!(player.record(1, "cut", 0), Err(Error::InvalidEvent));
        assert_eq!(player.record(1, "other", 1), Err(Error::InvalidEvent));
        assert_eq!(player.sequence(), 0);
        assert_eq!(player.record(1, "cut", 1), Ok(true));
        assert_eq!(player.claim("a"), Err(Error::Incomplete));
        player.record(2, "cut", u32::MAX).unwrap();
        assert_eq!(player.progress("b"), Some(Progress::default()));
        player.record(3, "cut", 2).unwrap();
        assert_eq!(player.claim("b"), Ok(7));
    }

    #[test]
    fn generated_branch_progress_and_rewards_survive_reload_per_player() {
        let catalog = Catalog::generated().unwrap();
        let mut first = catalog.start(41);
        let other = catalog.start(42);
        first.record(1, "craft_wedge", 1).unwrap();
        first.record(2, "gather_fibre", 2).unwrap();
        let partial = first.save();
        assert_eq!(catalog.load(42, &partial).unwrap_err(), Error::WrongPlayer);
        let mut resumed = catalog.load(41, &partial).unwrap();
        assert_eq!(resumed.record(2, "gather_fibre", 2), Ok(false));
        assert_eq!(resumed.claim("underforge:reed"), Err(Error::Incomplete));
        resumed.record(3, "gather_fibre", 1).unwrap();
        assert_eq!(
            resumed.claim("underforge:first_wedge"),
            Err(Error::Incomplete)
        );
        resumed.record(4, "craft_wedge", 1).unwrap();
        resumed.record(5, "weave_strand", 1).unwrap();
        assert_eq!(resumed.claim("underforge:first_strand"), Ok(3));
        assert_eq!(
            resumed.claim("underforge:first_bar"),
            Err(Error::Incomplete)
        );
        let saved = resumed.save();
        let mut restored = catalog.load(41, &saved).unwrap();
        assert_eq!(
            restored.claim("underforge:first_strand"),
            Err(Error::AlreadyClaimed)
        );
        assert_eq!(restored.credits(), 3);
        assert_eq!(restored.save(), saved);
        assert_eq!(other.progress("underforge:reed"), Some(Progress::default()));
        assert_eq!(other.credits(), 0);
    }

    #[test]
    fn reject_invalid_version_identity_counts_claims_and_prerequisites() {
        let catalog = Catalog::new(&[ROOT, CHILD]).unwrap();
        let mut player = catalog.start(3);
        player.record(1, "cut", 1).unwrap();
        let saved = player.save();
        assert_eq!(
            catalog.load(3, &saved.replace("UFQ1", "UFQ2")).unwrap_err(),
            Error::UnsupportedVersion
        );
        assert_eq!(
            catalog
                .load(3, &saved.replace(FINGERPRINT, "other"))
                .unwrap_err(),
            Error::CatalogMismatch
        );
        for bad in [
            saved.replace("a\t1\t0", "a\t3\t0"),
            saved.replace("a\t1\t0", "a\t1\t1"),
            saved.replace("b\t0\t0", "b\t1\t0"),
            saved.replace("b\t0\t0", "a\t1\t0"),
            saved.replace("b\t0\t0\n", ""),
            saved.replace("\t3\t1\t0\n", "\t3\t1\t7\n"),
            format!("{saved}extra\n"),
        ] {
            assert_eq!(catalog.load(3, &bad).unwrap_err(), Error::InvalidSave);
        }
    }
}
