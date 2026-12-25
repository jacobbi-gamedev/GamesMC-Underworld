//! The rules for recipes, on values. `tests/native/chain.rs` runs them on the shared JSON files.
use underforge_content::{
    loader::Tables,
    recipe::{Recipe, Station, Value},
};

fn text(value: &str) -> Value {
    Value::Text(value.into())
}

fn stack(id: &str, count: i64) -> Value {
    Value::Object(vec![
        ("id".into(), text(id)),
        ("count".into(), Value::Integer(count)),
    ])
}

fn wedge() -> Vec<(String, Value)> {
    vec![
        ("format".into(), Value::Integer(1)),
        ("station".into(), text("underforge:heel")),
        ("tier".into(), Value::Integer(0)),
        (
            "inputs".into(),
            Value::List(vec![stack("underforge:fibre", 3)]),
        ),
        ("result".into(), stack("underforge:wedge", 1)),
        ("time".into(), Value::Integer(80)),
    ]
}

fn with(field: &str, value: Value) -> Result<Recipe, String> {
    let mut fields = wedge();
    match fields.iter_mut().find(|(name, _)| name == field) {
        Some(found) => found.1 = value,
        None => fields.push((field.into(), value)),
    }
    Recipe::read(&Value::Object(fields), &Tables::GENERATED)
}

#[test]
fn a_good_recipe_is_read() {
    let recipe = with("tier", Value::Integer(0)).unwrap();
    assert_eq!(recipe.station, Station::At("underforge:heel".into()));
    assert_eq!((recipe.inputs[0].count, recipe.time), (3, 80));
    assert_eq!(recipe.check_stacks(|_| Some(64)), Ok(()));
    let error = recipe.check_stacks(|_| Some(2)).unwrap_err();
    assert_eq!(error, "3 is more than a stack of underforge:fibre, 2");
    assert!(recipe.check_stacks(|_| None).is_err());
}

#[test]
fn bad_fields_are_named() {
    let fibre = || stack("underforge:fibre", 1);
    for (field, value, message) in [
        (
            "format",
            Value::Integer(2),
            "format: 2 is not supported; the supported format is 1",
        ),
        ("format", Value::Other, "format: not an integer"),
        ("extra", Value::Integer(1), "extra: unknown field"),
        ("tier", Value::Integer(4), "tier: 4 is not between 0 and 3"),
        ("time", Value::Other, "time: not an integer"),
        (
            "station",
            text("underforge:press"),
            "station: no machine or tool underforge:press",
        ),
        ("inputs", fibre(), "inputs: not a list"),
        (
            "inputs",
            Value::List(vec![]),
            "inputs: 0 entries, not between 1 and 9",
        ),
        (
            "inputs",
            Value::List(vec![fibre(), fibre()]),
            "inputs[1].id: underforge:fibre is listed twice",
        ),
        (
            "result",
            stack("underforge:heel", 1),
            "result.id: no item underforge:heel",
        ),
        (
            "result",
            stack("underforge:wedge", 100),
            "result.count: 100 is not between 1 and 99",
        ),
        (
            "station",
            text("anchor"),
            "result: the anchor builds one block that has no item",
        ),
    ] {
        assert_eq!(with(field, value), Err(message.into()));
    }
    let mut short = wedge();
    short.pop();
    let read = Recipe::read(&Value::Object(short), &Tables::GENERATED);
    assert_eq!(read, Err("time: missing".into()));
}
