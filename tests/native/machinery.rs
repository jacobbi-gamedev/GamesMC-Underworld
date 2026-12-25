//! The saved data of a machine, what its item carries and how the game's hoppers see it.
//! `crates/machines` tests the work and tests/game the rest, because FakeHost has no slots.
#![forbid(unsafe_code)]

use mod_api::{Compound, Tag};
use mod_underforge::content::definitions::{Energy, Machine, Side, Sides, Slots};
use mod_underforge::content::loader::Tables;
use mod_underforge::machinery::{BEHAVIOURS, Saved, carried, container, read, write};
use mod_underforge::machines::{Piece, State};

fn state(energy: u32, piece: Option<(&str, u32, u32)>) -> State {
    let piece = piece.map(|(recipe, time, done)| Piece {
        recipe: recipe.into(),
        time,
        done,
    });
    State { energy, piece }
}

#[test]
fn a_state_comes_back_and_a_new_machine_is_empty() {
    assert_eq!(read(&Compound::default()), Saved::State(State::default()));
    for state in [
        state(0, None),
        state(7, None),
        state(400, Some(("a:b", 200, 199))),
    ] {
        assert_eq!(read(&write(&state)), Saved::State(state));
    }
}

#[test]
fn newer_or_damaged_data_is_not_read() {
    let saved = write(&state(9, Some(("a:b", 200, 5))));
    for (field, value) in [
        ("version", Tag::Int(2)),
        ("version", Tag::Long(1)),
        ("energy", Tag::Int(-1)),
        ("energy", Tag::Long(9)),
        ("recipe", Tag::Int(1)),
        ("time", Tag::Int(-1)),
        ("done", Tag::Long(5)),
    ] {
        let mut changed = saved.clone();
        changed.insert(field.into(), value);
        assert_eq!(read(&changed), Saved::Unknown, "{field}");
    }
    for field in ["version", "energy", "time", "done"] {
        let mut changed = saved.clone();
        changed.remove(&field.into());
        assert_eq!(read(&changed), Saved::Unknown, "without {field}");
    }
}

#[test]
fn an_item_carries_energy_but_never_the_items_that_the_game_drops() {
    let inside = |data: &Compound| {
        let components = carried(data).unwrap();
        assert_eq!(components.len(), 1);
        match components.get(&"minecraft:block_entity_data".into()) {
            Some(Tag::Compound(data)) => data.clone(),
            other => panic!("{other:?}"),
        }
    };
    assert!(carried(&Compound::default()).is_none());
    assert!(carried(&write(&state(0, Some(("a:b", 200, 5))))).is_none());
    let mut data = write(&state(40, Some(("a:b", 200, 5))));
    data.insert("Items".into(), Tag::Int(1));
    assert!(!inside(&data).contains_key(&"Items".into()));
    assert_eq!(read(&inside(&data)), Saved::State(state(40, None)));

    data.insert("version".into(), Tag::Int(2));
    data.insert("later".into(), Tag::Long(3));
    let mut kept = inside(&data);
    let id = kept.insert("Items".into(), Tag::Int(1));
    assert_eq!(id, None);
    let id = kept.remove(&"id".into());
    assert_eq!(id, Some(Tag::String("underforge:machine".into())));
    assert_eq!(kept, data);
}

/// Everything that a new machine needs in Rust is its row in the generated table.
#[test]
fn slots_and_faces_follow_from_the_definition() {
    let machine = Machine {
        id: "underforge:twister",
        in_room: false,
        slots: Some(Slots {
            input: 1,
            output: 2,
        }),
        energy: Some(Energy {
            capacity: 60,
            per_tick: 3,
        }),
        sides: Sides {
            front: Side::Output,
            back: Side::None,
            left: Side::Input,
            right: Side::None,
            top: Side::None,
            bottom: Side::Energy,
        },
        behaviour: None,
    };
    let found = container(&machine).unwrap();
    assert_eq!((found.slots, found.menu.as_deref()), (3, Some(machine.id)));
    assert_eq!((found.inputs, found.outputs), (vec![0], vec![1, 2]));
    // Down, up, north, south, west, east, for a block that faces north.
    let none = Vec::new;
    let faces = [none(), none(), vec![1, 2], none(), none(), vec![0]];
    assert_eq!(found.faces, faces);
}

#[test]
fn every_shipped_machine_has_its_behaviour() {
    for machine in Tables::GENERATED.machines {
        let known = |name| BEHAVIOURS.iter().any(|(other, _)| *other == name);
        assert!(machine.behaviour.is_none_or(known), "{}", machine.id);
    }
}
