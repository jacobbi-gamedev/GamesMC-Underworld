use underforge_machines::{Yard, around, turned};

#[test]
fn only_what_is_awake_is_visited() {
    let mut yard = Yard::default();
    for x in 0..10_000 {
        yard.wake([x, 0, 0], 5);
    }
    assert_eq!(yard.due(20, 20).len(), 10_000);
    for x in 1..10_000 {
        yard.sleep([x, 0, 0]);
    }
    assert_eq!(yard.due(40, 20), [([0, 0, 0], 20)]);
    yard.sleep([0, 0, 0]);
    assert!(yard.is_idle());
    assert_eq!(yard.count(), (10_000, 0));
    yard.wake_all(41);
    assert_eq!(yard.count(), (10_000, 10_000));
}

#[test]
fn time_counts_from_waking_and_never_twice() {
    let mut yard = Yard::default();
    let pos = [0, 0, 0];
    yard.wake(pos, 13);
    yard.wake(pos, 18);
    assert_eq!(yard.due(20, 20), [(pos, 7)]);
    assert_eq!(yard.due(20, 20), [(pos, 0)]);
    assert_eq!(yard.due(40, 20), [(pos, 20)]);
    assert_eq!(yard.due(9000, 20), [(pos, 20)], "a jump of the clock");
    assert_eq!(yard.due(100, 20), [(pos, 0)], "a clock set back");
    assert_eq!(yard.due(110, 20), [(pos, 10)]);
}

#[test]
fn a_chunk_takes_only_its_own_machines_along() {
    let mut yard = Yard::default();
    let inside = [[-16, 5, -1], [-1, 5, -16]];
    let outside = [[-17, 5, -1], [0, 5, -1], [-1, 5, 0], [-1, 5, -17]];
    for pos in inside.iter().chain(&outside) {
        yard.wake(*pos, 0);
    }
    yard.forget_chunk([-1, -1]);
    assert_eq!(yard.count(), (4, 4));
    let mut left: Vec<_> = yard.due(1, 20).into_iter().map(|(pos, _)| pos).collect();
    let mut expected = outside.to_vec();
    left.sort();
    expected.sort();
    assert_eq!(left, expected);
}

#[test]
fn sides_turn_with_the_block() {
    let sides = ["front", "back", "left", "right", "top", "bottom"];
    let at = |facing| turned(sides, facing);
    assert_eq!(
        at(Some("north")),
        ["bottom", "top", "front", "back", "right", "left"]
    );
    assert_eq!(at(None), at(Some("north")));
    assert_eq!(
        at(Some("south")),
        ["bottom", "top", "back", "front", "left", "right"]
    );
    assert_eq!(
        at(Some("west")),
        ["bottom", "top", "left", "right", "front", "back"]
    );
    assert_eq!(
        at(Some("east")),
        ["bottom", "top", "right", "left", "back", "front"]
    );
    assert_eq!(around([1, 2, 3])[4], Some([0, 2, 3]));
    assert_eq!(around([i32::MAX, 0, 0])[5], None);
}
