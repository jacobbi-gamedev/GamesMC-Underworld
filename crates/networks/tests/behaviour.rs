//! The rules a player can notice, one small case each.
use underforge_networks::{Content, NetError, NetId, Networks, NodeId, Port, PortId, Use};

const WATER: u32 = 1;
const OIL: u32 = 2;

/// Node and amount.
type Amounts = Vec<(u64, u64)>;

fn some(kind: u32, amount: u64) -> Option<Content> {
    Some(Content { kind, amount })
}

/// Nodes 0, 1, 2 and so on in a row.
fn row(contents: &[(u64, Option<Content>)]) -> Networks {
    let mut networks = Networks::default();
    for (n, &(capacity, content)) in (0..).zip(contents) {
        networks.insert(NodeId(n), capacity, content).unwrap();
        if n > 0 {
            networks.connect(NodeId(n - 1), NodeId(n)).unwrap();
        }
    }
    networks
}

fn net(networks: &Networks, node: u64) -> NetId {
    networks.network_of(NodeId(node)).unwrap()
}

fn line(networks: &Networks, node: u64) -> Option<Content> {
    networks.summary(net(networks, node)).unwrap().content
}

fn port(node: u64, side: u8, usage: Use) -> Port {
    let node = NodeId(node);
    Port {
        id: PortId { node, side },
        usage,
    }
}

fn provider(kind: u32, amount: u64) -> Use {
    Use::Provider(Content { kind, amount })
}

fn consumer(room: u64) -> Use {
    Use::Consumer { kind: None, room }
}

fn amounts(moves: &[(PortId, u64)]) -> Amounts {
    moves.iter().map(|(id, n)| (id.node.0, *n)).collect()
}

/// Plan and commit one step, returning what was given and taken for each node.
fn step(networks: &mut Networks, ports: &[Port]) -> (Amounts, Amounts) {
    let plan = networks.plan(net(networks, 0), ports).unwrap();
    let result = (amounts(plan.gives()), amounts(plan.takes()));
    networks.commit(plan).unwrap();
    result
}

#[test]
fn a_cut_divides_by_capacity_and_a_repair_restores_the_sum() {
    let mut networks = row(&[(10, some(WATER, 10)), (10, None), (30, None)]);
    assert_eq!(networks.disconnect(NodeId(1), NodeId(2)), Ok(true));
    assert_eq!(networks.disconnect(NodeId(1), NodeId(2)), Ok(false));
    assert_eq!(line(&networks, 0), some(WATER, 4));
    assert_eq!(line(&networks, 2), some(WATER, 6));
    networks.connect(NodeId(1), NodeId(2)).unwrap();
    assert_eq!(line(&networks, 2), some(WATER, 10));
}

#[test]
fn a_loop_is_not_cut_by_one_break() {
    let mut networks = row(&[(5, some(WATER, 5)); 4]);
    networks.connect(NodeId(3), NodeId(0)).unwrap();
    networks.disconnect(NodeId(1), NodeId(2)).unwrap();
    assert_eq!(networks.iter().count(), 1);
    assert_eq!(
        networks.remove(&[NodeId(0)]).unwrap(),
        [(NodeId(0), some(WATER, 5))]
    );
    assert_eq!(networks.iter().count(), 2);
}

#[test]
fn rounding_follows_ids_even_if_a_side_is_found_from_two_ends() {
    // Hub 9 touches 0, 1 and 2. Nodes 0 and 2 also meet at 20, and 2 has many leaves, so
    // the search from 2 is the larger one when they meet.
    let mut networks = Networks::default();
    for n in 0..21 {
        let capacity = u64::from(n == 1 || n == 2);
        networks.insert(NodeId(n), capacity, None).unwrap();
    }
    let leaves = (10..20).map(|n| (2, n));
    let links = [(9, 0), (9, 1), (9, 2), (0, 20), (20, 2)];
    for (a, b) in links.into_iter().chain(leaves) {
        networks.connect(NodeId(a), NodeId(b)).unwrap();
    }
    step(&mut networks, &[port(0, 0, provider(WATER, 1))]);
    networks.remove(&[NodeId(9)]).unwrap();
    // The side of node 0 comes first and is rounded down.
    assert_eq!(line(&networks, 0), None);
    assert_eq!(line(&networks, 1), some(WATER, 1));
}

#[test]
fn whose_turn_it_is_does_not_depend_on_who_joins_whom() {
    let turns = |swap: bool| {
        let mut networks = Networks::default();
        for n in 0..2 {
            networks.insert(NodeId(n), 0, None).unwrap();
        }
        let ports: Vec<Port> = (0..4).map(|n| port(n / 2, n as u8, consumer(9))).collect();
        let supply = port(0, 9, provider(WATER, 1));
        // Only node 0 has handed out an odd unit when the two meet.
        step(&mut networks, &[ports[0], ports[1], supply]);
        let (a, b) = if swap { (1, 0) } else { (0, 1) };
        networks.connect(NodeId(a), NodeId(b)).unwrap();
        let plan = networks
            .plan(net(&networks, 0), &[&ports[..], &[supply]].concat())
            .unwrap();
        plan.takes().to_vec()
    };
    assert_eq!(turns(false), turns(true));
    assert_eq!(turns(false)[0].0.side, 1);
}

#[test]
fn different_fluids_never_join_even_after_an_unload() {
    let mut networks = row(&[(10, some(WATER, 10)), (10, some(WATER, 10))]);
    let saved = networks.remove(&[NodeId(1)]).unwrap()[0].1;
    // While the other half is unloaded, this one is drained and refilled with oil.
    let ports = [port(0, 0, consumer(10))];
    assert_eq!(step(&mut networks, &ports).1, [(0, 10)]);
    assert_eq!(line(&networks, 0), None);
    step(&mut networks, &[port(0, 0, provider(OIL, 3))]);
    networks.insert(NodeId(1), 10, saved).unwrap();
    let refused = Err(NetError::KindConflict(OIL, WATER));
    assert_eq!(networks.connect(NodeId(0), NodeId(1)), refused);
    assert_eq!(line(&networks, 0), some(OIL, 3));
    assert_eq!(line(&networks, 1), some(WATER, 10));
    // Once one side is empty the same call works.
    step(&mut networks, &[port(0, 0, consumer(3))]);
    networks.connect(NodeId(0), NodeId(1)).unwrap();
    assert_eq!(line(&networks, 0), some(WATER, 10));
}

#[test]
fn the_line_decides_the_kind_and_an_empty_line_needs_agreement() {
    let mut networks = row(&[(10, None), (10, None)]);
    let ports = [
        port(0, 0, provider(WATER, 5)),
        port(1, 0, provider(OIL, 5)),
        port(1, 1, consumer(2)),
    ];
    let mixed = networks.plan(net(&networks, 0), &ports).err();
    assert_eq!(mixed, Some(NetError::KindConflict(WATER, OIL)));
    step(&mut networks, &ports[..1]);
    let plan = networks.plan(net(&networks, 0), &ports).unwrap();
    assert_eq!(plan.kind(), Some(WATER));
    assert_eq!(plan.blocked(), [ports[1].id]);
    assert_eq!(amounts(plan.gives()), [(0, 5)]);
    // A full tank of oil also counts as oil, although it offers nothing now.
    let tank = Use::Buffer {
        kind: Some(OIL),
        offer: 0,
        room: 9,
    };
    let filter = Use::Consumer {
        kind: Some(OIL),
        room: 9,
    };
    let (_, takes) = step(&mut networks, &[port(0, 0, tank), port(1, 0, filter)]);
    assert!(takes.is_empty());
}

#[test]
fn buffers_cover_a_shortage_and_store_a_surplus() {
    let battery = |offer, room| {
        port(
            1,
            0,
            Use::Buffer {
                kind: Some(WATER),
                offer,
                room,
            },
        )
    };
    let mut networks = row(&[(4, None), (0, None), (0, None)]);
    let day = [
        port(0, 0, provider(WATER, 30)),
        battery(6, 20),
        port(2, 0, consumer(8)),
    ];
    // 8 are used, 4 fill the line, 18 charge the battery.
    let moved = (vec![(0, 30)], vec![(1, 18), (2, 8)]);
    assert_eq!(step(&mut networks, &day), moved);
    let night = [battery(6, 20), port(2, 0, consumer(8))];
    assert_eq!(step(&mut networks, &night), (vec![(1, 4)], vec![(2, 8)]));
    assert_eq!(step(&mut networks, &night), (vec![(1, 6)], vec![(2, 6)]));
    // Two batteries alone do not shuffle content between each other.
    let mut other = battery(6, 20);
    other.id.side = 1;
    assert_eq!(
        step(&mut networks, &[battery(6, 20), other]),
        (vec![], vec![])
    );
}

#[test]
fn the_odd_unit_moves_on_even_when_supply_comes_every_second_step() {
    let mut networks = row(&[(0, None); 2]);
    let mut got = [0, 0];
    for tick in 0..20 {
        let ports = [
            port(0, 0, provider(WATER, tick % 2)),
            port(0, 1, consumer(9)),
            port(1, 0, consumer(9)),
        ];
        for (node, amount) in step(&mut networks, &ports).1 {
            got[node as usize] += amount;
        }
    }
    assert_eq!(got, [5, 5]);
}

#[test]
fn a_plan_is_void_after_any_change() {
    let mut networks = row(&[(10, some(WATER, 9)), (10, None)]);
    let ports = [port(0, 0, consumer(5))];
    let id = net(&networks, 0);
    let (first, second) = (networks.plan(id, &ports), networks.plan(id, &ports));
    networks.commit(first.unwrap()).unwrap();
    assert_eq!(networks.commit(second.unwrap()), Err(NetError::StalePlan));
    let third = networks.plan(id, &ports).unwrap();
    networks.remove(&[NodeId(1)]).unwrap();
    assert!(networks.commit(third).is_err());
    assert_eq!(line(&networks, 0), some(WATER, 2));
}

#[test]
fn bad_calls_change_nothing() {
    let mut networks = row(&[(10, some(WATER, 9)), (10, None)]);
    let missing = NodeId(9);
    assert_eq!(
        networks.remove(&[NodeId(0), missing]),
        Err(NetError::UnknownNode(missing))
    );
    let full = networks.insert(NodeId(2), 1, some(WATER, 2));
    assert_eq!(full, Err(NetError::OverCapacity(NodeId(2))));
    networks.insert(NodeId(3), u64::MAX, None).unwrap();
    let large = networks.connect(NodeId(3), NodeId(0));
    assert_eq!(large, Err(NetError::CapacityOverflow));
    let id = net(&networks, 0);
    let twice = [port(0, 0, consumer(1)), port(0, 0, consumer(1))];
    let plan = |ports: &[Port]| networks.plan(id, ports).err();
    assert_eq!(plan(&twice), Some(NetError::RepeatedPort(twice[0].id)));
    let foreign = port(3, 0, consumer(1));
    assert_eq!(plan(&[foreign]), Some(NetError::ForeignPort(foreign.id)));
    let unnamed = Use::Buffer {
        kind: None,
        offer: 1,
        room: 0,
    };
    let unnamed = port(0, 0, unnamed);
    assert_eq!(plan(&[unnamed]), Some(NetError::MissingKind(unnamed.id)));
    assert_eq!(line(&networks, 1), some(WATER, 9));
    assert_eq!(networks.iter().count(), 2);
}

#[test]
fn the_largest_amounts_divide_without_overflow() {
    let half = u64::MAX / 2;
    let mut networks = row(&[(half, some(WATER, half)), (half, some(WATER, half))]);
    networks.disconnect(NodeId(0), NodeId(1)).unwrap();
    assert_eq!(line(&networks, 0), some(WATER, half));
    assert_eq!(line(&networks, 1), some(WATER, half));
}

#[test]
fn routes_are_shortest_and_prefer_small_ids() {
    // 0-1-3 and 0-2-3 are equally long, 4 hangs behind 3, 5 is elsewhere.
    let mut networks = Networks::default();
    for n in 0..6 {
        networks.insert(NodeId(n), 0, None).unwrap();
    }
    for (a, b) in [(3, 4), (2, 3), (0, 2), (1, 3), (0, 1)] {
        networks.connect(NodeId(a), NodeId(b)).unwrap();
    }
    let routes = networks.routes(NodeId(0)).unwrap();
    let found: Vec<_> = routes.iter().map(|(n, d)| (n.0, d)).collect();
    assert_eq!(found, [(0, 0), (1, 1), (2, 1), (3, 2), (4, 3)]);
    let path = [0, 1, 3, 4].map(NodeId).to_vec();
    assert_eq!(routes.path(NodeId(4)), Some(path));
    assert_eq!(routes.path(NodeId(0)), Some(vec![NodeId(0)]));
    assert_eq!(
        (routes.path(NodeId(5)), routes.distance(NodeId(5))),
        (None, None)
    );
    // 7 is found before 6, but the path to 8 still prefers 6.
    for n in 6..9 {
        networks.insert(NodeId(n), 0, None).unwrap();
    }
    for (a, b) in [(1, 7), (2, 6), (7, 8), (6, 8)] {
        networks.connect(NodeId(a), NodeId(b)).unwrap();
    }
    let routes = networks.routes(NodeId(0)).unwrap();
    let path = [0, 2, 6, 8].map(NodeId).to_vec();
    assert_eq!(routes.path(NodeId(8)), Some(path));
    let shape = |n: &Networks| n.summary(net(n, 0)).unwrap().shape;
    let before = shape(&networks);
    networks.disconnect(NodeId(1), NodeId(3)).unwrap();
    assert_ne!(shape(&networks), before);
    let routes = networks.routes(NodeId(0)).unwrap();
    assert_eq!(routes.path(NodeId(3)), Some([0, 2, 3].map(NodeId).to_vec()));
}
