//! Underforge's native entry point. Staging supplies the ModCore and content sources.
#![deny(unsafe_code)]

pub mod bays;
pub mod content;
pub mod expansion;
pub mod gather;
pub mod machine_ui;
pub mod machinery;
pub mod machines;
pub mod modcore;
pub mod networks;
pub mod power;
pub mod questbook_server;
pub mod questbook_ui;
pub mod quests;
mod start;
pub mod terrain;
pub mod work;

use bays::Bays;
use content::{
    definitions::Medium,
    generated::{FINGERPRINT, RULES},
    loader::{Kind, Tables},
};
use gather::Gather;
use machinery::{BEHAVIOURS, Machinery};
use mod_api::{
    BreakBlockEvent, ChunkLoadEvent, ChunkUnloadEvent, ClientHost, ClientTickPreEvent,
    CreateSpawnPositionEvent, DatapackSyncEvent, EntityPlaceEvent, ExplosionDetonateEvent, Flow,
    Hooks, HostSide, LevelTickPreEvent, LevelUnloadEvent, MenuClickedEvent, MenuClosedEvent,
    PlayerBreakSpeedEvent, PlayerLoadFromFileEvent, PlayerLoggedOutEvent,
    PlayerRespawnPositionEvent, PlayerSpawnLocationEvent, RegisterCommandsEvent, Registrar,
    RegistrationContext, RightClickBlockEvent, RightClickItemEvent, RunModCommandEvent,
    ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent, ServerHost,
    ServerStartedEvent, ServerStoppedEvent, ServerTickEvent, ServerTickPhase, TagsUpdatedEvent,
};
use modcore::{Catalog, Definition, Id, IdError, Key, Name, Origin, Problem, Registry};
use power::Lines;
use start::Arrivals;
use std::sync::{Arc, OnceLock};
use work::Work;

/// Everything that `mods/underforge/` defines and that can be used.
#[derive(Default)]
struct Underforge {
    catalog: OnceLock<Catalog<()>>,
    chain: OnceLock<(Arc<Gather>, Arc<Work>)>,
    lines: OnceLock<Vec<Arc<Lines>>>,
    machines: OnceLock<Arc<Machinery>>,
    bays: OnceLock<Bays>,
    arrivals: OnceLock<Arrivals>,
}

// The SDK gives native mods no `log` crate; standard error reaches the game's output.
#[mod_api::horizon_mod]
impl Hooks for Underforge {
    fn register(&self, r: &mut dyn Registrar, context: &RegistrationContext) {
        start::register(r);
        let _ = self.arrivals.set(Arrivals::register(r));
        questbook_server::register(r);
        questbook_ui::register(r);
        match load(&[("content", Tables::GENERATED)]) {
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
                if let Some(rules) = RULES {
                    let tables = Tables::GENERATED;
                    let clicks: Arc<gather::Clicks> = Arc::default();
                    let hums: Arc<gather::Hums> = Arc::default();
                    let bays =
                        Bays::register(r, rules, tables, Arc::clone(&clicks), Arc::clone(&hums));
                    let _ = self.bays.set(bays);
                    let work = Work::register(r, tables, Arc::clone(&clicks));
                    match Gather::register(
                        r,
                        rules,
                        tables.sources,
                        tables.tools,
                        Arc::clone(&clicks),
                        hums,
                    ) {
                        Ok(gather) => {
                            let _ = self.chain.set((gather, work));
                        }
                        Err(error) => context.refuse(&format!("Underforge sources: {error}")),
                    }
                    let networks = [Medium::Power, Medium::Dew, Medium::Brine]
                        .into_iter()
                        .map(|medium| Lines::register(r, rules, tables.power, medium))
                        .collect::<Result<Vec<_>, _>>();
                    match networks {
                        Ok(lines) => {
                            // The power grid is always first. Machines must never draw from a fluid grid.
                            let power = Arc::clone(&lines[0]);
                            match Machinery::register(r, tables, BEHAVIOURS, power, clicks) {
                                Ok(machines) => {
                                    let _ = self.machines.set(machines);
                                }
                                Err(error) => {
                                    context.refuse(&format!("Underforge machines: {error}"))
                                }
                            }
                            let _ = self.lines.set(lines);
                        }
                        Err(error) => context.refuse(&format!("Underforge networks: {error}")),
                    }
                }
                let _ = self.catalog.set(catalog);
            }
            Err(error) => context.refuse(&format!("Underforge content failed: {error}")),
        }
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        let ServerTickPhase::ServerTickStart { .. } = event.phase else {
            return;
        };
        if let Some(arrivals) = self.arrivals.get() {
            arrivals.tick(host);
        }
        if let Some((gather, work)) = self.chain.get() {
            gather.tick(host);
            work.tick(host);
        }
    }

    fn chunk_load(&self, _: &mut dyn ServerHost, event: &mut ChunkLoadEvent<'_>) {
        for lines in self.lines.get().into_iter().flatten() {
            lines.chunk_load(event);
        }
    }

    fn chunk_unload(&self, _: &mut dyn ServerHost, event: &mut ChunkUnloadEvent<'_>) {
        for lines in self.lines.get().into_iter().flatten() {
            lines.chunk_unload(event);
        }
        if let Some(machines) = self.machines.get() {
            machines.chunk_unload(event);
        }
    }

    fn level_unload(&self, _: &mut dyn ServerHost, event: &mut LevelUnloadEvent<'_>) {
        for lines in self.lines.get().into_iter().flatten() {
            lines.level_unload(event);
        }
        if let Some(machines) = self.machines.get() {
            machines.level_unload(event);
        }
    }

    fn server_stopped(&self, _: &mut dyn ServerHost, _: &mut ServerStoppedEvent) {
        if let Some((gather, _)) = self.chain.get() {
            gather.server_stopped();
        }
        for lines in self.lines.get().into_iter().flatten() {
            lines.server_stopped();
        }
        if let Some(machines) = self.machines.get() {
            machines.server_stopped();
        }
    }

    fn register_commands(&self, _: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.push(Lines::command());
        event.commands.push(Machinery::command());
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        if let Some(lines) = self.lines.get().and_then(|lines| lines.first())
            && let Flow::Cancel = lines.run_command(host, event)
        {
            return Flow::Cancel;
        }
        match self.machines.get() {
            Some(machines) => machines.run_command(host, event),
            None => Flow::Continue,
        }
    }

    fn tags_updated(&self, _: HostSide<'_>, event: &mut TagsUpdatedEvent) {
        if let Some(machines) = self.machines.get() {
            machines.tags_updated(event.cause);
        }
    }

    /// Machine windows list the recipes of the server, which a data pack may have changed.
    fn datapack_sync(&self, _: &mut dyn ServerHost, event: &mut DatapackSyncEvent<'_>) {
        event.recipe_types.push(work::RECIPES.to_string());
    }

    fn level_tick_pre(&self, host: HostSide<'_>, _: &mut LevelTickPreEvent) {
        let HostSide::Server(host) = host else {
            return;
        };
        if let Some(bays) = self.bays.get() {
            bays.tick(host);
        }
        for lines in self.lines.get().into_iter().flatten() {
            lines.tick(host);
        }
        if let Some(machines) = self.machines.get() {
            machines.tick(host);
        }
    }

    fn right_click_block(&self, host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
        match (self.bays.get(), host) {
            (Some(bays), HostSide::Server(host)) => bays.use_block(host, event),
            _ => Flow::Continue,
        }
    }

    fn right_click_item(&self, host: HostSide<'_>, event: &mut RightClickItemEvent<'_>) -> Flow {
        match (self.chain.get(), host) {
            (Some((_, work)), HostSide::Server(host)) => work.use_item(host, event),
            _ => Flow::Continue,
        }
    }

    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
        if let Some((_, work)) = self.chain.get() {
            work.click(host, event);
        }
    }

    fn menu_closed(&self, _: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        if let Some((_, work)) = self.chain.get() {
            work.close(event.uuid, event.window);
        }
    }

    fn player_logged_out(&self, _: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        if let Some((gather, work)) = self.chain.get() {
            gather.forget(event.player);
            work.forget(event.player);
        }
        if let Some(bays) = self.bays.get() {
            bays.forget(event.player);
        }
    }

    fn player_break_speed(&self, host: HostSide<'_>, event: &mut PlayerBreakSpeedEvent) -> Flow {
        if let Some((gather, _)) = self.chain.get() {
            gather.break_speed(host, event);
        }
        Flow::Continue
    }

    fn server_started(&self, host: &mut dyn ServerHost, _: &mut ServerStartedEvent) {
        eprintln!("Underforge: server started");
        start::report_world(&*host);
        if let Some((_, work)) = self.chain.get() {
            work.prepare(host);
        }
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

    fn create_spawn_position(
        &self,
        host: &mut dyn ServerHost,
        event: &mut CreateSpawnPositionEvent<'_>,
    ) -> Flow {
        start::set_world_spawn(host, event)
    }

    fn player_load_from_file(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerLoadFromFileEvent<'_>,
    ) {
        if let Some(arrivals) = self.arrivals.get() {
            arrivals.player_joins(host, event.player);
        }
    }

    fn player_spawn_location(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerSpawnLocationEvent<'_>,
    ) {
        start::place_joining_player(host, event);
    }

    fn player_respawn_position(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerRespawnPositionEvent<'_>,
    ) {
        start::place_respawning_player(host, event);
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        if let Flow::Cancel = start::keep_from_breaking(host, event) {
            return Flow::Cancel;
        }
        let bays = self.bays.get().map(|bays| bays.break_block(host, event));
        match (bays, self.chain.get()) {
            (Some(Flow::Cancel), _) => Flow::Cancel,
            (_, Some((gather, _))) => gather.break_block(host, event),
            _ => Flow::Continue,
        }
    }

    fn entity_place(&self, host: &mut dyn ServerHost, event: &mut EntityPlaceEvent) -> Flow {
        start::keep_from_placing(host, event)
    }

    fn explosion_detonate(
        &self,
        host: &mut dyn ServerHost,
        event: &mut ExplosionDetonateEvent<'_>,
    ) {
        start::keep_from_exploding(host, event);
        if let Some(bays) = self.bays.get() {
            bays.keep_from_exploding(host, event);
        }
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

/// Registers what every feature declares in one pass, so that they are checked against each other.
fn load(features: &[(&str, Tables)]) -> Result<(Catalog<()>, Vec<Problem>), IdError> {
    let key = |kind: Kind, id: &str| -> Result<Key, IdError> {
        Ok(Key {
            kind: Name::new(kind.name())?,
            id: id.parse::<Id>()?,
        })
    };
    let mut registry = Registry::new(Name::new("underforge")?);
    for (feature, tables) in features {
        let feature = Name::new(*feature)?;
        for declaration in tables.declarations() {
            registry.declare(Definition {
                key: key(declaration.kind, declaration.id)?,
                origin: Origin {
                    feature: feature.clone(),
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
    }
    Ok(registry.freeze_usable())
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn items(items: &'static [&'static str]) -> Tables {
        Tables {
            blocks: &[],
            items,
            machines: &[],
            sources: &[],
            tools: &[],
            power: &[],
        }
    }

    const INDUSTRY: (&str, Tables) = ("industry", items(&["underforge:press"]));
    const MAGIC: (&str, Tables) = ("magic", items(&["underforge:focus"]));

    #[test]
    fn modules_share_one_catalog_in_key_order() {
        let (forward, problems) = load(&[INDUSTRY, MAGIC]).unwrap();
        let (reverse, _) = load(&[MAGIC, INDUSTRY]).unwrap();
        assert!(problems.is_empty());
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
        let conflict = ("magic", INDUSTRY.1);
        for features in [[INDUSTRY, conflict], [conflict, INDUSTRY]] {
            let (catalog, problems) = load(&features).unwrap();
            assert!(catalog.is_empty());
            let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
            assert_eq!(
                problems,
                [
                    "item underforge:press is defined by both industry (data/underforge/horizon/item/press.json) and magic (data/underforge/horizon/item/press.json)"
                ]
            );
        }
    }

    #[test]
    fn the_shipped_content_has_no_problems() {
        let (catalog, problems) = load(&[("content", Tables::GENERATED)]).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!catalog.is_empty());
    }
}
