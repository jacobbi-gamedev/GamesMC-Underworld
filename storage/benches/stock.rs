use std::{hint::black_box, time::Instant};
use underforge_storage::{
    Key,
    index::{Index, Slot, SlotId},
    planner::{Catalog, Recipe},
    preview,
};

const TYPES: Key = 100_000;
const RUNS: usize = 10_000;

fn id(key: Key) -> SlotId {
    SlotId {
        inventory: key.into(),
        generation: 1,
        slot: 0,
    }
}
fn stock(key: Key, revision: u64) -> Slot {
    Slot {
        key,
        count: 64 - revision % 2,
        minimum: 4,
        reserved: 2,
        priority: 0,
        revision,
    }
}

fn measure(name: &str, mut work: impl FnMut(usize)) {
    let mut ns = Vec::with_capacity(RUNS);
    for i in 0..RUNS {
        let start = Instant::now();
        work(i);
        ns.push(start.elapsed().as_nanos());
    }
    ns.sort_unstable();
    println!(
        "{name}: median {} ns, p95 {} ns",
        ns[RUNS / 2],
        ns[RUNS * 95 / 100]
    );
}

fn main() {
    let mut index = Index::default();
    let start = Instant::now();
    for key in 0..TYPES {
        index.update(id(key), stock(key, 1)).unwrap();
    }
    println!("Build {TYPES} keys: {:?}", start.elapsed());
    assert_eq!(index.page(None, TYPES as usize).len(), TYPES as usize);
    measure("hot update", |i| {
        assert!(index.update(id(0), stock(0, i as u64 + 2)).unwrap());
    });
    measure("sparse update", |i| {
        let k = 1 + (i as Key * 7919) % (TYPES - 1);
        assert!(index.update(id(k), stock(k, 2)).unwrap());
    });
    measure("page of 32", |i| {
        black_box(index.page(Some(i as Key * 7919 % (TYPES - 33)), 32));
    });
    let catalog = Catalog::new(vec![
        Recipe {
            output: TYPES,
            amount: 1,
            inputs: vec![(TYPES + 1, 2), (TYPES + 2, 1)],
        },
        Recipe {
            output: TYPES + 1,
            amount: 1,
            inputs: vec![(10, 2)],
        },
        Recipe {
            output: TYPES + 2,
            amount: 1,
            inputs: vec![(10, 3)],
        },
    ])
    .unwrap();
    measure("shared input preview", |_| {
        black_box(preview(&index, &catalog, TYPES, 1).unwrap());
    });
    println!("{} pid={}", std::env::consts::ARCH, std::process::id());
}
