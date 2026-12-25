//! What each step may change, and that no order of steps loses or adds anything.
use underforge_expansion::*;

const QUIET: Cell = Cell::Seam(Pressure::Quiet);
const RAISED: Cell = Cell::Seam(Pressure::Raised);
const JAMMED: Cell = Cell::Seam(Pressure::Jammed);

fn face(seams: Cell, anchors: Cell) -> Face {
    Face {
        seams: [seams; 9],
        anchors: [anchors; 2],
        hung: [false; 9],
    }
}

fn take(face: Face, step: Step) -> Face {
    face.with(&plan(&face, step).unwrap())
}

fn opened(edits: &[Edit]) -> Vec<usize> {
    edits
        .iter()
        .map(|edit| match *edit {
            Edit {
                place: Place::Seam(i),
                to: Cell::Open,
            } => i,
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn an_unbraced_face_warns_then_jams_and_can_be_cleared() {
    let quiet = face(QUIET, Cell::Anchor);
    let raised = take(quiet, Step::Warn);
    assert_eq!(raised, face(RAISED, Cell::Anchor));
    assert_eq!(plan(&raised, Step::Warn), Ok(vec![]));
    let jammed = take(raised, Step::Jam);
    assert_eq!(jammed, face(JAMMED, Cell::Anchor));
    for step in [Step::Warn, Step::Jam, Step::Seat(0), Step::Cut(Line::Row)] {
        assert_eq!(plan(&jammed, step), Err(Refusal::Jammed));
    }
    assert_eq!(take(jammed, Step::Clear), quiet);
    assert_eq!(plan(&quiet, Step::Clear), Err(Refusal::NotJammed));
}

#[test]
fn a_jam_changes_only_the_rock_that_is_left() {
    let mut part = face(QUIET, Cell::Anchor);
    part.seams[0] = Cell::Open;
    part.seams[4] = Cell::Other;
    let jammed = take(part, Step::Jam);
    assert_eq!(
        (jammed.seams[0], jammed.seams[4]),
        (Cell::Open, Cell::Other)
    );
    assert_eq!(jammed.seams[1], JAMMED);
    // The two halves of a face can come from saves of different age. One jammed block is enough.
    let mut half = face(QUIET, Cell::Brace);
    half.seams[8] = JAMMED;
    assert_eq!(plan(&half, Step::Cut(Line::Row)), Err(Refusal::Jammed));
    assert_eq!(take(half, Step::Clear), face(QUIET, Cell::Brace));
}

#[test]
fn a_brace_goes_only_where_an_anchor_is() {
    let bare = face(RAISED, Cell::Anchor);
    let one = take(bare, Step::Seat(1));
    assert_eq!(one.anchors, [Cell::Anchor, Cell::Brace]);
    assert_eq!(plan(&one, Step::Seat(1)), Err(Refusal::NoAnchor));
    assert_eq!(plan(&one, Step::Cut(Line::Row)), Err(Refusal::Unbraced));
    let both = take(one, Step::Seat(0));
    assert!(both.braced());
    assert_eq!(plan(&both, Step::Warn), Err(Refusal::NoAnchor));
    // A raised lip does not stop a braced cut.
    assert!(plan(&both, Step::Cut(Line::Row)).is_ok());
    let mut taken = bare;
    taken.anchors[0] = Cell::Other;
    for step in [Step::Warn, Step::Seat(1), Step::Cut(Line::Row)] {
        assert_eq!(
            plan(&taken, step),
            Err(Refusal::Finished),
            "nobody could brace it"
        );
    }
    assert_eq!(take(both, Step::Unseat(0)).anchors[0], Cell::Anchor);
    assert_eq!(plan(&bare, Step::Unseat(0)), Err(Refusal::NoBrace));
}

#[test]
fn rows_go_from_the_top_and_strips_from_the_first_anchor() {
    let braced = face(QUIET, Cell::Brace);
    let lines = |line| {
        let mut face = braced;
        let mut found = Vec::new();
        while let Ok(edits) = plan(&face, Step::Cut(line)) {
            found.push(opened(&edits));
            face = face.with(&edits);
        }
        assert!(face.finished());
        assert_eq!(plan(&face, Step::Cut(line)), Err(Refusal::Finished));
        found
    };
    assert_eq!(lines(Line::Row), [[0, 1, 2], [3, 4, 5], [6, 7, 8]]);
    let strip = |from| Line::Strip { from };
    assert_eq!(lines(strip(0)), [[0, 3, 6], [1, 4, 7], [2, 5, 8]]);
    assert_eq!(lines(strip(1)), [[2, 5, 8], [1, 4, 7], [0, 3, 6]]);
}

#[test]
fn tools_finish_what_a_hand_began() {
    let mut part = face(QUIET, Cell::Brace);
    for i in [0, 1, 2, 4] {
        part.seams[i] = Cell::Open;
    }
    assert_eq!(part.open_rows(), 1);
    let row = plan(&part, Step::Cut(Line::Row)).unwrap();
    assert_eq!(opened(&row), [3, 5]);
    let strip = plan(&part, Step::Cut(Line::Strip { from: 0 })).unwrap();
    assert_eq!(opened(&strip), [3, 6]);
}

#[test]
fn a_cut_waits_for_what_a_player_built() {
    let mut built = face(QUIET, Cell::Brace);
    built.seams[1] = Cell::Other;
    assert_eq!(plan(&built, Step::Cut(Line::Row)), Err(Refusal::Blocked(1)));
    let strip = plan(&built, Step::Cut(Line::Strip { from: 0 })).unwrap();
    assert_eq!(opened(&strip), [0, 3, 6]);
    let mut hung = face(QUIET, Cell::Brace);
    hung.hung[2] = true;
    assert_eq!(plan(&hung, Step::Cut(Line::Row)), Err(Refusal::Blocked(2)));
}

/// Every face that steps can reach, from the quiet one, with any one block taken by a player.
#[test]
fn no_step_adds_rock_or_touches_anything_else() {
    let mut steps = vec![Step::Warn, Step::Jam, Step::Clear, Step::Cut(Line::Row)];
    for i in 0..2 {
        steps.extend([Step::Seat(i), Step::Unseat(i)]);
        steps.push(Step::Cut(Line::Strip { from: i }));
    }
    for other in 0..9 {
        let mut start = face(QUIET, Cell::Anchor);
        start.seams[other] = Cell::Other;
        let mut found = vec![start];
        let mut next = 0;
        while next < found.len() {
            let face = found[next];
            next += 1;
            for &step in &steps {
                let Ok(edits) = plan(&face, step) else {
                    continue;
                };
                assert!(edits.len() <= MOST_EDITS);
                let after = face.with(&edits);
                for i in 0..9 {
                    match face.seams[i] {
                        Cell::Seam(_) => {}
                        before => assert_eq!(after.seams[i], before, "{step:?}"),
                    }
                }
                if let Step::Cut(_) = step {
                    assert!(face.braced() && !face.jammed());
                    assert!(edits.len() <= 3);
                } else {
                    let rock = |face: &Face| face.seams.map(|c| matches!(c, Cell::Seam(_)));
                    assert_eq!(rock(&face), rock(&after), "{step:?}");
                }
                // Done twice, a warning, jam or clearing is the same as done once.
                if !matches!(step, Step::Cut(_)) {
                    assert_eq!(plan(&after, step).unwrap_or_default(), []);
                }
                if !found.contains(&after) {
                    found.push(after);
                }
            }
        }
        let count = |f: fn(&Face) -> bool| found.iter().filter(|face| f(face)).count();
        println!(
            "{other}: {} {} {}",
            found.len(),
            count(Face::jammed),
            count(Face::braced)
        );
        assert!(count(Face::jammed) > 0 && count(Face::braced) > 0);
    }
}

#[test]
fn everybody_is_warned_before_they_can_jam() {
    let mut warnings = Warnings::default();
    assert_eq!(warnings.next(1, 0, 100), Step::Warn);
    warnings.warned(1, 0, 100);
    // Already under way when the lip rose. Trying again and again does not put off the jam.
    assert_eq!(warnings.next(1, 0, 139), Step::Warn);
    warnings.warned(1, 0, 139);
    assert_eq!(warnings.next(1, 0, 140), Step::Jam);
    // Another player, or another bay, starts with a warning.
    assert_eq!(warnings.next(2, 0, 500), Step::Warn);
    assert_eq!(warnings.next(1, 1, 500), Step::Warn);
    warnings.warned(2, 0, 500);
    warnings.reset(0);
    assert_eq!(warnings.next(1, 0, 900), Step::Warn);
    assert_eq!(warnings.next(2, 0, 900), Step::Warn);
}

#[test]
fn the_queue_gives_everybody_one_turn() {
    let mut queue = Queue::default();
    assert!(queue.push(1, 'a') && !queue.push(1, 'b') && queue.push(2, 'c') && queue.push(3, 'd'));
    queue.forget(2);
    assert_eq!(queue.pop(), Some((1, 'a')));
    assert!(queue.push(1, 'e'));
    assert_eq!([queue.pop(), queue.pop()], [Some((3, 'd')), Some((1, 'e'))]);
    assert_eq!(queue.pop(), None);
}
