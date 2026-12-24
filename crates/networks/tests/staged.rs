//! The staged native mod compiles these sources as a module, not as a crate (ADR 0009).
#[path = "../src/lib.rs"]
#[allow(dead_code, unused_imports)]
mod networks;

#[test]
fn the_sources_work_as_a_module() {
    let mut networks = networks::Networks::default();
    let node = networks::NodeId(1);
    let net = networks.insert(node, 1, None).unwrap();
    assert_eq!(networks.network_of(node), Some(net));
}
