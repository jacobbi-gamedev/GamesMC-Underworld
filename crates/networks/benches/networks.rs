use std::{hint::black_box, time::Instant};
use underforge_networks::{Content, Networks, NodeId, Port, PortId, Use};

const SIDE: u64 = 100;
const NODES: u64 = SIDE * SIDE;
const MIDDLE: u64 = NODES / 2;

type Links = Vec<(u64, u64)>;

/// Time `work` only; `reset` puts the network back between samples.
fn measure<S, T>(
    name: &str,
    runs: usize,
    state: &mut S,
    mut work: impl FnMut(&mut S) -> T,
    mut reset: impl FnMut(&mut S, T),
) {
    let mut ns = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = Instant::now();
        let result = black_box(work(state));
        ns.push(start.elapsed().as_nanos());
        reset(state, result);
    }
    ns.sort_unstable();
    println!(
        "{name}: median {} ns, p95 {} ns, max {} ns ({runs} runs)",
        ns[runs / 2],
        ns[runs * 95 / 100],
        ns[runs - 1]
    );
}

fn build(links: &Links) -> Networks {
    let mut networks = Networks::default();
    let content = Some(Content { kind: 1, amount: 7 });
    for n in 0..NODES {
        networks.insert(NodeId(n), 10, content).unwrap();
    }
    for &(a, b) in links {
        networks.connect(NodeId(a), NodeId(b)).unwrap();
    }
    networks
}

fn check(networks: &Networks, count: usize) {
    assert_eq!(networks.iter().count(), count);
    let amounts = networks.iter().map(|n| networks.summary(n).unwrap());
    let total: u64 = amounts.map(|s| s.content.map_or(0, |c| c.amount)).sum();
    assert_eq!(total, NODES * 7);
}

fn cut(name: &str, networks: &mut Networks, a: u64, b: u64, sides: usize) {
    let (a, b) = (NodeId(a), NodeId(b));
    measure(
        name,
        500,
        networks,
        |n| n.disconnect(a, b).unwrap(),
        |n, _| {
            check(n, sides);
            n.connect(a, b).unwrap();
        },
    );
}

fn ports(count: u64) -> Vec<Port> {
    (0..count)
        .map(|n| {
            let amount = 1 + n % 13;
            let usage = match n % 4 {
                0 => Use::Provider(Content { kind: 1, amount }),
                1 | 2 => Use::Consumer {
                    kind: None,
                    room: amount,
                },
                _ => Use::Buffer {
                    kind: Some(1),
                    offer: amount,
                    room: amount,
                },
            };
            let node = NodeId(n * (NODES / count));
            Port {
                id: PortId { node, side: 0 },
                usage,
            }
        })
        .collect()
}

fn main() {
    let row: Links = (1..NODES).map(|n| (n - 1, n)).collect();
    let mut grid = Links::new();
    for n in 0..NODES {
        if n % SIDE + 1 < SIDE {
            grid.push((n, n + 1));
        }
        if n + SIDE < NODES {
            grid.push((n, n + SIDE));
        }
    }

    for (name, links) in [("row", &row), ("grid", &grid)] {
        let start = Instant::now();
        let networks = build(links);
        println!("Build {name} of {NODES} nodes: {:?}", start.elapsed());
        check(&networks, 1);
    }

    let mut networks = build(&row);
    cut(
        "row: cut in the middle",
        &mut networks,
        MIDDLE - 1,
        MIDDLE,
        2,
    );
    cut("row: cut near the end", &mut networks, 9, 10, 2);
    let (a, b) = (NodeId(MIDDLE - 1), NodeId(MIDDLE));
    networks.disconnect(a, b).unwrap();
    measure(
        "row: join two halves",
        500,
        &mut networks,
        |n| n.connect(a, b).unwrap(),
        |n, _| {
            check(n, 1);
            n.disconnect(a, b).unwrap();
        },
    );
    networks.connect(a, b).unwrap();
    networks.connect(NodeId(0), NodeId(NODES - 1)).unwrap();
    cut("ring: open it", &mut networks, MIDDLE - 1, MIDDLE, 1);

    let mut networks = build(&grid);
    cut(
        "grid: remove one link",
        &mut networks,
        MIDDLE,
        MIDDLE + 1,
        1,
    );
    // Two halves of 5,000 that hang together by one link.
    let mut bridge = grid.clone();
    bridge.retain(|&(a, b)| !(a < MIDDLE && b >= MIDDLE && a != MIDDLE - 1));
    let mut halves = build(&bridge);
    cut(
        "grid: cut the only bridge",
        &mut halves,
        MIDDLE - 1,
        MIDDLE - 1 + SIDE,
        2,
    );

    // A 16 by 16 chunk in the middle of the grid.
    let chunk: Vec<NodeId> = (0..256)
        .map(|n| NodeId((40 + n / 16) * SIDE + 40 + n % 16))
        .collect();
    let around: Links = grid
        .iter()
        .filter(|(a, b)| chunk.contains(&NodeId(*a)) || chunk.contains(&NodeId(*b)))
        .copied()
        .collect();
    let load = |n: &mut Networks, saved: Vec<(NodeId, Option<Content>)>| {
        for (id, content) in saved {
            n.insert(id, 10, content).unwrap();
        }
        for &(a, b) in &around {
            n.connect(NodeId(a), NodeId(b)).unwrap();
        }
    };
    measure(
        "grid: unload a chunk of 256",
        500,
        &mut networks,
        |n| n.remove(&chunk).unwrap(),
        |n, saved| {
            load(n, saved);
            check(n, 1);
        },
    );
    let mut state = (networks.remove(&chunk).unwrap(), networks);
    measure(
        "grid: load a chunk of 256",
        500,
        &mut state,
        |(saved, n)| load(n, std::mem::take(saved)),
        |(saved, n), ()| {
            check(n, 1);
            *saved = n.remove(&chunk).unwrap();
        },
    );
    let (saved, mut networks) = state;
    load(&mut networks, saved);

    let net = networks.network_of(NodeId(0)).unwrap();
    for count in [100, 1_000, 10_000] {
        let ports = ports(count);
        measure(
            &format!("plan and commit with {count} ports"),
            1_000,
            &mut networks,
            |n| {
                let plan = n.plan(net, &ports).unwrap();
                n.commit(plan).unwrap();
            },
            |_, ()| {},
        );
    }
    measure(
        "shares to save",
        500,
        &mut networks,
        |n| n.shares(net).unwrap(),
        |_, shares| assert_eq!(shares.len() as u64, NODES),
    );
    measure(
        "routes from one node",
        200,
        &mut networks,
        |n| n.routes(NodeId(0)).unwrap(),
        |_, routes| assert_eq!(routes.iter().count() as u64, NODES),
    );
    println!("{} pid={}", std::env::consts::ARCH, std::process::id());
}
