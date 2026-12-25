//! Making and taking against Horizon's FakeHost, and the shared recipe files.
//! FakeHost has no game time and no recipe loading; tests/game covers those in the game.
#![forbid(unsafe_code)]

use mod_api::testing::FakeHost;
use mod_api::{Compound, HostTransaction, Identifier, ItemKey, ItemStack, ServerHost, Tag};
use mod_underforge::content::generated::RULES;
use mod_underforge::content::{loader::Tables, recipe::Recipe, yields::Store};
use mod_underforge::gather::{Hums, Saved, give, read, write};
use mod_underforge::work::{Refusal, make, parse};
use std::{fs, path::Path};

const PLAYER: u128 = 7;
const FIBRE: &str = "underforge:fibre";
const GRIT: &str = "underforge:grit";
const LIGHT: &str = "underforge:light";

fn server() -> FakeHost {
    let mut host = FakeHost::new();
    let ids = [FIBRE, GRIT, LIGHT, "underforge:wedge", "minecraft:stone"];
    let ids = ids.map(|id| Identifier::parse(id).unwrap());
    host.registries.resolve_items(ids).unwrap();
    for (id, size) in [
        (FIBRE, 64),
        (GRIT, 64),
        (LIGHT, 64),
        ("minecraft:stone", 64),
    ] {
        let size = Tag::Int(size);
        let components = &mut host.registries;
        components.item_component(id, "minecraft:max_stack_size", size);
    }
    host.join(PLAYER, 1);
    host
}

fn key(host: &FakeHost, id: &str) -> ItemKey {
    let host: &dyn mod_api::Host = host;
    host.item_key(&Identifier::parse(id).unwrap()).unwrap()
}

fn put(host: &mut FakeHost, slot: i32, id: &str, count: u32) {
    let stack = ItemStack::new(key(host, id), count).unwrap();
    let player = host.players.get_mut(PLAYER).unwrap();
    player.slots.insert(slot, stack);
}

fn pack(host: &FakeHost) -> Vec<(i32, String, u32)> {
    let slots = &host.players.get(PLAYER).unwrap().slots;
    let row = |(slot, stack): (&i32, &ItemStack)| (*slot, stack.item().id(host), stack.count());
    slots.iter().map(row).collect()
}

fn light() -> Recipe {
    let json = r#"{"type": "underforge:work", "format": 1, "station": "hand", "tier": 1,
        "inputs": [{"id": "underforge:fibre", "count": 5}, {"id": "underforge:grit"}],
        "result": {"id": "underforge:light", "count": 2}, "time": 40}"#;
    parse(json, &Tables::GENERATED).unwrap()
}

#[test]
fn making_takes_from_several_stacks_and_gives_once() {
    let mut host = server();
    put(&mut host, 0, FIBRE, 2);
    put(&mut host, 20, FIBRE, 9);
    put(&mut host, -106, GRIT, 1);
    let made = make(&mut host, PLAYER, &light());
    assert_eq!(made, Ok(key(&host, LIGHT)));
    let row = |slot, id: &str, count| (slot, id.to_string(), count);
    assert_eq!(pack(&host), [row(0, LIGHT, 2), row(20, FIBRE, 6)]);
}

#[test]
fn a_missing_ingredient_takes_nothing() {
    let mut host = server();
    put(&mut host, 3, FIBRE, 64);
    let before = pack(&host);
    let item = key(&host, GRIT);
    let missing = Refusal::Missing {
        item,
        needs: 1,
        has: 0,
    };
    assert_eq!(make(&mut host, PLAYER, &light()), Err(missing));
    assert_eq!(pack(&host), before);
}

#[test]
fn a_full_pack_loses_nothing_and_drops_nothing() {
    let mut host = server();
    for slot in 0..36 {
        put(&mut host, slot, "minecraft:stone", 64);
    }
    put(&mut host, 0, FIBRE, 64);
    put(&mut host, 1, GRIT, 64);
    let before = pack(&host);
    assert_eq!(make(&mut host, PLAYER, &light()), Err(Refusal::NoRoom));
    assert_eq!(pack(&host), before);
    assert!(host.players.get(PLAYER).unwrap().given.is_empty());
    // The slot that the last ingredient leaves is room enough.
    put(&mut host, 1, GRIT, 1);
    assert!(make(&mut host, PLAYER, &light()).is_ok());
    assert_eq!(pack(&host)[1], (1, LIGHT.to_string(), 2));
}

fn given(host: &mut FakeHost, count: u32, avoid: Option<usize>) -> u32 {
    let item = key(host, FIBRE);
    let server: &mut dyn ServerHost = host;
    let given =
        server.transaction(|host, tx| Ok::<_, ()>(give(host, tx, PLAYER, item, count, avoid)));
    given.unwrap()
}

#[test]
fn giving_joins_stacks_and_keeps_the_working_hand_empty() {
    let mut host = server();
    assert_eq!(given(&mut host, 1, Some(0)), 1);
    assert_eq!(pack(&host), [(1, FIBRE.to_string(), 1)]);
    put(&mut host, 1, FIBRE, 63);
    assert_eq!(given(&mut host, 3, Some(0)), 3);
    assert_eq!(pack(&host)[0], (1, FIBRE.to_string(), 64));
    assert_eq!(pack(&host)[1], (2, FIBRE.to_string(), 2));
}

#[test]
fn giving_reports_what_fits_and_uses_the_hand_last() {
    let mut host = server();
    for slot in 1..36 {
        put(&mut host, slot, "minecraft:stone", 64);
    }
    put(&mut host, 5, FIBRE, 60);
    assert_eq!(given(&mut host, 200, Some(0)), 68);
    assert_eq!(pack(&host)[0], (0, FIBRE.to_string(), 64));
    assert_eq!(given(&mut host, 1, Some(0)), 0);
    assert!(host.players.get(PLAYER).unwrap().given.is_empty());
}

#[test]
fn saved_sources_come_back_and_other_versions_are_not_read() {
    let store = Store {
        amount: 5,
        since: 1 << 40,
        elapsed: 77,
        mounts: 3,
        loud_until: (1 << 40) + 9,
    };
    let mut other = Compound::default();
    assert!(matches!(read(&other), Saved::New));
    other.insert("CustomName".into(), Tag::Int(1));
    let saved = write(other, &store);
    assert!(saved.contains_key(&"CustomName".into()));
    assert!(matches!(read(&saved), Saved::Known(found) if found == store));
    for (field, value) in [
        ("version", Tag::Int(3)),
        ("version", Tag::Long(1)),
        ("amount", Tag::Int(-1)),
        ("since", Tag::Int(4)),
        ("loud_until", Tag::Int(4)),
    ] {
        let mut changed = saved.clone();
        changed.insert(field.into(), value);
        assert!(matches!(read(&changed), Saved::Unknown), "{field}");
    }
    // Version 1 is from before rock could be loud.
    let mut old = saved;
    old.insert("version".into(), Tag::Int(1));
    old.remove(&"loud_until".into());
    let still = Store {
        loud_until: 0,
        ..store
    };
    assert!(matches!(read(&old), Saved::Known(found) if found == still));
}

#[test]
fn a_hum_reaches_so_far_and_lasts_from_the_last_stroke() {
    let (rules, hums) = (RULES.unwrap(), Hums::default());
    let (far, time) = (rules.hum_radius as i32, u64::from(rules.hum_time));
    let until = |level, pos, now| hums.until(level, pos, now, &rules);
    hums.stroke(("here", [0; 3]), 100, &rules);
    assert_eq!(until("here", [far, -far, 0], 100), 100 + time);
    assert_eq!(until("here", [far + 1, 0, 0], 100), 0);
    assert_eq!(until("there", [0; 3], 100), 0);
    assert_eq!(until("here", [0; 3], 100 + time), 0);
    hums.stroke(("here", [0; 3]), 150, &rules);
    hums.stroke(("here", [1; 3]), 120, &rules);
    assert_eq!(until("here", [0; 3], 200), 150 + time);
}

fn files(folder: &str) -> Vec<(String, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/recipes")
        .join(folder);
    let read = |entry: fs::DirEntry| {
        let text = fs::read_to_string(entry.path()).unwrap();
        (entry.file_name().into_string().unwrap(), text)
    };
    let files: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|e| read(e.unwrap()))
        .collect();
    assert!(!files.is_empty());
    files
}

/// `tests/content/test_chain.py` gives the same files to the Python check.
#[test]
fn the_shared_recipe_files_are_judged_as_in_the_repository() {
    for (name, text) in files("good") {
        let recipe = parse(&text, &Tables::GENERATED);
        assert!(recipe.is_ok(), "{name}: {recipe:?}");
    }
    for (name, text) in files("bad") {
        assert!(parse(&text, &Tables::GENERATED).is_err(), "{name}");
    }
    assert!(parse("[]", &Tables::GENERATED).is_err());
    assert!(parse("{", &Tables::GENERATED).is_err());
}

#[test]
fn every_shipped_recipe_is_read() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/underforge/recipe");
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let recipe = parse(&fs::read_to_string(&path).unwrap(), &Tables::GENERATED);
        assert!(recipe.is_ok(), "{}: {recipe:?}", path.display());
    }
}
