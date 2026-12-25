//! The generated tables pass through the ModCore registry the way the native mod loads them.
use underforge_content::{
    definitions::*,
    loader::{Declaration, Kind, Tables},
};
use underforge_modcore::{Catalog, Definition, Key, Name, Origin, Problem, Registry};

const NONE: Tables = Tables {
    blocks: &[],
    items: &[],
    machines: &[],
    sources: &[],
    tools: &[],
    power: &[],
};

const REED: Source = Source {
    id: "underforge:reed",
    mount: "underforge:reed",
    place: Place::Room,
    gives: Stack {
        id: "underforge:fibre",
        count: 1,
    },
    work: Work::Stroke,
    period: 60,
    hum: Hum::Any,
    loud_period: Fraction { num: 1, den: 1 },
    min_distance: 0,
    needs: &["underforge:glove"],
};

const REED_BLOCK: Block = Block {
    id: "underforge:reed",
    item: false,
};

const WEDGE: Tool = Tool {
    id: "underforge:wedge",
    cut_ticks: None,
    bay: None,
    charge: None,
};

fn load(tables: Tables) -> (Catalog<()>, Vec<Problem>) {
    let key = |kind: Kind, id: &str| Key {
        kind: Name::new(kind.name()).unwrap(),
        id: id.parse().unwrap(),
    };
    let mut registry = Registry::new(Name::new("underforge").unwrap());
    for Declaration {
        kind,
        id,
        file,
        needs,
    } in tables.declarations()
    {
        registry.declare(Definition {
            key: key(kind, id),
            origin: Origin {
                feature: Name::new("content").unwrap(),
                source: file,
            },
            references: needs.iter().map(|(kind, id)| key(*kind, id)).collect(),
            value: (),
        });
    }
    registry.freeze_usable()
}

fn keys(catalog: &Catalog<()>) -> Vec<String> {
    catalog.iter().map(|d| d.key.to_string()).collect()
}

fn texts(problems: &[Problem]) -> Vec<String> {
    problems.iter().map(ToString::to_string).collect()
}

#[test]
fn everything_that_ships_is_usable() {
    let (catalog, problems) = load(Tables::GENERATED);
    assert_eq!(texts(&problems), [""; 0]);
    assert_eq!(catalog.len(), Tables::GENERATED.declarations().len());
    let keys = keys(&catalog);
    for key in [
        "block underforge:light",
        "item underforge:light",
        "item underforge:nap",
    ] {
        assert!(keys.iter().any(|k| k == key), "{key} is not in {keys:?}");
    }
}

#[test]
fn valid_tables_of_every_kind() {
    let (catalog, problems) = load(Tables {
        blocks: &[
            REED_BLOCK,
            Block {
                id: "underforge:bench",
                item: true,
            },
        ],
        items: &["underforge:fibre", "underforge:glove", "underforge:wedge"],
        machines: &[Machine {
            id: "underforge:bench",
            in_room: false,
            slots: None,
            energy: None,
            sides: Sides {
                front: Side::None,
                back: Side::None,
                left: Side::None,
                right: Side::None,
                top: Side::None,
                bottom: Side::None,
            },
            behaviour: None,
        }],
        sources: &[REED],
        tools: &[WEDGE],
        power: &[Power {
            id: "underforge:reed",
            medium: Medium::Power,
            work: PowerWork::Hold { capacity: 1 },
        }],
    });
    assert_eq!(texts(&problems), [""; 0]);
    let expected = [
        "block underforge:bench",
        "block underforge:reed",
        "item underforge:bench",
        "item underforge:fibre",
        "item underforge:glove",
        "item underforge:wedge",
        "machine underforge:bench",
        "power underforge:reed",
        "source underforge:reed",
        "tool underforge:wedge",
    ];
    assert_eq!(keys(&catalog), expected);
}

#[test]
fn missing_references_name_the_file_and_leave_out_only_their_user() {
    let (catalog, problems) = load(Tables {
        blocks: &[REED_BLOCK],
        items: &["underforge:fibre"],
        sources: &[REED],
        tools: &[WEDGE],
        ..NONE
    });
    let expected = [
        "source underforge:reed from content (definitions/source/reed.json) needs item underforge:glove, which nothing defines",
        "tool underforge:wedge from content (definitions/tool/wedge.json) needs item underforge:wedge, which nothing defines",
    ];
    assert_eq!(texts(&problems), expected);
    assert_eq!(
        keys(&catalog),
        ["block underforge:reed", "item underforge:fibre"]
    );
}

#[test]
fn a_duplicate_names_both_files_and_neither_is_used() {
    let (catalog, problems) = load(Tables {
        blocks: &[Block {
            id: "underforge:wedge",
            item: true,
        }],
        items: &["underforge:wedge", "underforge:nap"],
        tools: &[WEDGE],
        ..NONE
    });
    let expected = [
        "item underforge:wedge is defined by both content (data/underforge/horizon/block/wedge.json) and content (data/underforge/horizon/item/wedge.json)",
        "tool underforge:wedge from content (definitions/tool/wedge.json) needs item underforge:wedge, which nothing defines",
    ];
    assert_eq!(texts(&problems), expected);
    assert_eq!(
        keys(&catalog),
        ["block underforge:wedge", "item underforge:nap"]
    );
}

/// The rounding section of docs/api/content-format.md.
#[test]
fn a_large_site_keeps_its_progress() {
    let slow = Source {
        period: 1_728_000,
        ..REED
    };
    let old = slow.period_at(10_000, false, 1).unwrap();
    let new = slow.period_at(10_001, false, 1).unwrap();
    assert_eq!((old, new), (17_280_000_000, 17_281_728_000));
    assert_eq!(carry_progress(old - 1, old, new), Some(17_281_727_998));
}

#[test]
fn periods_follow_the_site_and_the_rock() {
    let source = Source {
        period: 600,
        loud_period: Fraction { num: 1, den: 2 },
        ..REED
    };
    let at = |mounts, loud| source.period_at(mounts, loud, 2).unwrap();
    assert_eq!([at(0, false), at(2, false), at(3, false)], [600, 600, 900]);
    assert_eq!([at(1, true), at(3, true)], [300, 450]);
    assert_eq!(source.period_at(1, false, 0), None);
    assert_eq!(carry_progress(599, 600, 300), Some(299));
    assert_eq!(carry_progress(1, 0, 300), None);
    assert_eq!(carry_progress(u64::MAX, 1, 2), None);
}
