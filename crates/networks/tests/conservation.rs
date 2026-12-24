use underforge_networks::Graph;

const IDS: [u32; 5] = [0, 7, 18, 1_000_003, u32::MAX];
const N: usize = IDS.len();

// Transitive closure on a tiny adjacency matrix, independent of Graph's traversal.
// Row i is a bit set of all nodes reachable from i, including i itself.
fn closure(mut rows: [u32; N]) -> [u32; N] {
    for k in 0..N {
        let via = rows[k];
        for row in &mut rows {
            if *row & (1 << k) != 0 {
                *row |= via;
            }
        }
    }
    rows
}

fn amounts(graph: &Graph) -> [u64; N] {
    IDS.map(|id| graph.amount(id).unwrap())
}

fn total(values: &[u64; N], mask: u32) -> u128 {
    values
        .iter()
        .enumerate()
        .filter(|(i, _)| mask & (1 << i) != 0)
        .map(|(_, &amount)| u128::from(amount))
        .sum()
}

#[test]
fn every_five_node_topology_conserves_each_component() {
    let edges: Vec<_> = (0..N).flat_map(|i| (0..i).map(move |j| (i, j))).collect();
    let max = u64::MAX;
    let capacities = [1, max, 37, max, 101];
    for initial in [
        [0; N],
        capacities,
        [0, max, 1, max - 3, 0],
        [1, 0, 37, 0, 85],
    ] {
        let mut graph = Graph::new();
        for i in (0..N).rev() {
            graph.add(IDS[i], capacities[i], initial[i]).unwrap();
        }
        let mut links = std::array::from_fn(|i| 1u32 << i);
        let mut previous = 0usize;

        // Gray code visits every edge subset, changing one edge at a time.
        for n in 0usize..(1 << edges.len()) {
            let mask = n ^ (n >> 1);
            let before = amounts(&graph);
            if n > 0 {
                let (i, j) = edges[(previous ^ mask).trailing_zeros() as usize];
                if links[i] & (1 << j) == 0 {
                    graph.connect(IDS[i], IDS[j]).unwrap();
                } else {
                    graph.disconnect(IDS[j], IDS[i]).unwrap();
                }
                links[i] ^= 1 << j;
                links[j] ^= 1 << i;
                assert_eq!(amounts(&graph), before, "edge change at {mask:#b}");
            }
            previous = mask;
            let reach = closure(links);
            let moved = graph.distribute();
            let after = amounts(&graph);
            let mut gained = 0u128;
            for (i, &id) in IDS.iter().enumerate() {
                let expected: Vec<_> = IDS
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| reach[i] & (1 << j) != 0)
                    .map(|(_, &other)| other)
                    .collect();
                assert_eq!(graph.component(id).unwrap(), expected, "mask {mask:#b}");
                assert_eq!(
                    total(&before, reach[i]),
                    total(&after, reach[i]),
                    "mask {mask:#b}"
                );
                assert!(after[i] <= capacities[i], "node {id}, mask {mask:#b}");
                gained += u128::from(after[i].saturating_sub(before[i]));
            }
            assert_eq!(moved, gained, "mask {mask:#b}");
        }
    }
}

#[test]
fn total_movement_can_exceed_a_single_counter() {
    let mut graph = Graph::new();
    assert_eq!(graph.distribute(), 0);
    let full = u64::MAX - 1;
    for id in [0, 2, 4] {
        graph.add(id, full, full).unwrap();
        graph.add(id + 1, full, 0).unwrap();
        graph.connect(id, id + 1).unwrap();
    }
    assert_eq!(graph.distribute(), 3 * u128::from(full / 2));
    for id in 0..6 {
        assert_eq!(graph.amount(id), Some(full / 2));
    }
    assert_eq!(graph.distribute(), 0);
}

#[test]
fn refused_changes_leave_stock_and_links_intact() {
    let mut graph = Graph::new();
    graph.add(1, 20, 17).unwrap();
    graph.add(2, 20, 3).unwrap();
    graph.connect(1, 2).unwrap();

    assert!(graph.add(1, 99, 99).is_err());
    assert!(graph.add(3, 5, 6).is_err());
    assert!(graph.connect(1, 1).is_err());
    assert!(graph.connect(1, 3).is_err());
    assert!(graph.disconnect(3, 2).is_err());
    assert!(graph.component(3).is_err());
    assert_eq!(graph.amount(3), None);
    assert_eq!(graph.amount(1), Some(17));
    assert_eq!(graph.amount(2), Some(3));
    assert_eq!(graph.component(1).unwrap(), [1, 2]);
    assert_eq!(graph.component(2).unwrap(), [1, 2]);
}
