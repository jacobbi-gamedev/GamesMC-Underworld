//! Underforge's native entry point. Staging supplies the ModCore and content sources.
#![deny(unsafe_code)]

pub mod content;
pub mod modcore;

use content::{
    generated::FINGERPRINT,
    loader::{Kind, Tables},
};
use mod_api::{Hooks, Registrar, RegistrationContext, ServerHost, ServerStartedEvent};
use modcore::{Catalog, Definition, Id, IdError, Key, Name, Origin, Problem, Registry};
use std::sync::OnceLock;

/// Everything that `mods/underforge/` defines and that can be used.
#[derive(Default)]
struct Underforge {
    catalog: OnceLock<Catalog<()>>,
}

// The SDK gives native mods no `log` crate; standard error reaches the game's output.
#[mod_api::horizon_mod]
impl Hooks for Underforge {
    fn register(&self, _: &mut dyn Registrar, context: &RegistrationContext) {
        match load(Tables::GENERATED) {
            Ok((catalog, problems)) => {
                for problem in problems {
                    let text = problem.to_string();
                    eprintln!("Underforge: content skipped: {text}");
                    context.warn("underforge.warn.skipped", &[&text]);
                }
                eprintln!(
                    "Underforge: loaded {} definition(s), content {FINGERPRINT}",
                    catalog.len()
                );
                let _ = self.catalog.set(catalog);
            }
            Err(error) => context.refuse(&format!("Underforge content failed: {error}")),
        }
    }

    fn server_started(&self, host: &mut dyn ServerHost, _: &mut ServerStartedEvent) {
        eprintln!("Underforge: server started");
        // The game reads block and item files itself and drops them all if one is bad.
        let Some(catalog) = self.catalog.get() else {
            return;
        };
        for kind in [Kind::Block, Kind::Item] {
            let registry = format!("minecraft:{}", kind.name());
            let (found, missing): (Vec<_>, Vec<_>) = catalog
                .iter()
                .filter(|definition| definition.key.kind.as_str() == kind.name())
                .map(|definition| definition.key.id.to_string())
                .partition(|id| host.registry_entry(&registry, id).is_some());
            eprintln!("Underforge: {registry} has {}", found.join(", "));
            if !missing.is_empty() {
                eprintln!("Underforge: {registry} lacks {}", missing.join(", "));
            }
        }
    }
}

fn load(tables: Tables) -> Result<(Catalog<()>, Vec<Problem>), IdError> {
    let key = |kind: Kind, id: &str| -> Result<Key, IdError> {
        Ok(Key {
            kind: Name::new(kind.name())?,
            id: id.parse::<Id>()?,
        })
    };
    let mut registry = Registry::new(Name::new("underforge")?);
    for declaration in tables.declarations() {
        registry.declare(Definition {
            key: key(declaration.kind, declaration.id)?,
            origin: Origin {
                feature: Name::new("content")?,
                source: declaration.file,
            },
            references: declaration
                .needs
                .iter()
                .map(|(kind, id)| key(*kind, id))
                .collect::<Result<_, _>>()?,
            value: (),
        });
    }
    Ok(registry.freeze_usable())
}
