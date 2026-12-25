//! Puts the start area of `terrain` into the game: the generator, arrivals and the protected blocks.
//! Every hook leaves a world alone unless its Overworld uses our generator.
use super::terrain::{self, Cell, Terrain};
use mod_api::{
    BlockKey, BlockPos, BreakBlockEvent, ChunkAccess, ChunkGenerator, CreateSpawnPositionEvent,
    EntityPlaceEvent, ExplosionDetonateEvent, Flow, Host, LevelDimension, Placement,
    PlayerRespawnPositionEvent, PlayerSpawnLocationEvent, Registrar, ServerHost,
};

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

/// The same for a respawn, unless the player has a bed, an anchor or a set spawn point that still works.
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
