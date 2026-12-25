//! Checks a recipe in the game. `scripts/content.py` checks the same rules in the repository, but
//! a server's data pack can bring files that it never saw. The rule numbers are in
//! `docs/api/content-format.md`. Both must agree on the files in `tests/content/recipes/`.
use super::loader::Tables;

pub const FORMAT: i64 = 1;

/// JSON, as far as recipes use it. The adapter converts into it, so this crate needs no parser.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Object(Vec<(String, Value)>),
    List(Vec<Value>),
    Text(String),
    Integer(i64),
    /// Anything that no recipe field allows, such as `2.0` or `null`.
    Other,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Station {
    Hand,
    /// Built in place by braced expansion, not made here.
    Anchor,
    /// A machine or tool.
    At(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Amount {
    pub id: String,
    pub count: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Recipe {
    pub station: Station,
    pub tier: u8,
    pub inputs: Vec<Amount>,
    pub result: Amount,
    /// Ticks of work.
    pub time: u32,
}

struct Fields<'a> {
    path: String,
    fields: &'a [(String, Value)],
}

impl<'a> Fields<'a> {
    fn of(value: &'a Value, path: &str, known: &[&str]) -> Result<Self, String> {
        let Value::Object(fields) = value else {
            return Err(format!("{path} is not an object"));
        };
        let made = Self {
            path: path.to_string(),
            fields,
        };
        match fields
            .iter()
            .find(|(name, _)| !known.contains(&name.as_str()))
        {
            Some((name, _)) => Err(format!("{}: unknown field", made.name(name))),
            None => Ok(made),
        }
    }

    fn name(&self, field: &str) -> String {
        match self.path.as_str() {
            "recipe" => field.to_string(),
            parent => format!("{parent}.{field}"),
        }
    }

    fn find(&self, field: &str) -> Option<&'a Value> {
        let found = self.fields.iter().find(|(name, _)| name == field);
        found.map(|(_, value)| value)
    }

    fn get(&self, field: &str) -> Result<&'a Value, String> {
        self.find(field)
            .ok_or_else(|| format!("{}: missing", self.name(field)))
    }

    fn text(&self, field: &str) -> Result<&'a str, String> {
        match self.get(field)? {
            Value::Text(text) => Ok(text),
            _ => Err(format!("{}: not an id", self.name(field))),
        }
    }

    fn integer(&self, field: &str, low: i64, high: i64) -> Result<u32, String> {
        match self.get(field)? {
            Value::Integer(n) if (low..=high).contains(n) => Ok(*n as u32),
            Value::Integer(n) => Err(format!(
                "{}: {n} is not between {low} and {high}",
                self.name(field)
            )),
            _ => Err(format!("{}: not an integer", self.name(field))),
        }
    }

    fn amount(value: &Value, path: &str) -> Result<Amount, String> {
        let fields = Fields::of(value, path, &["id", "count"])?;
        let count = match fields.find("count") {
            Some(_) => fields.integer("count", 1, 99)?,
            None => 1,
        };
        let id = fields.text("id")?.to_string();
        Ok(Amount { id, count })
    }
}

impl Recipe {
    /// Rules V2, V3, V6 and V9. An id that is in no table is refused, which covers V4.
    pub fn read(value: &Value, tables: &Tables) -> Result<Self, String> {
        let known = [
            "type", "format", "station", "tier", "inputs", "result", "time",
        ];
        let fields = Fields::of(value, "recipe", &known)?;
        match fields.get("format")? {
            Value::Integer(FORMAT) => {}
            Value::Integer(n) => {
                return Err(format!(
                    "format: {n} is not supported; the supported format is {FORMAT}"
                ));
            }
            _ => return Err("format: not an integer".into()),
        }
        let station = match fields.text("station")? {
            "hand" => Station::Hand,
            "anchor" => Station::Anchor,
            id if tables.machines.iter().any(|machine| machine.id == id)
                || tables.tools.iter().any(|tool| tool.id == id) =>
            {
                Station::At(id.to_string())
            }
            id => return Err(format!("station: no machine or tool {id}")),
        };
        let Value::List(list) = fields.get("inputs")? else {
            return Err("inputs: not a list".into());
        };
        if !(1..=9).contains(&list.len()) {
            return Err(format!(
                "inputs: {} entries, not between 1 and 9",
                list.len()
            ));
        }
        let mut inputs: Vec<Amount> = Vec::new();
        for (i, entry) in list.iter().enumerate() {
            let amount = Fields::amount(entry, &format!("inputs[{i}]"))?;
            if !tables.has_item(&amount.id) {
                return Err(format!("inputs[{i}].id: no item {}", amount.id));
            }
            if inputs.iter().any(|other| other.id == amount.id) {
                return Err(format!("inputs[{i}].id: {} is listed twice", amount.id));
            }
            inputs.push(amount);
        }
        let result = Fields::amount(fields.get("result")?, "result")?;
        if station == Station::Anchor {
            let bare = |id: &str| tables.blocks.iter().any(|b| b.id == id && !b.item);
            if !bare(&result.id) || result.count != 1 {
                return Err("result: the anchor builds one block that has no item".into());
            }
        } else if !tables.has_item(&result.id) {
            return Err(format!("result.id: no item {}", result.id));
        }
        Ok(Self {
            station,
            tier: fields.integer("tier", 0, 3)? as u8,
            inputs,
            result,
            time: fields.integer("time", 1, 72000)?,
        })
    }

    /// Rule V8, which needs the game: no count above the item's stack size.
    pub fn check_stacks(&self, size: impl Fn(&str) -> Option<u32>) -> Result<(), String> {
        for Amount { id, count } in self.inputs.iter().chain([&self.result]) {
            match size(id) {
                None => return Err(format!("the game has no item {id}")),
                Some(size) if *count > size => {
                    return Err(format!("{count} is more than a stack of {id}, {size}"));
                }
                Some(_) => {}
            }
        }
        Ok(())
    }
}
