//! The saved data of a store and what its item carries. `crates/networks` tests the networks and
//! tests/game the rest, because FakeHost has no blocks to join.
#![forbid(unsafe_code)]

use mod_api::{Compound, Tag};
use mod_underforge::power::{Beats, Saved, carried, read, write};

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
