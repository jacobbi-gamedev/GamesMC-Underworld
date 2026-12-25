//! Underforge's native entry point. Staging supplies the ModCore sources.
#![deny(unsafe_code)]

pub mod content;
pub mod modcore;
pub mod questbook_server;
pub mod questbook_ui;
pub mod quests;

use mod_api::{Hooks, Registrar, RegistrationContext, ServerHost, ServerStartedEvent};
use mod_api::{ClientHost, ClientTickPreEvent, Flow, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent};
use modcore::{Catalog, Definition, Id, Key, Name, Origin, Registry};

#[derive(Default)]
struct Underforge;

#[mod_api::horizon_mod]
impl Hooks for Underforge {
    fn register(&self, registrar: &mut dyn Registrar, context: &RegistrationContext) {
        questbook_server::register(registrar);
        questbook_ui::register(registrar);
        match smoke_catalog() {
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

    fn screen_mouse_button_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        questbook_ui::screen_mouse_button_pressed_pre(host, event)
    }

    fn screen_key_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        questbook_ui::screen_key_pressed_pre(host, event)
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
