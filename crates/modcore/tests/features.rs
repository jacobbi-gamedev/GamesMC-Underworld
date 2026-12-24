//! Two features sharing one registry, through the public interface only.
use underforge_modcore::{Catalog, Definition, Id, Key, Name, Origin, Problems, Registry};

type Declare = fn(&mut Registry<u32>);

fn key(kind: &str, id: &str) -> Key {
    Key {
        kind: Name::new(kind).unwrap(),
        id: id.parse::<Id>().unwrap(),
    }
}

fn declare(
    registry: &mut Registry<u32>,
    feature: &str,
    key: Key,
    references: Vec<Key>,
    value: u32,
) {
    registry.declare(Definition {
        key,
        origin: Origin {
            feature: Name::new(feature).unwrap(),
            source: format!("{feature}.rs"),
        },
        references,
        value,
    });
}

fn gathering(registry: &mut Registry<u32>) {
    let screen = key("block", "underforge:screen");
    let slate = key("block", "minecraft:deepslate");
    declare(registry, "gathering", screen, vec![slate], 30);
    declare(
        registry,
        "gathering",
        key("item", "underforge:grit"),
        vec![],
        0,
    );
}

fn crafting(registry: &mut Registry<u32>) {
    let grit = key("item", "underforge:grit");
    declare(
        registry,
        "crafting",
        key("item", "underforge:screen"),
        vec![grit],
        6,
    );
}

fn freeze(features: &[Declare]) -> Result<Catalog<u32>, Problems> {
    let mut registry = Registry::new(Name::new("underforge").unwrap());
    for feature in features {
        feature(&mut registry);
    }
    registry.freeze()
}

#[test]
fn feature_order_does_not_change_the_catalog() {
    let list = |features: &[Declare]| -> Vec<_> {
        let catalog = freeze(features).unwrap();
        catalog.iter().cloned().collect()
    };
    let definitions = list(&[gathering, crafting]);
    assert_eq!(definitions, list(&[crafting, gathering]));
    let keys: Vec<_> = definitions.iter().map(|d| d.key.to_string()).collect();
    assert_eq!(
        keys,
        [
            "block underforge:screen",
            "item underforge:grit",
            "item underforge:screen"
        ]
    );
}

#[test]
fn the_catalog_finds_definitions_and_lists_what_the_host_must_provide() {
    let catalog = freeze(&[gathering, crafting]).unwrap();
    let screen = key("block", "underforge:screen");
    assert_eq!(catalog.get(&screen).unwrap().value, 30);
    assert!(catalog.get(&key("block", "underforge:grit")).is_none());
    let external: Vec<_> = catalog
        .external_references()
        .map(|(definition, target)| (definition.key.clone(), target.clone()))
        .collect();
    assert_eq!(external, [(screen, key("block", "minecraft:deepslate"))]);
}

#[test]
fn conflicts_between_features_name_both_origins() {
    let rival: Declare = |registry| {
        declare(registry, "rival", key("item", "underforge:grit"), vec![], 1);
    };
    assert_eq!(
        freeze(&[rival, gathering]).unwrap_err().to_string(),
        "item underforge:grit is defined by both gathering (gathering.rs) and rival (rival.rs)"
    );
}

#[test]
fn a_missing_feature_leaves_an_unresolved_reference() {
    assert_eq!(
        freeze(&[crafting]).unwrap_err().to_string(),
        "item underforge:screen from crafting (crafting.rs) needs item underforge:grit, which nothing defines"
    );
}
