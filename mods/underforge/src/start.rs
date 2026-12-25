//! Puts the start area of `terrain` into the game: the generator, arrivals and the protected blocks.
//! Every hook leaves a world alone unless its Overworld uses our generator.
use super::terrain::{self, Cell, Terrain};
use mod_api::{
    BlockKey, BlockPos, BreakBlockEvent, ChunkAccess, ChunkGenerator, Compound,
    CreateSpawnPositionEvent, EntityPlaceEvent, ExplosionDetonateEvent, Flow, Host, LevelDimension,
    Placement, PlayerRespawnPositionEvent, PlayerSpawnLocationEvent, Registrar, ServerHost, Tag,
    TicketController,
};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub const OVERWORLD: &str = "minecraft:overworld";
const GENERATOR: &str = "underforge:underground";

struct Underground {
    light: BlockKey,
    footing: BlockKey,
    reed: BlockKey,
    heel: BlockKey,
    loose_leaf: BlockKey,
    bowed_leaf: BlockKey,
    folded_leaf: BlockKey,
    folded_band: BlockKey,
    seam: BlockKey,
    anchor: BlockKey,
}

impl ChunkGenerator for Underground {
    fn build_terrain(&self, chunk: &mut dyn ChunkAccess) {
        let light = chunk.state(self.light);
        let footing = chunk.state(self.footing);
        let reed = chunk.state(self.reed);
        let heel = chunk.state(self.heel);
        let loose_leaf = chunk.state(self.loose_leaf);
        let bowed_leaf = chunk.state(self.bowed_leaf);
        let folded_leaf = chunk.state(self.folded_leaf);
        let folded_band = chunk.state(self.folded_band);
        let seam = chunk.state(self.seam);
        let anchor = chunk.state(self.anchor);
        let (min_y, height) = (chunk.min_y(), chunk.height());
        let terrain = Terrain::new(chunk.seed(), min_y, height);
        let (west, north) = (chunk.pos().x * 16, chunk.pos().z * 16);
        for y in min_y..min_y + height {
            for z in north..north + 16 {
                for x in west..west + 16 {
                    let state = match terrain.cell([x, y, z]) {
                        Cell::Air => continue,
                        Cell::Light => light,
                        Cell::Footing => footing,
                        Cell::Reed => reed,
                        Cell::Heel => heel,
                        Cell::LooseLeaf => loose_leaf,
                        Cell::BowedLeaf => bowed_leaf,
                        Cell::FoldedLeaf => folded_leaf,
                        Cell::FoldedBand => folded_band,
                        Cell::Seam => seam,
                        Cell::Anchor => anchor,
                    };
                    chunk.set_block([x, y, z], state);
                }
            }
        }
    }
}

pub fn register(registrar: &mut dyn Registrar) {
    let generator = Underground {
        light: registrar.block_key("underforge:light"),
        footing: registrar.block_key("underforge:footing"),
        reed: registrar.block_key("underforge:reed"),
        heel: registrar.block_key("underforge:heel"),
        loose_leaf: registrar.block_key("underforge:loose_leaf"),
        bowed_leaf: registrar.block_key("underforge:bowed_leaf"),
        folded_leaf: registrar.block_key("underforge:folded_leaf"),
        folded_band: registrar.block_key("underforge:folded_band"),
        seam: registrar.block_key("underforge:seam"),
        anchor: registrar.block_key("underforge:anchor"),
    };
    registrar.register_chunk_generator("underground", generator);
}

/// Whether the Overworld of this world is ours.
pub fn is_ours(host: &dyn Host) -> bool {
    host.level(OVERWORLD)
        .and_then(|level| level.generator_type(host))
        .is_some_and(|id| id.to_string() == GENERATOR)
}

/// A mistyped `level-type` silently gives a normal world, so say which one this is.
pub fn report_world(host: &dyn Host) {
    if is_ours(host) {
        eprintln!("Underforge: the Overworld is underground");
    } else {
        eprintln!(
            "Underforge: WARNING: this world was not created with the world type {GENERATOR}, so it has no underground start"
        );
    }
}

pub fn set_world_spawn(host: &dyn Host, event: &mut CreateSpawnPositionEvent<'_>) -> Flow {
    if !is_ours(host) {
        return Flow::Continue;
    }
    *event.position = terrain::LANDING;
    Flow::Cancel
}

/// Feet in the middle of the landing.
fn landing() -> [f64; 3] {
    let [x, y, z] = terrain::LANDING.map(f64::from);
    [x + 0.5, y, z + 0.5]
}

/// The game searches for a free column around the world spawn, and finds any hole dug above the room
/// first. A player with a saved file is returning and keeps their place.
pub fn place_joining_player(host: &dyn ServerHost, event: &mut PlayerSpawnLocationEvent<'_>) {
    if *event.level == LevelDimension::Overworld
        && is_ours(host)
        && host.offline_player_data(event.player).is_none()
    {
        *event.position = landing();
        eprintln!("Underforge: new player placed on the landing");
    }
}

/// Keeps the chunks around an arriving player loaded until they are in the world.
///
/// Horizon places the player once all of these chunks are loaded in the same tick, but keeps only
/// those near the ones still missing. The others are unloaded and made or read again, which can go
/// on for minutes when chunks take as long as ours.
pub struct Arrivals {
    tickets: TicketController,
    /// The middle chunk of each square and the ticks that it is still held.
    held: Mutex<BTreeMap<[i32; 2], u32>>,
}

/// Horizon waits for the chunks up to this far from the one the player arrives in.
const ARRIVAL_REACH: i32 = 3;
/// Five minutes. A join takes seconds, but no event tells of a player who gives up during one.
const ARRIVAL_TICKS: u32 = 5 * 60 * 20;

impl Arrivals {
    pub fn register(registrar: &mut dyn Registrar) -> Self {
        Self {
            tickets: registrar.register_ticket_controller("arrivals", false),
            held: Mutex::default(),
        }
    }

    pub fn player_joins(&self, host: &mut dyn ServerHost, player: u128) {
        let Some(level) = host.level(OVERWORLD).filter(|_| is_ours(host)) else {
            return;
        };
        let middle = match host.offline_player_data(player) {
            Some(data) => saved_chunk(&data),
            None => {
                let spawn = level.respawn_data(host);
                let [x, _, z] = spawn.map_or(terrain::LANDING, |spawn| spawn.pos);
                Some([x >> 4, z >> 4])
            }
        };
        if let Some(middle) = middle {
            // Again even if it is held: another world may have been opened since.
            self.set(host, middle, true);
            self.held().insert(middle, ARRIVAL_TICKS);
        }
    }

    pub fn tick(&self, host: &mut dyn ServerHost) {
        self.held().retain(|&middle, ticks| {
            *ticks -= 1;
            if *ticks == 0 {
                self.set(host, middle, false);
            }
            *ticks > 0
        });
    }

    fn held(&self) -> MutexGuard<'_, BTreeMap<[i32; 2], u32>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, host: &mut dyn ServerHost, [x, z]: [i32; 2], loaded: bool) {
        let Some(level) = host.level(OVERWORLD) else {
            return;
        };
        // Squares can overlap, so each has tickets of its own.
        let square = u128::from(x as u32) << 32 | u128::from(z as u32);
        for dz in -ARRIVAL_REACH..=ARRIVAL_REACH {
            for dx in -ARRIVAL_REACH..=ARRIVAL_REACH {
                if let Some(chunk) = level.chunk_ref(host, [x + dx, z + dz]) {
                    chunk.set_transient_forced(host, self.tickets, square, loaded, false);
                }
            }
        }
    }
}

/// The chunk in which a returning player left the Overworld, from their saved file.
fn saved_chunk(data: &Compound) -> Option<[i32; 2]> {
    match data.get(&"Dimension".into())? {
        Tag::String(dimension) if *dimension == OVERWORLD.into() => {}
        _ => return None,
    }
    let Tag::List(pos) = data.get(&"Pos".into())? else {
        return None;
    };
    let chunk = |axis: usize| match pos.get(axis)? {
        Tag::Double(bits) => Some(f64::from_bits(*bits).floor() as i32 >> 4),
        _ => None,
    };
    Some([chunk(0)?, chunk(2)?])
}

/// The landing for a respawn too, unless the player has a bed, an anchor or a set spawn point that still works.
pub fn place_respawning_player(host: &dyn Host, event: &mut PlayerRespawnPositionEvent<'_>) {
    let homeless =
        event.missing_respawn_block || matches!(event.player.respawn_config(host), Some(None));
    if *event.level == LevelDimension::Overworld && homeless && is_ours(host) {
        *event.position = landing();
        eprintln!("Underforge: respawning player placed on the landing");
    }
}

fn protects(host: &dyn Host, pos: BlockPos) -> bool {
    terrain::is_protected([pos.x, pos.y, pos.z]) && host.dimension() == OVERWORLD && is_ours(host)
}

pub fn keep_from_breaking(host: &dyn Host, event: &BreakBlockEvent<'_>) -> Flow {
    let [x, y, z] = event.pos;
    if protects(host, BlockPos::new(x, y, z)) {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

pub fn keep_from_placing(host: &dyn Host, event: &EntityPlaceEvent) -> Flow {
    let blocked = match &event.placement {
        Placement::Multi(blocks) => blocks.iter().any(|block| protects(host, block.pos)),
        _ => protects(host, event.pos),
    };
    if blocked {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

pub fn keep_from_exploding(host: &dyn Host, event: &mut ExplosionDetonateEvent<'_>) {
    if event.dimension == OVERWORLD && is_ours(host) {
        event.blocks.retain(|&pos| !terrain::is_protected(pos));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_place_in_the_overworld_is_a_saved_chunk() {
        let saved = |dimension: &str| {
            let pos = [-0.5, 32.0, 3000.0].map(|v: f64| Tag::Double(v.to_bits()));
            Compound::from([
                ("Dimension".into(), Tag::String(dimension.into())),
                ("Pos".into(), Tag::List(pos.into())),
            ])
        };
        assert_eq!(saved_chunk(&saved(OVERWORLD)), Some([-1, 187]));
        assert_eq!(saved_chunk(&saved("minecraft:the_nether")), None);
        assert_eq!(saved_chunk(&Compound::new()), None);
    }
}
