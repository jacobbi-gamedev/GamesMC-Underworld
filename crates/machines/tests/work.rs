use underforge_machines::{Piece, Recipe, Slot, Spec, State, Status, accepts};

const SPEC: Spec = Spec {
    inputs: 2,
    capacity: 400,
    per_tick: 2,
};

type Items = [Slot<&'static str>];

fn recipe(
    key: &str,
    inputs: &[(&'static str, u32)],
    result: (&'static str, u32),
) -> Recipe<&'static str> {
    Recipe {
        key: key.into(),
        inputs: inputs.to_vec(),
        result,
        time: 200,
    }
}

fn light() -> Vec<Recipe<&'static str>> {
    vec![recipe("light", &[("fibre", 1), ("grit", 2)], ("light", 1))]
}

fn size(_: &'static str) -> u32 {
    64
}

fn count(slots: &Items, item: &str) -> u32 {
    let counts = slots.iter().map(|slot| match slot {
        Slot::Plain(other, count) if *other == item => *count,
        _ => 0,
    });
    counts.sum()
}

fn charged(energy: u32) -> State {
    State {
        energy,
        piece: None,
    }
}

fn done(state: &State) -> Option<u32> {
    state.piece.as_ref().map(|piece| piece.done)
}

fn filled() -> Vec<Slot<&'static str>> {
    vec![Slot::Plain("fibre", 3), Slot::Plain("grit", 6), Slot::Empty]
}

#[test]
fn a_piece_takes_its_time_energy_and_ingredients_once() {
    let (mut state, mut slots) = (charged(400), filled());
    for beat in 1..10 {
        assert_eq!(
            state.advance(SPEC, &light(), &mut slots, size, 20),
            Status::Working
        );
        assert_eq!(
            (done(&state), state.energy),
            (Some(beat * 20), 400 - beat * 40)
        );
        assert_eq!(slots, filled(), "nothing is taken before the piece is done");
    }
    state.advance(SPEC, &light(), &mut slots, size, 20);
    assert_eq!(state.energy, 0);
    let after = [
        Slot::Plain("fibre", 2),
        Slot::Plain("grit", 4),
        Slot::Plain("light", 1),
    ];
    assert_eq!(slots, after);
    assert_eq!(done(&state), Some(0));
}

#[test]
fn one_long_step_equals_many_short_ones() {
    let mut quick = light();
    quick[0].time = 7;
    let run = |steps: &[u32]| {
        let (mut state, mut slots) = (charged(400), filled());
        for ticks in steps {
            state.advance(SPEC, &quick, &mut slots, size, *ticks);
        }
        (state, slots)
    };
    let long = run(&[20]);
    assert_eq!(long, run(&[1; 20]));
    assert_eq!(long, run(&[3, 0, 13, 4]));
    assert_eq!(count(&long.1, "light"), 2);
    assert_eq!((done(&long.0), long.0.energy), (Some(6), 360));
}

#[test]
fn running_dry_keeps_the_piece_and_goes_on_later() {
    let (mut state, mut slots) = (charged(101), filled());
    assert_eq!(
        state.advance(SPEC, &light(), &mut slots, size, 60),
        Status::NoPower
    );
    assert_eq!((done(&state), state.energy), (Some(50), 1));
    assert_eq!(
        state.advance(SPEC, &light(), &mut slots, size, 20),
        Status::NoPower
    );
    assert_eq!((done(&state), state.energy), (Some(50), 1));
    assert_eq!(state.wants(SPEC, &light(), &slots, size), 399);
    state.energy += 299;
    state.advance(SPEC, &light(), &mut slots, size, 150);
    assert_eq!((count(&slots, "light"), state.energy), (1, 0));
}

#[test]
fn a_full_output_stops_without_using_anything() {
    let mut slots = filled();
    slots[2] = Slot::Plain("light", 63);
    let mut state = charged(400);
    state.advance(SPEC, &light(), &mut slots, size, 199);
    slots[2] = Slot::Plain("light", 64);
    let before = (slots.clone(), charged(2));
    assert_eq!(
        state.advance(SPEC, &light(), &mut slots, size, 20),
        Status::Full
    );
    assert_eq!(
        (&slots, state.energy, done(&state)),
        (&before.0, 2, Some(199))
    );
    assert_eq!(state.wants(SPEC, &light(), &slots, size), 0);
    // Something else in the output blocks as well.
    for other in [Slot::Plain("stone", 1), Slot::Special] {
        slots[2] = other;
        assert_eq!(
            state.advance(SPEC, &light(), &mut slots, size, 20),
            Status::Full
        );
    }
    slots[2] = Slot::Empty;
    state.advance(SPEC, &light(), &mut slots, size, 1);
    assert_eq!((count(&slots, "light"), state.energy), (1, 0));
}

#[test]
fn a_product_may_spread_over_several_slots() {
    let recipes = [recipe("steps", &[("grit", 1)], ("step", 3))];
    let mut slots = [
        Slot::Plain("grit", 2),
        Slot::Empty,
        Slot::Empty,
        Slot::Plain("step", 63),
    ];
    let mut state = charged(400);
    state.advance(SPEC, &recipes, &mut slots, size, 200);
    assert_eq!(
        slots[2..],
        [Slot::Plain("step", 2), Slot::Plain("step", 64)]
    );
}

#[test]
fn each_reason_to_rest_is_told_apart() {
    let status = |slots: [Slot<&'static str>; 3]| {
        let mut slots = slots;
        charged(400).advance(SPEC, &light(), &mut slots, size, 20)
    };
    let fibre = Slot::Plain("fibre", 1);
    let grit = |count| Slot::Plain("grit", count);
    let no = Slot::Empty;
    assert_eq!(status([no, no, no]), Status::Empty);
    assert_eq!(status([no, no, Slot::Plain("light", 1)]), Status::Empty);
    assert_eq!(status([fibre, no, no]), Status::Missing);
    assert_eq!(status([fibre, grit(1), no]), Status::Missing);
    assert_eq!(status([fibre, grit(2), no]), Status::Working);
    assert_eq!(status([grit(2), fibre, no]), Status::Working);
    assert_eq!(status([fibre, Slot::Plain("nap", 1), no]), Status::NoRecipe);
    assert_eq!(status([Slot::Special, no, no]), Status::NoRecipe);
    let resting = Status::ALL
        .into_iter()
        .filter(|status| !status.waits_for_time());
    assert_eq!(resting.count(), 5);
    for (number, status) in Status::ALL.into_iter().enumerate() {
        assert_eq!(status as usize, number);
    }
}

#[test]
fn one_item_in_two_slots_counts_together() {
    let recipes = [recipe("wad", &[("grit", 5)], ("wad", 1))];
    let mut slots = [Slot::Plain("grit", 3), Slot::Plain("grit", 3), Slot::Empty];
    charged(400).advance(SPEC, &recipes, &mut slots, size, 200);
    assert_eq!(
        slots,
        [Slot::Empty, Slot::Plain("grit", 1), Slot::Plain("wad", 1)]
    );
}

#[test]
fn a_changed_or_removed_recipe_loses_no_item() {
    let (mut state, mut slots) = (charged(400), filled());
    state.advance(SPEC, &light(), &mut slots, size, 100);
    let mut slower = light();
    slower[0].time = 300;
    state.advance(SPEC, &slower, &mut slots, size, 20);
    let fresh = Piece {
        recipe: "light".into(),
        time: 300,
        done: 20,
    };
    assert_eq!(state.piece, Some(fresh));
    assert_eq!(
        state.advance(SPEC, &[], &mut slots, size, 20),
        Status::NoRecipe
    );
    assert_eq!((state.piece, slots), (None, filled()));
}

#[test]
fn taking_the_ingredients_out_ends_the_piece() {
    let (mut state, mut slots) = (charged(400), filled());
    state.advance(SPEC, &light(), &mut slots, size, 100);
    slots[1] = Slot::Empty;
    assert_eq!(
        state.advance(SPEC, &light(), &mut slots, size, 20),
        Status::Missing
    );
    assert_eq!((done(&state), state.energy), (None, 200));
}

#[test]
fn automation_cannot_block_the_slots() {
    let mut recipes = light();
    recipes.push(recipe("felt", &[("nap", 2)], ("felt", 1)));
    let ok = |slots: [Slot<&'static str>; 2], index, item| accepts(&recipes, &slots, index, item);
    let (no, fibre) = (Slot::Empty, Slot::Plain("fibre", 1));
    assert!(ok([no, no], 0, "grit") && ok([no, no], 1, "grit"));
    assert!(ok([fibre, no], 0, "fibre") && ok([fibre, no], 1, "grit"));
    assert!(!ok([fibre, no], 1, "fibre"), "it would fill both slots");
    assert!(!ok([fibre, no], 1, "nap"), "no recipe takes both");
    assert!(!ok([fibre, no], 0, "grit") && !ok([no, no], 0, "stone"));
    assert!(!ok([Slot::Special, no], 1, "grit") && !ok([no, no], 2, "grit"));
}

/// Random work on a random machine, checked against the sums.
#[test]
fn nothing_is_lost_or_doubled() {
    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    let mut random = move |below: u32| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % u64::from(below)) as u32
    };
    for _ in 0..300 {
        let mut recipes = light();
        recipes[0].time = 1 + random(30);
        recipes[0].result.1 = 1 + random(3);
        let per_piece = recipes[0].result.1;
        let mut slots = vec![Slot::Empty; 4];
        let mut state = State::default();
        let (mut put, mut taken, mut worked, mut drawn) = ([0, 0], 0, 0, 0);
        for _ in 0..200 {
            match random(5) {
                kind @ 0..=1 => {
                    let item = ["fibre", "grit"][kind as usize];
                    let has = count(&slots, item);
                    let more = random(4).min(64 - has);
                    if has + more > 0 {
                        slots[kind as usize] = Slot::Plain(item, has + more);
                    }
                    put[kind as usize] += more;
                }
                2 => {
                    taken += count(&slots, "light");
                    slots[2..].fill(Slot::Empty);
                }
                3 => {
                    let part = random(100).min(state.wants(SPEC, &recipes, &slots, size));
                    state.energy += part;
                    drawn += part;
                }
                _ => {
                    let before = state.energy;
                    state.advance(SPEC, &recipes, &mut slots, size, random(41));
                    worked += before - state.energy;
                }
            }
            let made = taken + count(&slots, "light");
            assert_eq!(made % per_piece, 0);
            let pieces = made / per_piece;
            assert_eq!(count(&slots, "fibre") + pieces, put[0]);
            assert_eq!(count(&slots, "grit") + 2 * pieces, put[1]);
            assert_eq!(state.energy + worked, drawn);
            assert!(state.energy <= SPEC.capacity);
            assert!(worked >= pieces * recipes[0].time * SPEC.per_tick);
        }
    }
}
