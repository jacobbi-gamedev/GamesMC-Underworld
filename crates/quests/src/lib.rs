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
    WrongPlayer,
    InvalidSave,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Progress {
    pub count: u32,
    /// Stays true when a later table asks for a higher count.
    pub completed: bool,
    pub claimed: bool,
}

/// One saved row. `paid` is the amount credited when the quest was claimed.
#[derive(Clone, Copy, Debug, Default)]
struct State {
    progress: Progress,
    paid: u32,
}

#[derive(Debug)]
pub struct Catalog {
    quests: BTreeMap<&'static str, Quest>,
    by_event: BTreeMap<&'static str, Vec<Quest>>,
}

impl Catalog {
    /// The quest table compiled into this build.
    pub fn generated() -> Result<Self, Error> {
        Self::new(QUESTS)
    }

    /// Validate every component of the graph, regardless of declaration order.
    fn new(definitions: &[Quest]) -> Result<Self, Error> {
        let mut quests = BTreeMap::new();
        for &q in definitions {
            if !valid_id(q.id) || q.event.is_empty() || q.count == 0 || q.reward == 0 {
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
                .map(|&id| (id.to_owned(), State::default()))
                .collect(),
        }
    }

    /// Read a save made with this or any other quest table. Rows are matched by
    /// quest ID. The README lists what happens when a quest has changed.
    ///
    /// This only reads `saved`. After an error there is no player, and the caller
    /// must keep the original text and not write a new save over it.
    pub fn load(&self, player: u128, saved: &str) -> Result<Player<'_>, Error> {
        // The final newline and the row count expose a save that was cut off.
        let mut lines = saved
            .strip_suffix('\n')
            .ok_or(Error::InvalidSave)?
            .split('\n');
        let mut header = lines.next().ok_or(Error::InvalidSave)?.split('\t');
        if header.next() != Some("UFQ2") {
            return Err(Error::UnsupportedVersion);
        }
        // The fingerprint only tells a person which table wrote the save.
        header.next().ok_or(Error::InvalidSave)?;
        if number::<u128>(header.next())? != player {
            return Err(Error::WrongPlayer);
        }
        let sequence = number(header.next())?;
        let credits: u64 = number(header.next())?;
        let rows: usize = number(header.next())?;
        if header.next().is_some() {
            return Err(Error::InvalidSave);
        }

        let mut states = BTreeMap::<String, State>::new();
        let mut paid = 0_u64;
        for line in lines {
            let (id, state) = row(line)?;
            let sorted = states
                .last_key_value()
                .is_none_or(|(last, _)| last.as_str() < id);
            if !sorted || (state.progress.count > 0 && sequence == 0) {
                return Err(Error::InvalidSave);
            }
            paid = paid
                .checked_add(u64::from(state.paid))
                .ok_or(Error::CreditOverflow)?;
            states.insert(id.to_owned(), state);
        }
        if states.len() != rows || paid != credits {
            return Err(Error::InvalidSave);
        }

        // Fit the rows to this table. Rows of quests it does not have stay as they are.
        for quest in self.quests.values() {
            let state = states.entry(quest.id.to_owned()).or_default();
            state.progress.add(0, quest.count);
        }
        Ok(Player {
            catalog: self,
            player,
            sequence,
            credits,
            states,
        })
    }
}

impl Progress {
    /// Add units up to the required count. Completion is never taken back.
    fn add(&mut self, amount: u32, required: u32) {
        self.count = self.count.saturating_add(amount).min(required);
        self.completed |= self.count == required;
    }
}

/// IDs are written between tabs and newlines, so only visible ASCII is safe.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|c| c.is_ascii_graphic())
}

/// Read one row and refuse states that no quest table can produce. A count above
/// the required one is not among them, because the required count may have dropped.
fn row(line: &str) -> Result<(&str, State), Error> {
    let mut fields = line.split('\t');
    let id = fields.next().ok_or(Error::InvalidSave)?;
    let count = number(fields.next())?;
    let completed = flag(fields.next())?;
    let claimed = flag(fields.next())?;
    let paid = number(fields.next())?;
    // Counts and rewards are at least 1 in every table.
    if !valid_id(id)
        || fields.next().is_some()
        || (completed && count == 0)
        || (claimed && !completed)
        || claimed != (paid > 0)
    {
        return Err(Error::InvalidSave);
    }
    let progress = Progress {
        count,
        completed,
        claimed,
    };
    Ok((id, State { progress, paid }))
}

fn flag(field: Option<&str>) -> Result<bool, Error> {
    match field {
        Some("0") => Ok(false),
        Some("1") => Ok(true),
        _ => Err(Error::InvalidSave),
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
    /// Also holds rows of quests that are not in the catalog.
    states: BTreeMap<String, State>,
}

impl Player<'_> {
    /// None for a quest that is not in the catalog, also if the save has a row for it.
    pub fn progress(&self, id: &str) -> Option<Progress> {
        self.catalog.quests.get(id)?;
        self.states.get(id).map(|state| state.progress)
    }

    pub fn credits(&self) -> u64 {
        self.credits
    }

    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    fn unlocked(&self, quest: &Quest) -> bool {
        quest
            .requires
            .iter()
            .all(|&id| self.states.get(id).is_some_and(|s| s.progress.completed))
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
                && !state.progress.completed
            {
                state.progress.add(amount, quest.count);
            }
        }
        self.sequence = sequence;
        Ok(true)
    }

    /// Return the amount credited to this ledger. Do not grant it externally.
    pub fn claim(&mut self, id: &str) -> Result<u32, Error> {
        let quest = self.catalog.quests.get(id).ok_or(Error::UnknownQuest)?;
        let state = self.states.get_mut(id).ok_or(Error::UnknownQuest)?;
        if state.progress.claimed {
            return Err(Error::AlreadyClaimed);
        }
        if !state.progress.completed {
            return Err(Error::Incomplete);
        }
        self.credits = self
            .credits
            .checked_add(u64::from(quest.reward))
            .ok_or(Error::CreditOverflow)?;
        state.progress.claimed = true;
        state.paid = quest.reward;
        Ok(quest.reward)
    }

    /// Version 2: a header, then one row per quest ID in byte order, including
    /// rows of quests that are not in the catalog. The README explains the fields.
    pub fn save(&self) -> String {
        let mut out = format!(
            "UFQ2\t{FINGERPRINT}\t{}\t{}\t{}\t{}\n",
            self.player,
            self.sequence,
            self.credits,
            self.states.len()
        );
        for (id, State { progress, paid }) in &self.states {
            out.push_str(&format!(
                "{id}\t{}\t{}\t{}\t{paid}\n",
                progress.count,
                u8::from(progress.completed),
                u8::from(progress.claimed)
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

    fn quest(id: &'static str, count: u32, reward: u32) -> Quest {
        Quest {
            id,
            count,
            reward,
            ..ROOT
        }
    }

    fn table(quests: &[Quest]) -> Catalog {
        Catalog::new(quests).unwrap()
    }

    fn progress(count: u32, completed: bool, claimed: bool) -> Option<Progress> {
        Some(Progress {
            count,
            completed,
            claimed,
        })
    }

    /// A save for player 3 from the given rows, with a table this build does not know.
    fn text(sequence: u64, credits: u64, rows: &[&str]) -> String {
        let mut out = format!("UFQ2\tother\t3\t{sequence}\t{credits}\t{}\n", rows.len());
        for row in rows {
            out.push_str(&row.replace(' ', "\t"));
            out.push('\n');
        }
        out
    }

    #[test]
    fn save_text_is_stable() {
        let catalog = table(&[ROOT, CHILD]);
        let mut player = catalog.start(3);
        player.record(1, "cut", 2).unwrap();
        player.record(2, "cut", 1).unwrap();
        player.claim("a").unwrap();
        let expected = format!("UFQ2\t{FINGERPRINT}\t3\t2\t7\t2\na\t2\t1\t1\t7\nb\t1\t0\t0\t0\n");
        assert_eq!(player.save(), expected);
        assert_eq!(catalog.load(3, &expected).unwrap().save(), expected);
    }

    #[test]
    fn added_quest_starts_empty() {
        let new = table(&[ROOT, CHILD]);
        let mut player = new.load(3, &text(1, 7, &["a 2 1 1 7"])).unwrap();
        assert_eq!(player.progress("a"), progress(2, true, true));
        assert_eq!(player.progress("b"), progress(0, false, false));
        player.record(2, "cut", 2).unwrap();
        assert_eq!(player.claim("b"), Ok(7));
        assert_eq!(player.credits(), 14);
    }

    #[test]
    fn removed_quest_keeps_its_row_and_comes_back() {
        let saved = text(5, 7, &["a 2 1 1 7", "b 1 0 0 0", "c 2 1 0 0"]);
        let without = table(&[quest("d", 9, 1)]);
        let mut player = without.load(3, &saved).unwrap();
        assert_eq!(player.credits(), 7);
        for id in ["a", "b", "c"] {
            assert_eq!(player.progress(id), None);
            assert_eq!(player.claim(id), Err(Error::UnknownQuest));
        }
        player.record(6, "cut", 4).unwrap();
        let kept = player.save();
        assert!(kept.contains("\na\t2\t1\t1\t7\nb\t1\t0\t0\t0\nc\t2\t1\t0\t0\nd\t4\t"));

        let back = table(&[ROOT, CHILD, quest("c", 2, 5)]);
        let mut player = back.load(3, &kept).unwrap();
        assert_eq!(player.claim("a"), Err(Error::AlreadyClaimed));
        assert_eq!(player.progress("b"), progress(1, false, false));
        assert_eq!(player.claim("c"), Ok(5));
        assert_eq!(player.credits(), 12);
        assert!(player.save().contains("\nd\t4\t0\t0\t0\n"));
    }

    #[test]
    fn lower_count_completes_on_load_and_pays_once() {
        let new = table(&[quest("a", 3, 7)]);
        for count in ["a 3 0 0 0", "a 4 0 0 0"] {
            let mut player = new.load(3, &text(1, 0, &[count])).unwrap();
            assert_eq!(player.progress("a"), progress(3, true, false));
            assert_eq!(player.claim("a"), Ok(7));
            let mut again = new.load(3, &player.save()).unwrap();
            assert_eq!(again.claim("a"), Err(Error::AlreadyClaimed));
        }
        let mut below = new.load(3, &text(1, 0, &["a 2 0 0 0"])).unwrap();
        assert_eq!(below.claim("a"), Err(Error::Incomplete));
    }

    #[test]
    fn higher_count_continues_but_never_reopens() {
        let new = table(&[
            quest("a", 9, 7),
            quest("b", 9, 7),
            quest("c", 9, 7),
            CHILD_OF_B,
        ]);
        let saved = text(4, 7, &["a 2 1 1 7", "b 2 1 0 0", "c 2 0 0 0"]);
        let mut player = new.load(3, &saved).unwrap();
        assert_eq!(player.claim("a"), Err(Error::AlreadyClaimed));
        assert_eq!(player.claim("c"), Err(Error::Incomplete));
        player.record(5, "cut", 6).unwrap();
        assert_eq!(player.progress("b"), progress(2, true, false));
        assert_eq!(player.progress("c"), progress(8, false, false));
        // A completed parent still unlocks its children.
        assert_eq!(player.progress("d"), progress(2, true, false));
        assert_eq!(player.claim("b"), Ok(7));
        player.record(6, "cut", 1).unwrap();
        assert_eq!(player.claim("c"), Ok(7));
        let mut again = new.load(3, &player.save()).unwrap();
        assert_eq!(again.claim("a"), Err(Error::AlreadyClaimed));
        assert_eq!(again.credits(), 21);
    }

    const CHILD_OF_B: Quest = Quest {
        id: "d",
        requires: &["b"],
        ..ROOT
    };

    #[test]
    fn new_prerequisite_pauses_progress_but_not_completion() {
        let new = table(&[
            ROOT,
            Quest { count: 5, ..CHILD },
            Quest {
                requires: &["a"],
                ..quest("c", 2, 4)
            },
        ]);
        let saved = text(4, 0, &["a 0 0 0 0", "b 3 0 0 0", "c 2 1 0 0"]);
        let mut player = new.load(3, &saved).unwrap();
        assert_eq!(player.claim("c"), Ok(4));
        player.record(5, "cut", 2).unwrap();
        assert_eq!(player.progress("b"), progress(3, false, false));
        player.record(6, "cut", 2).unwrap();
        assert_eq!(player.progress("b"), progress(5, true, false));
    }

    #[test]
    fn changed_reward_applies_only_to_later_claims() {
        let new = table(&[quest("a", 2, 100), quest("b", 2, 100)]);
        let saved = text(2, 7, &["a 2 1 1 7", "b 2 1 0 0"]);
        let mut player = new.load(3, &saved).unwrap();
        assert_eq!(player.credits(), 7);
        assert_eq!(player.claim("a"), Err(Error::AlreadyClaimed));
        assert_eq!(player.claim("b"), Ok(100));
        let again = new.load(3, &player.save()).unwrap();
        assert_eq!(again.credits(), 107);
    }

    #[test]
    fn cut_off_or_incomplete_saves_are_refused() {
        let catalog = table(&[ROOT]);
        // The last row is empty and unknown, so only the row count shows that it is missing.
        let saved = text(1, 17, &["a 2 1 1 7", "b 2 1 1 10", "c 0 0 0 0"]);
        assert!(catalog.load(3, &saved).is_ok());
        for end in 0..saved.len() {
            assert!(catalog.load(3, &saved[..end]).is_err(), "cut at {end}");
        }
        for bad in [
            saved.replace("c\t0\t0\t0\t0\n", ""),
            format!("{saved}d\t0\t0\t0\t0\n"),
            format!("{saved}\n"),
            saved.replace('\n', "\r\n"),
        ] {
            assert_eq!(catalog.load(3, &bad).unwrap_err(), Error::InvalidSave);
        }
    }

    #[test]
    fn failed_load_changes_neither_the_text_nor_a_live_player() {
        let catalog = table(&[ROOT]);
        let mut live = catalog.start(3);
        live.record(1, "cut", 1).unwrap();
        let before = live.save();
        let stored = text(1, 8, &["a 2 1 1 7"]);
        let copy = stored.clone();
        assert_eq!(catalog.load(3, &stored).unwrap_err(), Error::InvalidSave);
        assert_eq!((stored, live.save()), (copy, before));
    }

    #[test]
    fn damaged_saves_are_refused_for_known_and_removed_quests() {
        let catalog = table(&[ROOT]);
        let good = text(1, 7, &["a 1 0 0 0", "b 2 1 1 7"]);
        assert!(catalog.load(3, &good).is_ok());
        assert_eq!(catalog.load(4, &good).unwrap_err(), Error::WrongPlayer);
        for version in ["UFQ1", "UFQ3", ""] {
            let other = good.replace("UFQ2", version);
            assert_eq!(
                catalog.load(3, &other).unwrap_err(),
                Error::UnsupportedVersion
            );
        }
        for id in ["a", "z"] {
            for (credits, state) in [
                (0, "0 1 0 0"),          // completed without progress
                (7, "1 0 1 7"),          // claimed, not completed
                (7, "2 1 0 7"),          // paid, not claimed
                (0, "2 1 1 0"),          // claimed, not paid
                (0, "2 2 0 0"),          // not a flag
                (0, "+1 0 0 0"),         // not a plain number
                (0, "4294967296 0 0 0"), // too large
                (4294967296, "2 1 1 4294967296"),
                (0, "1 0 0"),
                (0, "1 0 0 0 0"),
            ] {
                let bad = text(1, credits, &[&format!("{id} {state}")]);
                assert_eq!(
                    catalog.load(3, &bad).unwrap_err(),
                    Error::InvalidSave,
                    "{bad}"
                );
            }
        }
        for bad in [
            text(1, 0, &["a 1 0 0 0", "a 1 0 0 0"]),
            text(1, 0, &["b 1 0 0 0", "a 1 0 0 0"]),
            text(1, 0, &[" 1 0 0 0"]),
            text(1, 0, &["\u{17c} 1 0 0 0"]),
            text(0, 0, &["a 1 0 0 0"]),
            text(1, 6, &["b 2 1 1 7"]),
            text(1, 8, &["b 2 1 1 7"]),
            good.replacen("\t3\t1\t7\t2\n", "\t3\t1\t7\t2\t0\n", 1),
            good.replacen("\t3\t1\t7\t2\n", "\t3\t1\t7\n", 1),
            good.replacen("\t3\t1\t7\t2\n", "\t3\t18446744073709551616\t7\t2\n", 1),
        ] {
            assert_eq!(
                catalog.load(3, &bad).unwrap_err(),
                Error::InvalidSave,
                "{bad}"
            );
        }
    }

    const IDS: [&str; 6] = ["q0", "q1", "q2", "q3", "q4", "q5"];
    const EVENTS: [&str; 2] = ["cut", "dig"];

    struct Random(u64);

    impl Random {
        fn below(&mut self, limit: u32) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 32) as u32 % limit
        }
    }

    /// What the rules say about one quest ID, whatever the table looks like.
    #[derive(Clone, Copy, Default)]
    struct Expected {
        count: u32,
        done: bool,
        paid: Option<u32>,
    }

    /// Change up to two quests. Prerequisites point to lower indexes, so no cycles.
    fn evolve(random: &mut Random, slots: &mut [Option<Quest>; 6]) {
        for _ in 0..random.below(3) {
            let i = random.below(6) as usize;
            match (&mut slots[i], random.below(4)) {
                (slot @ None, _) => {
                    *slot = Some(Quest {
                        event: EVENTS[i % 2],
                        ..quest(IDS[i], 1 + random.below(12), 1 + random.below(9))
                    });
                }
                (slot, 0) => *slot = None,
                (Some(q), 1) => q.count = 1 + random.below(12),
                (Some(q), 2) => q.reward = 1 + random.below(9),
                (Some(q), _) => {
                    let mut requires = IDS[..i].to_vec();
                    requires.retain(|_| random.below(2) == 0);
                    q.requires = requires.leak();
                }
            }
        }
        let present = slots.map(|slot| slot.is_some());
        for q in slots.iter_mut().flatten() {
            let mut requires = q.requires.to_vec();
            requires.retain(|id| IDS.iter().zip(present).any(|(other, p)| p && other == id));
            q.requires = requires.leak();
        }
    }

    #[test]
    fn random_table_changes_match_a_simple_model() {
        let mut random = Random(0x5eed_0069);
        // Prove that the run reaches the interesting cases.
        let (mut hidden_paid, mut paid_again_refused, mut done_below, mut locked) = (0, 0, 0, 0);
        for _ in 0..300 {
            let mut slots = [None; 6];
            let mut model = [Expected::default(); 6];
            let mut sequence = 0;
            let mut saved = Catalog::new(&[]).unwrap().start(3).save();
            for _ in 0..25 {
                evolve(&mut random, &mut slots);
                let quests: Vec<Quest> = slots.iter().flatten().copied().collect();
                let catalog = table(&quests);
                let mut player = catalog.load(3, &saved).unwrap();
                for (slot, m) in slots.iter().zip(&mut model) {
                    if let Some(q) = slot
                        && m.count >= q.count
                    {
                        (m.count, m.done) = (q.count, true);
                    }
                }
                for step in 0..=random.below(6) {
                    let i = random.below(6) as usize;
                    if step > 0 && random.below(2) == 0 {
                        let expected = match (slots[i], model[i]) {
                            (None, _) => Err(Error::UnknownQuest),
                            (_, Expected { paid: Some(_), .. }) => Err(Error::AlreadyClaimed),
                            (_, Expected { done: false, .. }) => Err(Error::Incomplete),
                            (Some(q), _) => {
                                model[i].paid = Some(q.reward);
                                Ok(q.reward)
                            }
                        };
                        paid_again_refused += u32::from(expected == Err(Error::AlreadyClaimed));
                        assert_eq!(player.claim(IDS[i]), expected);
                    } else if step > 0 {
                        let (event, amount) = (EVENTS[i % 2], 1 + random.below(3));
                        let before = model;
                        let mut heard = false;
                        for (slot, m) in slots.iter().zip(&mut model) {
                            let Some(q) = slot.filter(|q| q.event == event) else {
                                continue;
                            };
                            heard = true;
                            let open = IDS
                                .iter()
                                .zip(before)
                                .all(|(id, m)| m.done || !q.requires.contains(id));
                            if open && !m.done {
                                m.count = q.count.min(m.count + amount);
                                m.done = m.count == q.count;
                            }
                            locked += u32::from(!open && m.count > 0 && !m.done);
                        }
                        let expected = if heard {
                            sequence += 1;
                            Ok(true)
                        } else {
                            Err(Error::InvalidEvent)
                        };
                        assert_eq!(
                            player.record(player.sequence() + 1, event, amount),
                            expected
                        );
                    }
                    let mut credits = 0;
                    for ((slot, m), id) in slots.iter().zip(model).zip(IDS) {
                        credits += u64::from(m.paid.unwrap_or(0));
                        let shown = slot.and(progress(m.count, m.done, m.paid.is_some()));
                        assert_eq!(player.progress(id), shown);
                        hidden_paid += u32::from(slot.is_none() && m.paid.is_some());
                        done_below += u32::from(slot.is_some_and(|q| m.done && m.count < q.count));
                    }
                    assert_eq!((player.credits(), player.sequence()), (credits, sequence));
                }
                saved = player.save();
            }
        }
        let reached = [hidden_paid, paid_again_refused, done_below, locked];
        assert!(reached.iter().all(|&n| n > 100), "{reached:?}");
    }
}
