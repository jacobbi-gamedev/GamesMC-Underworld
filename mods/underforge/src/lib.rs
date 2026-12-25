//! Underforge's native entry point. Staging supplies the ModCore sources.
#![deny(unsafe_code)]

pub mod content;
pub mod modcore;

use mod_api::{Hooks, Registrar, RegistrationContext};
use modcore::{Catalog, Definition, Id, Key, Name, Origin, Registry};

#[derive(Default)]
struct Underforge;

#[mod_api::horizon_mod]
impl Hooks for Underforge {
    fn register(&self, _: &mut dyn Registrar, context: &RegistrationContext) {
        if let Err(error) = smoke_catalog() {
            context.refuse(&format!("Underforge registry failed: {error}"));
        }
    }
}

// Exercise the shared registry without installing placeholder items in a world.
fn smoke_catalog() -> Result<Catalog<()>, Box<dyn std::error::Error>> {
    let namespace = Name::new("underforge")?;
    let mut registry = Registry::new(namespace.clone());
    registry.declare(Definition {
        key: Key {
            kind: Name::new("feature")?,
            id: Id::new(namespace.as_str(), "modcore")?,
        },
        origin: Origin {
            feature: Name::new("modcore")?,
            source: "src/lib.rs".into(),
        },
        references: Vec::new(),
        value: (),
    });
    Ok(registry.freeze()?)
}
