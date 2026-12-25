//! The rock around the start: a pure function from seed and position to a block.
//!
//! It knows nothing of Horizon and keeps no state, so the order in which chunks are generated
//! cannot matter. The layout follows `docs/design/underground-start.md`. North is -z.

/// A block position: x, y, z.
pub type Pos = [i32; 3];

/// Lowest and highest air block of the sounding room.
pub const ROOM_MIN: Pos = [-4, 32, -4];
pub const ROOM_MAX: Pos = [4, 35, 4];
/// Where the feet of an arriving player are: over the middle of the permanent floor.
pub const LANDING: Pos = [0, 32, 0];
/// Lights in the ceiling. Four, because light 12 from a single one would leave the corners dark.
pub const LIGHTS: [Pos; 4] = [[-2, 36, -2], [2, 36, -2], [-2, 36, 2], [2, 36, 2]];
/// Places of the reed and the heel in the north wall.
pub const REED: Pos = [-3, 33, -5];
pub const HEEL: Pos = [-2, 33, -5];

/// How far a pocket of folded band reaches from its middle: sideways (`|dx| + |dz|`) and up or down.
const POCKET_REACH: i32 = 3;
const POCKET_RISE: i32 = 1;

/// What fills one block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Air,
    Light,
    /// Permanent: the landing, and the bottom and top of the world.
    Footing,
    /// The room's fixtures: where fibre comes from, and where it is pressed into a wedge.
    Reed,
    Heel,
    LooseLeaf,
    BowedLeaf,
    FoldedLeaf,
    /// The seeded bonus in the folded layer.
    FoldedBand,
}

/// The terrain of one level.
#[derive(Clone, Debug)]
pub struct Terrain {
    bottom: i32,
    top: i32,
    pockets: [Pos; 4],
}

impl Terrain {
    /// A level of `height` blocks from `min_y`.
    pub fn new(seed: i64, min_y: i32, height: i32) -> Self {
        Self {
            bottom: min_y,
            top: min_y + height - 1,
            pockets: pockets(seed),
        }
    }

    pub fn cell(&self, pos: Pos) -> Cell {
        if pos[1] <= self.bottom || pos[1] >= self.top || is_landing(pos) {
            return Cell::Footing;
        }
        match pos {
            REED => return Cell::Reed,
            HEEL => return Cell::Heel,
            _ => {}
        }
        if LIGHTS.contains(&pos) {
            return Cell::Light;
        }
        match distance(pos) {
            0 => Cell::Air,
            1..=4 => Cell::LooseLeaf,
            5..=12 => Cell::BowedLeaf,
            _ if self.pockets.iter().any(|&middle| in_pocket(middle, pos)) => Cell::FoldedBand,
            _ => Cell::FoldedLeaf,
        }
    }
}

/// Distance from the room: the largest offset outside its air on any axis, 0 inside.
pub fn distance(pos: Pos) -> i32 {
    (0..3)
        .map(|i| (ROOM_MIN[i] - pos[i]).max(pos[i] - ROOM_MAX[i]))
        .fold(0, i32::max)
}

/// The middles of the folded pockets, one for each quadrant: north-west, north-east, south-west, south-east.
/// Each lies wholly in the folded layer (distance 13 to 24), low or high enough for one straight stair.
pub fn pockets(seed: i64) -> [Pos; 4] {
    let mut state = seed as u64;
    [[-1, -1], [1, -1], [-1, 1], [1, 1]].map(|[east, south]| {
        let roll = next(&mut state);
        let pick = |shift: u32, choices: u64| ((roll >> shift & 0xFFFF) % choices) as i32;
        // 16 to 21 blocks outside the room, so that the pocket's reach stays within 13 to 24.
        let out = |shift| ROOM_MAX[0] + 13 + POCKET_REACH + pick(shift, 6);
        // Up to 12 blocks below the floor or above the ceiling.
        let y = ROOM_MIN[1] - 12 + pick(32, 28);
        [east * out(0), y, south * out(16)]
    })
}

/// Blocks that players may not break or cover: the landing with its headroom, the lights and the fixtures.
pub fn is_protected(pos: Pos) -> bool {
    let above_landing =
        pos[0].abs() <= 1 && pos[2].abs() <= 1 && (ROOM_MIN[1]..=ROOM_MAX[1]).contains(&pos[1]);
    is_landing(pos) || above_landing || LIGHTS.contains(&pos) || [REED, HEEL].contains(&pos)
}

fn is_landing([x, y, z]: Pos) -> bool {
    y == LANDING[1] - 1 && x.abs() <= 1 && z.abs() <= 1
}

fn in_pocket(middle: Pos, pos: Pos) -> bool {
    let [dx, dy, dz] = [0, 1, 2].map(|i| (pos[i] - middle[i]).abs());
    dy <= POCKET_RISE && dx + dz <= POCKET_REACH
}

/// SplitMix64: whole numbers only, so every machine gets the same sequence.
fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ z >> 31
}
