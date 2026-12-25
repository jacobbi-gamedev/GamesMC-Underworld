//! What a bay saves and pays, against Horizon's FakeHost. It has no blocks and no game time;
//! tests/game covers those in the game.
#![forbid(unsafe_code)]

use mod_api::testing::FakeHost;
use mod_api::{Compound, HostTransaction, Identifier, ItemStack, ServerHost, Tag};
use mod_underforge::bays::{
    beats, read_ledger, read_log, refund, set_beats, write_ledger, write_log,
};
use mod_underforge::expansion::ledger::{Cost, Ledger, Log};

const PLAYER: u128 = 0xF000_0000_0000_0001_8000_0000_0000_0002;
const FIBRE: &str = "underforge:fibre";
const GRIT: &str = "underforge:grit";
const CORD: &str = "underforge:cord";

fn server() -> FakeHost {
    let mut host = FakeHost::new();
    let ids = [FIBRE, GRIT, CORD, "minecraft:stone"].map(|id| Identifier::parse(id).unwrap());
    host.registries.resolve_items(ids).unwrap();
    for (id, size) in [(FIBRE, 64), (GRIT, 64), (CORD, 1), ("minecraft:stone", 64)] {
        let components = &mut host.registries;
        components.item_component(id, "minecraft:max_stack_size", Tag::Int(size));
    }
    host.join(PLAYER, 1);
    host
}

fn stack(host: &FakeHost, id: &str, count: u32) -> ItemStack {
    let host: &dyn mod_api::Host = host;
    let key = host.item_key(&Identifier::parse(id).unwrap()).unwrap();
    ItemStack::new(key, count).unwrap()
}

fn put(host: &mut FakeHost, slot: i32, stack: ItemStack) {
    let player = host.players.get_mut(PLAYER).unwrap();
    player.slots.insert(slot, stack);
}

fn counts(host: &FakeHost, id: &str) -> u32 {
    let slots = host.players.get(PLAYER).unwrap().slots.values();
    let equal = slots.filter(|stack| stack.item().id(host) == id);
    equal.map(ItemStack::count).sum()
}

fn cost(beats: u32) -> Cost {
    let items = match beats {
        0 => vec![(FIBRE.to_string(), 4), (GRIT.to_string(), 4)],
        _ => vec![],
    };
    Cost { items, beats }
}

fn give_back(host: &mut FakeHost, cost: &Cost) -> bool {
    let host: &mut dyn ServerHost = host;
    let done = host.transaction(|host, tx| match refund(host, tx, PLAYER, cost, &[CORD]) {
        true => Ok(()),
        false => Err(()),
    });
    done.is_ok()
}

fn sample() -> (Ledger, Log) {
    let (mut ledger, mut log) = (Ledger::default(), Log::default());
    ledger.pay(&mut log, PLAYER, 1 << 40, [-9, 33, 1], cost(0));
    ledger.pay(&mut log, 3, 5, [9, 34, -1], cost(1));
    let lost = ledger.payments[0].number;
    ledger.clone().refunded(&mut log, PLAYER, lost);
    (ledger, log)
}

#[test]
fn both_sides_come_back_as_they_were_saved() {
    let (ledger, log) = sample();
    assert_eq!(read_ledger(&write_ledger(&ledger)), Some(ledger));
    assert_eq!((log.missing.len(), log.work.len()), (1, 2));
    assert_eq!(read_log(&write_log(&log)), Some(log));
}

#[test]
fn other_versions_and_damage_are_not_read() {
    let (ledger, log) = sample();
    let broken = |good: Compound| {
        let names: Vec<_> = good.keys().cloned().collect();
        let mut all = Vec::new();
        for name in names {
            let mut missing = good.clone();
            missing.remove(&name);
            let mut other = good.clone();
            other.insert(name, Tag::Byte(1));
            all.extend([missing, other]);
        }
        let mut newer = good;
        newer.insert("version".into(), Tag::Int(2));
        all.push(newer);
        all
    };
    let ledgers = broken(write_ledger(&ledger));
    assert!(ledgers.iter().all(|saved| read_ledger(saved).is_none()));
    let logs = broken(write_log(&log));
    assert!(logs.iter().all(|saved| read_log(saved).is_none()));
}

#[test]
fn a_cord_keeps_beats_beside_what_others_stored() {
    let host = server();
    let mut cord = stack(&host, CORD, 1);
    assert_eq!(beats(&cord), Some(0));
    let data = |tag| Compound::from([("minecraft:custom_data".into(), Tag::Compound(tag))]);
    let theirs = Compound::from([("other:mod".into(), Tag::Int(9))]);
    cord.apply_components(&data(theirs)).unwrap();
    assert_eq!(beats(&cord), Some(0));
    assert!(set_beats(&mut cord, 5));
    assert_eq!(beats(&cord), Some(5));
    let saved = cord.components().unwrap().as_nbt();
    let Some(Tag::Compound(saved)) = saved.get(&"minecraft:custom_data".into()) else {
        panic!("no data");
    };
    assert_eq!(saved.get(&"other:mod".into()), Some(&Tag::Int(9)));
    // A newer version is not read, so nobody spends or overwrites it.
    let newer = Compound::from([
        ("version".into(), Tag::Int(2)),
        ("beats".into(), Tag::Int(5)),
    ]);
    let newer = Compound::from([(CORD.into(), Tag::Compound(newer))]);
    cord.apply_components(&data(newer)).unwrap();
    assert_eq!(beats(&cord), None);
}

#[test]
fn a_lost_price_comes_back_whole_or_waits() {
    let mut host = server();
    assert!(give_back(&mut host, &cost(0)));
    assert_eq!((counts(&host, FIBRE), counts(&host, GRIT)), (4, 4));
    // Room for the fibre alone is not enough.
    for slot in 0..36 {
        let stone = stack(&host, "minecraft:stone", 64);
        put(&mut host, slot, stone);
    }
    let fibre = stack(&host, FIBRE, 10);
    put(&mut host, 0, fibre);
    assert!(!give_back(&mut host, &cost(0)));
    assert_eq!((counts(&host, FIBRE), counts(&host, GRIT)), (10, 0));
}

#[test]
fn lost_beats_wait_for_a_cord_and_overfill_a_full_one() {
    let mut host = server();
    assert!(!give_back(&mut host, &cost(1)));
    let mut cord = stack(&host, CORD, 1);
    set_beats(&mut cord, 6);
    put(&mut host, 7, cord);
    assert!(give_back(&mut host, &cost(1)));
    let slots = &host.players.get(PLAYER).unwrap().slots;
    assert_eq!(beats(&slots[&7]), Some(7));
}
