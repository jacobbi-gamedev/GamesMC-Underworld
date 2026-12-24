use std::{hint::black_box, time::Instant};
use underforge_networks::Graph;

const N: u32 = 10_000;
const RUNS: usize = 31;

fn main() {
    let mut samples = Vec::new();
    for run in 0..=RUNS {
        let mut graph = Graph::new();
        for id in 0..N {
            graph
                .add(id, 100, if id < N / 2 { 100 } else { 0 })
                .unwrap();
            if id > 0 {
                graph.connect(id - 1, id).unwrap();
            }
        }
        let mid = N / 2;
        let start = Instant::now();
        graph.disconnect(mid - 1, mid).unwrap();
        let size = black_box(graph.component(0).unwrap().len());
        let split = black_box(graph.distribute());
        graph.connect(mid - 1, mid).unwrap();
        let joined = black_box(graph.distribute());
        let elapsed = start.elapsed();
        assert_eq!((size, split, joined), (5000, 0, 250_000));
        assert!((0..N).all(|id| graph.amount(id) == Some(50)));
        if run > 0 {
            samples.push(elapsed);
        }
    }
    samples.sort_unstable();
    println!(
        "{N} nodes, {RUNS} samples: median {:?}, min {:?}, max {:?}",
        samples[RUNS / 2],
        samples[0],
        samples[RUNS - 1]
    );
}
