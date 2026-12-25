//! Opening a bay of rock under pressure: what each step may change, whoever takes it.
//!
//! A bay is nine blocks of rock, three wide and three high, with two anchors for braces on the near
//! side. The blocks in the world are the whole state of a bay, so there is no unfinished work to
//! resume after a restart: a step either happened or did not. Hand, treadle and cord all ask
//! [`plan`]. The adapter reads the blocks, asks, and writes the answer in the same tick.
//!
//! [`ledger`] keeps what a step costs and what it changed together when a crash parts them.
//!
//! This file is also compiled as a module of the staged native mod, so items inside the crate are
//! reached with `super::` or `self::`, never `crate::`.
#![forbid(unsafe_code)]

pub mod ledger;

use std::collections::{HashMap, VecDeque};

/// The most blocks that one step changes: a whole face.
pub const MOST_EDITS: usize = 9;

/// How a seam shows its load.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pressure {
    Quiet,
    /// Somebody was warned.
    Raised,
    /// The lip is down. It must be cleared by hand before anything else.
    Jammed,
}

/// What stands at one place of a bay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cell {
    Open,
    Seam(Pressure),
    Anchor,
    Brace,
    /// Something else, such as a player's block. No step ever changes it.
    Other,
}

/// A bay as it stands in the world.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Face {
    /// `row * 3 + column`, from the top row and from the side of anchor 0.
    pub seams: [Cell; 9],
    pub anchors: [Cell; 2],
    /// Seam blocks that something hangs on.
    pub hung: [bool; 9],
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Line {
    /// The top row that has rock.
    Row,
    /// The column with rock nearest to this anchor.
    Strip { from: usize },
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Step {
    /// The first try without both braces.
    Warn,
    /// The next one.
    Jam,
    /// Clears the lip after a jam.
    Clear,
    /// Builds a brace at this anchor.
    Seat(usize),
    /// Takes the brace away and leaves the anchor.
    Unseat(usize),
    Cut(Line),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Place {
    Seam(usize),
    Anchor(usize),
}

/// One block to write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Edit {
    pub place: Place,
    pub to: Cell,
}

/// Why a step does nothing. Nothing is paid either.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// The bay is open, or it never was whole.
    Finished,
    Jammed,
    NotJammed,
    /// Not both braces are in place.
    Unbraced,
    /// The anchor has its brace already, or both have.
    NoAnchor,
    NoBrace,
    /// Something of a player's is in the way.
    Blocked(usize),
}

impl Face {
    fn pressures(&self) -> impl Iterator<Item = (usize, Pressure)> {
        let cells = self.seams.iter().enumerate();
        cells.filter_map(|(i, cell)| match cell {
            Cell::Seam(pressure) => Some((i, *pressure)),
            _ => None,
        })
    }

    /// Whether nothing here is under pressure any more. Without both anchors the rest is plain
    /// rock, because nobody could ever brace it. That is so where a bay lies on the edge of the
    /// chunks that an older version generated.
    pub fn finished(&self) -> bool {
        let anchored = |cell| matches!(cell, &Cell::Anchor | &Cell::Brace);
        self.pressures().next().is_none() || !self.anchors.iter().all(anchored)
    }

    /// One jammed block jams the face, so half a face from an older save counts as jammed.
    pub fn jammed(&self) -> bool {
        self.pressures().any(|(_, p)| p == Pressure::Jammed)
    }

    pub fn braced(&self) -> bool {
        self.anchors == [Cell::Brace; 2]
    }

    /// Rows without rock, from the top.
    pub fn open_rows(&self) -> usize {
        let rock = |row: &[Cell]| row.iter().any(|cell| matches!(cell, Cell::Seam(_)));
        self.seams.chunks(3).filter(|row| !rock(row)).count()
    }

    /// Every seam block that does not show `to` yet.
    pub fn turn(&self, to: Pressure) -> Vec<Edit> {
        let changed = self.pressures().filter(|(_, from)| *from != to);
        changed
            .map(|(i, _)| Edit {
                place: Place::Seam(i),
                to: Cell::Seam(to),
            })
            .collect()
    }

    /// The face after these edits.
    #[must_use]
    pub fn with(mut self, edits: &[Edit]) -> Self {
        for edit in edits {
            match edit.place {
                Place::Seam(i) => self.seams[i] = edit.to,
                Place::Anchor(i) => self.anchors[i] = edit.to,
            }
        }
        self
    }
}

/// The blocks that a step changes, at most [`MOST_EDITS`]. Doing a step again changes nothing more
/// than doing it once.
pub fn plan(face: &Face, step: Step) -> Result<Vec<Edit>, Refusal> {
    if face.finished() {
        return Err(Refusal::Finished);
    }
    if face.jammed() != (step == Step::Clear) && !matches!(step, Step::Unseat(_)) {
        return Err(match step {
            Step::Clear => Refusal::NotJammed,
            _ => Refusal::Jammed,
        });
    }
    match step {
        // Two braces take the load, so there is nothing to warn of.
        Step::Warn | Step::Jam if face.braced() => Err(Refusal::NoAnchor),
        Step::Warn => Ok(face.turn(Pressure::Raised)),
        Step::Jam => Ok(face.turn(Pressure::Jammed)),
        Step::Clear => Ok(face.turn(Pressure::Quiet)),
        Step::Seat(i) => {
            if face.anchors[i] != Cell::Anchor {
                return Err(Refusal::NoAnchor);
            }
            Ok(vec![Edit {
                place: Place::Anchor(i),
                to: Cell::Brace,
            }])
        }
        Step::Unseat(i) => {
            if face.anchors[i] != Cell::Brace {
                return Err(Refusal::NoBrace);
            }
            Ok(vec![Edit {
                place: Place::Anchor(i),
                to: Cell::Anchor,
            }])
        }
        Step::Cut(line) => cut(face, line),
    }
}

fn cut(face: &Face, line: Line) -> Result<Vec<Edit>, Refusal> {
    if !face.braced() {
        return Err(Refusal::Unbraced);
    }
    let blocks = |n: usize| match line {
        Line::Row => [n * 3, n * 3 + 1, n * 3 + 2],
        Line::Strip { from: 0 } => [n, n + 3, n + 6],
        Line::Strip { .. } => [2 - n, 5 - n, 8 - n],
    };
    let rock = |i: &usize| matches!(face.seams[*i], Cell::Seam(_));
    let Some(blocks) = (0..3).map(blocks).find(|line| line.iter().any(rock)) else {
        return Err(Refusal::Finished);
    };
    let blocked =
        |i: &usize| !matches!(face.seams[*i], Cell::Seam(_) | Cell::Open) || face.hung[*i];
    if let Some(&i) = blocks.iter().find(|i| blocked(i)) {
        return Err(Refusal::Blocked(i));
    }
    Ok(blocks
        .into_iter()
        .filter(rock)
        .map(|i| Edit {
            place: Place::Seam(i),
            to: Cell::Open,
        })
        .collect())
}

/// Who was warned at which bay, so that nobody jams a face before they saw the warning. It is not
/// saved: after a restart everybody is warned once more.
#[derive(Default)]
pub struct Warnings(HashMap<(u128, usize), u64>);

impl Warnings {
    /// A try this soon after the warning, in ticks, was already on its way.
    pub const GRACE: u64 = 40;

    /// What a try of `player` at an unbraced bay does.
    pub fn next(&self, player: u128, bay: usize, now: u64) -> Step {
        match self.0.get(&(player, bay)) {
            Some(warned) if now.saturating_sub(*warned) >= Self::GRACE => Step::Jam,
            _ => Step::Warn,
        }
    }

    pub fn warned(&mut self, player: u128, bay: usize, now: u64) {
        self.0.entry((player, bay)).or_insert(now);
    }

    /// The bay changed: braced, jammed or cleared. The next try is a first one again.
    pub fn reset(&mut self, bay: usize) {
        self.0.retain(|(_, other), _| *other != bay);
    }

    pub fn forget(&mut self, player: u128) {
        self.0.retain(|(other, _), _| *other != player);
    }
}

/// Steps that wait for their tick. Everybody has at most one, so everybody gets a turn. It is not
/// saved: nothing is paid before the step happens.
pub struct Queue<T>(VecDeque<(u128, T)>);

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self(VecDeque::new())
    }
}

impl<T> Queue<T> {
    /// `false` if this player's last step still waits.
    pub fn push(&mut self, player: u128, step: T) -> bool {
        let free = self.0.iter().all(|(other, _)| *other != player);
        if free {
            self.0.push_back((player, step));
        }
        free
    }

    pub fn pop(&mut self) -> Option<(u128, T)> {
        self.0.pop_front()
    }

    pub fn forget(&mut self, player: u128) {
        self.0.retain(|(other, _)| *other != player);
    }
}
