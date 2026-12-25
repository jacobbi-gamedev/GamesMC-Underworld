//! The saved data of a store and what its item carries. `crates/networks` tests the networks and
//! tests/game the rest, because FakeHost has no blocks to join.
#![forbid(unsafe_code)]

use mod_api::{Compound, Tag};
use mod_underforge::content::{definitions::Medium, generated::POWER};
use mod_underforge::networks::grid::{Bank, Grid, Pos, Seen, Site};
use mod_underforge::power::{
    Beats, Saved, carried, carried_for, parts_for, read, read_for, write, write_for,
};
use std::collections::BTreeMap;

#[test]
fn an_amount_comes_back_and_foreign_fields_stay() {
    let mut data = Compound::default();
    assert_eq!(read(&data), Saved::Amount(0));
    data.insert("CustomName".into(), Tag::Int(1));
    let data = write(data, 24_000);
    assert_eq!(read(&data), Saved::Amount(24_000));
    assert!(data.contains_key(&"CustomName".into()));
    assert_eq!(data.len(), 3);
}

#[test]
fn newer_or_damaged_data_is_not_read() {
    let saved = write(Compound::default(), 7);
    for (field, value) in [
        ("version", Tag::Int(2)),
        ("version", Tag::Long(1)),
        ("amount", Tag::Long(-1)),
        ("amount", Tag::Int(7)),
    ] {
        let mut changed = saved.clone();
        changed.insert(field.into(), value);
        assert_eq!(read(&changed), Saved::Unknown, "{field}");
    }
    for field in ["version", "amount"] {
        let mut changed = saved.clone();
        changed.remove(&field.into());
        assert_eq!(read(&changed), Saved::Unknown, "without {field}");
    }
}

#[test]
fn an_item_carries_the_contents_and_an_empty_store_is_a_plain_item() {
    assert!(carried(&Compound::default()).is_none());
    assert!(carried(&write(Compound::default(), 0)).is_none());
    let inside = |data: &Compound| {
        let components = carried(data).unwrap();
        assert_eq!(components.len(), 1);
        match components.get(&"minecraft:block_entity_data".into()) {
            Some(Tag::Compound(data)) => data.clone(),
            other => panic!("{other:?}"),
        }
    };
    let mut full = inside(&write(Compound::default(), 5));
    let id = full.remove(&"id".into());
    assert_eq!(id, Some(Tag::String("underforge:store".into())));
    assert_eq!(read(&full), Saved::Amount(5));

    let mut newer = write(Compound::default(), 0);
    newer.insert("version".into(), Tag::Int(2));
    newer.insert("later".into(), Tag::Long(3));
    let mut kept = inside(&newer);
    kept.remove(&"id".into());
    assert_eq!(kept, newer);
}

#[test]
fn a_beat_counts_once_for_each_level_even_when_the_time_stands_still() {
    let mut beats = Beats::default();
    let mut level = |level, now| beats.is_new(level, now);
    assert!(!level("a", 39));
    assert!(level("a", 40));
    assert!(level("b", 40));
    assert!(!level("a", 40));
    assert!(!level("a", 41));
    assert!(level("a", 60));
    // An operator may set the time back.
    assert!(level("a", 40));
}

#[test]
fn placed_tanks_keep_their_own_fluid_and_reject_other_contents() {
    use Medium::{Brine, Dew, Power};
    for (fluid, other, id) in [
        (Dew, Brine, "underforge:dew_tank"),
        (Brine, Dew, "underforge:brine_tank"),
    ] {
        assert!(carried_for(fluid, &Compound::default()).is_none());
        let data = write_for(fluid, Compound::default(), 473);
        let item = carried_for(fluid, &data).unwrap();
        let Some(Tag::Compound(mut placed)) =
            item.get(&"minecraft:block_entity_data".into()).cloned()
        else {
            panic!("missing tank data");
        };
        assert_eq!(placed.remove(&"id".into()), Some(Tag::String(id.into())));
        assert_eq!(read_for(fluid, &placed), Saved::Amount(473));
        assert_eq!(read_for(other, &placed), Saved::Unknown);
        assert_eq!(read_for(Power, &placed), Saved::Unknown);
        let coil = write(Compound::default(), 5);
        assert_eq!(read_for(fluid, &coil), Saved::Unknown);
        placed.insert("amount".into(), Tag::Long(-1));
        assert_eq!(read_for(fluid, &placed), Saved::Unknown);
    }
}

#[test]
fn touching_lines_stay_separate_across_a_broken_pipe_and_a_reload() {
    use Medium::{Brine, Dew};
    struct Tanks(BTreeMap<Pos, u64>);
    impl Bank for Tanks {
        fn read(&mut self, pos: Pos) -> Option<u64> {
            Some(self.0[&pos])
        }
        fn write(&mut self, changes: &[(Pos, u64)]) -> bool {
            self.0.extend(changes.iter().copied());
            true
        }
    }
    let mut tanks = Tanks(BTreeMap::from([
        ([1, 0, 0], 0),
        ([3, 0, 0], 0),
        ([4, 0, 0], 680),
    ]));
    let site = Site { radius: 4, full: 2 };
    let mut dew = Grid::new(site);
    let mut brine = Grid::new(site);
    let step = |grid: &mut Grid, fluid, pipe: &str, beat, bank: &mut Tanks| {
        let parts: BTreeMap<_, _> = parts_for(fluid, POWER).into_iter().collect();
        for x in 0..=6 {
            grid.changed([x, 0, 0]);
        }
        grid.update(256, |pos| {
            let block = match pos {
                [0, 0, 0] => "underforge:dew_pump",
                [1 | 3, 0, 0] => "underforge:dew_tank",
                [2, 0, 0] => pipe,
                [4, 0, 0] => "underforge:brine_tank",
                [5, 0, 0] => "underforge:brine_pipe",
                [6, 0, 0] => "underforge:brine_pump",
                _ => return Seen::Other,
            };
            parts.get(block).copied().map_or(Seen::Other, Seen::Part)
        });
        assert!(grid.settle(beat, bank).is_empty());
    };
    let amounts = |t: &Tanks| [1, 3, 4].map(|x| t.0[&[x, 0, 0]]);
    let pipe = "underforge:dew_pipe";
    step(&mut dew, Dew, pipe, true, &mut tanks);
    step(&mut brine, Brine, pipe, true, &mut tanks);
    assert_eq!(amounts(&tanks), [10, 10, 700]);

    // Replacing a broken pipe with the wrong type cannot bridge the gap.
    let wrong = "underforge:brine_pipe";
    step(&mut dew, Dew, wrong, true, &mut tanks);
    step(&mut brine, Brine, wrong, false, &mut tanks);
    assert_eq!(amounts(&tanks), [30, 10, 700]);
    step(&mut dew, Dew, pipe, false, &mut tanks);
    assert_eq!(amounts(&tanks), [20, 20, 700]);

    for fluid in [Dew, Brine] {
        step(&mut Grid::new(site), fluid, pipe, false, &mut tanks);
    }
    assert_eq!(amounts(&tanks), [20, 20, 700]);
}
