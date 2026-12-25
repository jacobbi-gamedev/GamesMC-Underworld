//! Underforge's native entry point. Staging supplies the ModCore sources.
#![deny(unsafe_code)]

pub mod content;
pub mod modcore;
pub mod questbook_server;
pub mod questbook_ui;
pub mod quests;

use mod_api::{
    ClientHost, ClientTickPreEvent, Flow, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent,
};
use mod_api::{Hooks, Registrar, RegistrationContext, ServerHost, ServerStartedEvent};
use modcore::{Catalog, Definition, Id, Key, Name, Origin, Registry};

#[derive(Default)]
struct Underforge;

#[mod_api::horizon_mod]
impl Hooks for Underforge {
    fn register(&self, registrar: &mut dyn Registrar, context: &RegistrationContext) {
        questbook_server::register(registrar);
        questbook_ui::register(registrar);
        match smoke_catalog(&[Feature {
            id: "modcore",
            module: "modcore",
            source: "src/lib.rs",
        }]) {
            // The SDK gives native mods no `log` crate; standard error reaches the game's output.
            Ok(catalog) => eprintln!(
                "Underforge: ModCore registered {} definition(s)",
                catalog.len()
            ),
            Err(error) => context.refuse(&format!("Underforge registry failed: {error}")),
        }
    }

    fn server_started(&self, _: &mut dyn ServerHost, _: &mut ServerStartedEvent) {
        eprintln!("Underforge: server started");
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
        questbook_ui::client_tick_pre(host);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        questbook_ui::screen_render_post(host, event);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        questbook_ui::screen_mouse_button_pressed_pre(host, event)
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        questbook_ui::screen_key_pressed_pre(host, event)
    }
}

#[derive(Clone, Copy)]
struct Feature {
    id: &'static str,
    module: &'static str,
    source: &'static str,
}

// Exercise the shared registry without installing placeholder items in a world.
fn smoke_catalog(features: &[Feature]) -> Result<Catalog<()>, Box<dyn std::error::Error>> {
    let namespace = Name::new("underforge")?;
    let mut registry = Registry::new(namespace.clone());
    for feature in features {
        registry.declare(Definition {
            key: Key {
                kind: Name::new("feature")?,
                id: Id::new(namespace.as_str(), feature.id)?,
            },
            origin: Origin {
                feature: Name::new(feature.module)?,
                source: feature.source.into(),
            },
            references: Vec::new(),
            value: (),
        });
    }
    Ok(registry.freeze()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDUSTRY: Feature = Feature {
        id: "press",
        module: "industry",
        source: "industry.rs",
    };
    const MAGIC: Feature = Feature {
        id: "focus",
        module: "magic",
        source: "magic.rs",
    };

    #[test]
    fn modules_share_one_catalog_in_key_order() {
        let forward = smoke_catalog(&[INDUSTRY, MAGIC]).unwrap();
        let reverse = smoke_catalog(&[MAGIC, INDUSTRY]).unwrap();
        assert!(forward.iter().eq(reverse.iter()));
        let entries: Vec<_> = forward
            .iter()
            .map(|entry| (entry.key.id.to_string(), entry.origin.feature.as_str()))
            .collect();
        assert_eq!(
            entries,
            [
                ("underforge:focus".to_string(), "magic"),
                ("underforge:press".to_string(), "industry"),
            ]
        );
    }

    #[test]
    fn duplicate_across_modules_reports_both_origins_in_either_order() {
        let conflict = Feature {
            id: INDUSTRY.id,
            ..MAGIC
        };
        for features in [[INDUSTRY, conflict], [conflict, INDUSTRY]] {
            let error = smoke_catalog(&features).unwrap_err();
            assert_eq!(
                error.to_string(),
                "feature underforge:press is defined by both industry (industry.rs) and magic (magic.rs)"
            );
        }
    }
}
