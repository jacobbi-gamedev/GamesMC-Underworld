//! One registration pass for all features.
use super::id::{Id, Name};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

/// What a definition is known by. A block and an item may share an [`Id`], so the kind is part of
/// the key.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Key {
    pub kind: Name,
    pub id: Id,
}

/// Where a definition was written, for error messages.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Origin {
    pub feature: Name,
    /// A module or data file, with the field if that helps.
    pub source: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Definition<T> {
    pub key: Key,
    pub origin: Origin,
    /// Other definitions this one needs.
    pub references: Vec<Key>,
    pub value: T,
}

/// Collects definitions. Declaration order never affects the result.
#[derive(Debug)]
pub struct Registry<T> {
    namespace: Name,
    definitions: Vec<Definition<T>>,
}

/// The checked definitions, ordered by key. It cannot be changed.
#[derive(Debug)]
pub struct Catalog<T> {
    namespace: Name,
    definitions: BTreeMap<Key, Definition<T>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Problem {
    /// The definition is outside the namespace this registry owns.
    ForeignNamespace { key: Key, origin: Origin },
    /// Two definitions use the same key.
    Duplicate {
        key: Key,
        first: Origin,
        second: Origin,
    },
    /// Nothing in the owned namespace defines `target`.
    Unresolved {
        key: Key,
        origin: Origin,
        target: Key,
    },
}

/// Everything wrong with a registry, in a stable order and never empty.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Problems(Vec<Problem>);

impl<T> Registry<T> {
    /// `namespace` is the only one in which definitions may be declared.
    pub fn new(namespace: Name) -> Self {
        Self {
            namespace,
            definitions: Vec::new(),
        }
    }

    /// Nothing is checked until [`Registry::freeze`], so features may refer to each other freely.
    pub fn declare(&mut self, definition: Definition<T>) {
        self.definitions.push(definition);
    }

    /// Check all definitions together and report every problem at once.
    pub fn freeze(self) -> Result<Catalog<T>, Problems> {
        let Self {
            namespace,
            mut definitions,
        } = self;
        definitions.sort_by(|a, b| (&a.key, &a.origin).cmp(&(&b.key, &b.origin)));

        let mut problems = Vec::new();
        let mut accepted = BTreeMap::<Key, Definition<T>>::new();
        let mut references = Vec::new();
        for mut definition in definitions {
            let (key, origin) = (&definition.key, &definition.origin);
            definition.references.sort();
            definition.references.dedup();
            for target in &definition.references {
                if target.id.namespace() == namespace.as_str() {
                    references.push((key.clone(), origin.clone(), target.clone()));
                }
            }
            if key.id.namespace() != namespace.as_str() {
                problems.push(Problem::ForeignNamespace {
                    key: key.clone(),
                    origin: origin.clone(),
                });
            } else if let Some(first) = accepted.get(key) {
                problems.push(Problem::Duplicate {
                    key: key.clone(),
                    first: first.origin.clone(),
                    second: origin.clone(),
                });
            } else {
                accepted.insert(key.clone(), definition);
            }
        }
        for (key, origin, target) in references {
            if !accepted.contains_key(&target) {
                problems.push(Problem::Unresolved {
                    key,
                    origin,
                    target,
                });
            }
        }
        if problems.is_empty() {
            Ok(Catalog {
                namespace,
                definitions: accepted,
            })
        } else {
            Err(Problems(problems))
        }
    }

    /// Keep what can be used and report the rest. A foreign definition is left out, a key that is
    /// defined twice is left out altogether, and so is whatever refers to something left out.
    pub fn freeze_usable(self) -> (Catalog<T>, Vec<Problem>) {
        let Self {
            namespace,
            mut definitions,
        } = self;
        definitions.sort_by(|a, b| (&a.key, &a.origin).cmp(&(&b.key, &b.origin)));

        let mut problems = Vec::new();
        let mut usable = BTreeMap::<Key, Definition<T>>::new();
        let mut twice = BTreeSet::new();
        for mut definition in definitions {
            let (key, origin) = (&definition.key, &definition.origin);
            if key.id.namespace() != namespace.as_str() {
                problems.push(Problem::ForeignNamespace {
                    key: key.clone(),
                    origin: origin.clone(),
                });
            } else if let Some(first) = usable.get(key) {
                problems.push(Problem::Duplicate {
                    key: key.clone(),
                    first: first.origin.clone(),
                    second: origin.clone(),
                });
                twice.insert(key.clone());
            } else {
                definition.references.sort();
                definition.references.dedup();
                usable.insert(key.clone(), definition);
            }
        }
        usable.retain(|key, _| !twice.contains(key));

        // Leaving one out can break another, so repeat until nothing changes.
        loop {
            let mut broken = Vec::new();
            for (key, definition) in &usable {
                let missing = definition.references.iter().filter(|target| {
                    target.id.namespace() == namespace.as_str() && !usable.contains_key(target)
                });
                for target in missing {
                    broken.push(Problem::Unresolved {
                        key: key.clone(),
                        origin: definition.origin.clone(),
                        target: target.clone(),
                    });
                }
            }
            if broken.is_empty() {
                break;
            }
            for problem in &broken {
                if let Problem::Unresolved { key, .. } = problem {
                    usable.remove(key);
                }
            }
            problems.append(&mut broken);
        }
        let catalog = Catalog {
            namespace,
            definitions: usable,
        };
        (catalog, problems)
    }
}

impl<T> Catalog<T> {
    pub fn get(&self, key: &Key) -> Option<&Definition<T>> {
        self.definitions.get(key)
    }

    /// All definitions, ordered by kind and then by identifier.
    pub fn iter(&self) -> impl Iterator<Item = &Definition<T>> {
        self.definitions.values()
    }

    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }

    /// References to other namespaces, such as the game's own blocks, each with the definition that
    /// needs it. ModCore cannot check these: the caller must look them up in the host.
    pub fn external_references(&self) -> impl Iterator<Item = (&Definition<T>, &Key)> {
        self.iter().flat_map(|definition| {
            definition
                .references
                .iter()
                .filter(|target| target.id.namespace() != self.namespace.as_str())
                .map(move |target| (definition, target))
        })
    }
}

impl Problems {
    pub fn as_slice(&self) -> &[Problem] {
        &self.0
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.kind, self.id)
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.feature, self.source)
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ForeignNamespace { key, origin } => {
                write!(f, "{key} from {origin} is outside our namespace")
            }
            Self::Duplicate { key, first, second } => {
                write!(f, "{key} is defined by both {first} and {second}")
            }
            Self::Unresolved {
                key,
                origin,
                target,
            } => write!(
                f,
                "{key} from {origin} needs {target}, which nothing defines"
            ),
        }
    }
}

impl fmt::Display for Problems {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (n, problem) in self.0.iter().enumerate() {
            if n > 0 {
                f.write_str("\n")?;
            }
            write!(f, "{problem}")?;
        }
        Ok(())
    }
}

impl Error for Problems {}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(kind: &str, id: &str) -> Key {
        Key {
            kind: Name::new(kind).unwrap(),
            id: id.parse().unwrap(),
        }
    }

    fn origin(source: &str) -> Origin {
        Origin {
            feature: Name::new("test").unwrap(),
            source: source.into(),
        }
    }

    fn definition(id: &str, source: &str, references: &[&str]) -> Definition<()> {
        Definition {
            key: key("item", id),
            origin: origin(source),
            references: references.iter().map(|id| key("item", id)).collect(),
            value: (),
        }
    }

    fn freeze(definitions: Vec<Definition<()>>) -> Result<Catalog<()>, Problems> {
        let mut registry = Registry::new(Name::new("uf").unwrap());
        for definition in definitions {
            registry.declare(definition);
        }
        registry.freeze()
    }

    #[test]
    fn every_problem_is_reported_in_the_same_order() {
        let definitions = vec![
            definition("uf:a", "2", &["uf:gone", "uf:gone"]),
            definition("uf:a", "1", &[]),
            definition("uf:a", "3", &[]),
            definition("other:b", "4", &["uf:a"]),
        ];
        let expected = [
            Problem::ForeignNamespace {
                key: key("item", "other:b"),
                origin: origin("4"),
            },
            Problem::Duplicate {
                key: key("item", "uf:a"),
                first: origin("1"),
                second: origin("2"),
            },
            Problem::Duplicate {
                key: key("item", "uf:a"),
                first: origin("1"),
                second: origin("3"),
            },
            Problem::Unresolved {
                key: key("item", "uf:a"),
                origin: origin("2"),
                target: key("item", "uf:gone"),
            },
        ];
        let reversed = definitions.iter().rev().cloned().collect();
        assert_eq!(freeze(definitions).unwrap_err().as_slice(), expected);
        assert_eq!(freeze(reversed).unwrap_err().as_slice(), expected);
    }

    #[test]
    fn usable_definitions_survive_the_problems_of_others() {
        let mut registry = Registry::new(Name::new("uf").unwrap());
        for definition in [
            definition("uf:good", "1", &["uf:fine", "minecraft:stone"]),
            definition("uf:fine", "2", &["uf:good"]),
            definition("uf:twice", "4", &[]),
            definition("uf:twice", "3", &[]),
            definition("uf:needs_twice", "5", &["uf:twice", "uf:good"]),
            definition("uf:a_last", "6", &["uf:needs_twice"]),
            definition("other:b", "7", &[]),
        ] {
            registry.declare(definition);
        }
        let (catalog, problems) = registry.freeze_usable();
        let left: Vec<_> = catalog.iter().map(|d| d.key.to_string()).collect();
        assert_eq!(left, ["item uf:fine", "item uf:good"]);
        let expected = [
            "item other:b from test (7) is outside our namespace",
            "item uf:twice is defined by both test (3) and test (4)",
            "item uf:needs_twice from test (5) needs item uf:twice, which nothing defines",
            "item uf:a_last from test (6) needs item uf:needs_twice, which nothing defines",
        ];
        let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
        assert_eq!(problems, expected);
    }

    #[test]
    fn a_reference_must_match_the_kind() {
        let mut block_only = definition("uf:a", "1", &[]);
        block_only.key.kind = Name::new("block").unwrap();
        let problems = freeze(vec![block_only, definition("uf:b", "2", &["uf:a"])]).unwrap_err();
        assert!(matches!(problems.as_slice(), [Problem::Unresolved { .. }]));
    }

    #[test]
    fn definitions_may_refer_to_themselves_and_each_other() {
        let catalog = freeze(vec![
            definition("uf:a", "1", &["uf:b"]),
            definition("uf:b", "2", &["uf:a", "uf:b"]),
        ])
        .unwrap();
        assert_eq!(catalog.len(), 2);
        assert_eq!(catalog.external_references().count(), 0);
    }

    #[test]
    fn an_empty_registry_gives_an_empty_catalog() {
        assert!(freeze(vec![]).unwrap().is_empty());
    }
}
