//! The two promises of the start: one seed, one world; and a safe room that opens in every direction.
use std::collections::BTreeMap;
use underforge_terrain::*;

const MIN_Y: i32 = -64;
const HEIGHT: i32 = 384;
const SEEDS: [i64; 6] = [0, 1, 42, -1, i64::MIN, i64::MAX];

fn terrain(seed: i64) -> Terrain {
    Terrain::new(seed, MIN_Y, HEIGHT)
}

/// Generates chunks one by one, each with a terrain of its own, as separate workers would.
fn generate(seed: i64, chunks: &[[i32; 2]]) -> BTreeMap<[i32; 2], Vec<Cell>> {
    let fill = |[cx, cz]: [i32; 2]| {
        let terrain = terrain(seed);
        let mut cells = Vec::new();
        // Everything that differs from plain rock lies in these heights.
        for y in 0..72 {
            for i in 0..256 {
                cells.push(terrain.cell([cx * 16 + i % 16, y, cz * 16 + i / 16]));
            }
        }
        cells
    };
    chunks.iter().map(|&chunk| (chunk, fill(chunk))).collect()
}

fn around() -> Vec<[i32; 2]> {
    (-2..=2)
        .flat_map(|x| (-2..=2).map(move |z| [x, z]))
        .collect()
}

/// Every position within `reach` blocks of the room.
fn near(reach: i32) -> impl Iterator<Item = Pos> {
    let range = move |i: usize| ROOM_MIN[i] - reach..=ROOM_MAX[i] + reach;
    range(0).flat_map(move |x| range(1).flat_map(move |y| range(2).map(move |z| [x, y, z])))
}

#[test]
fn the_same_seed_gives_the_same_blocks() {
    for seed in SEEDS {
        assert_eq!(generate(seed, &around()), generate(seed, &around()));
    }
}

#[test]
fn generation_order_and_neighbours_do_not_matter() {
    let chunks = around();
    let forward = generate(42, &chunks);
    let mut reversed = chunks.clone();
    reversed.reverse();
    let mut shuffled = chunks.clone();
    shuffled.sort_by_key(|[x, z]| (x * 7 + z * 11).rem_euclid(13));
    assert_ne!(shuffled, chunks);
    assert_eq!(generate(42, &reversed), forward);
    assert_eq!(generate(42, &shuffled), forward);
    for chunk in chunks {
        assert_eq!(generate(42, &[chunk])[&chunk], forward[&chunk]);
    }
}

/// Existing worlds would get seams if this changed, so a change must be deliberate.
#[test]
fn a_known_seed_keeps_its_pockets() {
    assert_eq!(
        pockets(42),
        [[-21, 34, -23], [21, 27, -24], [-24, 43, 21], [20, 27, 24]]
    );
}

#[test]
fn seeds_move_the_pockets_and_nothing_else() {
    assert_ne!(pockets(1), pockets(2));
    let rock = |cell| {
        if cell == Cell::FoldedBand {
            Cell::FoldedLeaf
        } else {
            cell
        }
    };
    let (one, two) = (terrain(1), terrain(2));
    for pos in near(26) {
        assert_eq!(rock(one.cell(pos)), rock(two.cell(pos)), "{pos:?}");
    }
}

#[test]
fn every_quadrant_has_a_whole_pocket_in_the_folded_layer() {
    for seed in (0..500).chain(SEEDS) {
        let terrain = terrain(seed);
        for ([x, y, z], [east, south]) in
            pockets(seed)
                .into_iter()
                .zip([[-1, -1], [1, -1], [-1, 1], [1, 1]])
        {
            assert_eq!([x.signum(), z.signum()], [east, south]);
            // One straight stair reaches it: it rises or falls less than it leads outward.
            assert!(distance([0, y, 0]) < x.abs().min(z.abs()) - ROOM_MAX[0]);
            let mut size = 0;
            for dx in -3i32..=3 {
                for dz in -3i32..=3 {
                    for dy in -1..=1 {
                        if dx.abs() + dz.abs() <= 3 {
                            let pos = [x + dx, y + dy, z + dz];
                            assert!((13..=24).contains(&distance(pos)));
                            assert_eq!(terrain.cell(pos), Cell::FoldedBand);
                            size += 1;
                        }
                    }
                }
            }
            assert_eq!(size, 75);
        }
    }
}

#[test]
fn the_room_is_closed_and_the_roof_is_solid() {
    let terrain = terrain(42);
    let mut air = 0;
    for x in -40..=40 {
        for z in -40..=40 {
            for y in MIN_Y..MIN_Y + HEIGHT {
                let cell = terrain.cell([x, y, z]);
                if cell == Cell::Air {
                    assert_eq!(distance([x, y, z]), 0);
                    air += 1;
                }
                assert_eq!(cell == Cell::Light, LIGHTS.contains(&[x, y, z]));
            }
            assert_eq!(terrain.cell([x, MIN_Y, z]), Cell::Footing);
            assert_eq!(terrain.cell([x, MIN_Y + HEIGHT - 1, z]), Cell::Footing);
        }
    }
    assert_eq!(air, 9 * 4 * 9);
    assert_eq!(terrain.cell([1000, 0, -1000]), Cell::FoldedLeaf);
}

#[test]
fn a_player_lands_on_permanent_floor_with_room_to_stand() {
    let terrain = terrain(42);
    for x in -1..=1 {
        for z in -1..=1 {
            assert_eq!(terrain.cell([x, LANDING[1] - 1, z]), Cell::Footing);
            for y in LANDING[1] - 1..=ROOM_MAX[1] {
                assert!(is_protected([x, y, z]));
            }
        }
    }
    assert_eq!(terrain.cell(LANDING), Cell::Air);
    assert_eq!(terrain.cell(REED), Cell::Reed);
    assert_eq!(terrain.cell(HEEL), Cell::Heel);
    assert!(LIGHTS.into_iter().chain([REED, HEEL]).all(is_protected));
    assert!(!is_protected([2, 31, 0]) && !is_protected([0, 36, 0]) && !is_protected([2, 32, 2]));
}

/// The light block gives 12 and loses one for each step. Mobs need block light 0.
#[test]
fn block_light_reaches_the_whole_room() {
    for pos in near(0) {
        let steps = |light: &Pos| (0..3).map(|i| (light[i] - pos[i]).abs()).sum::<i32>();
        let light = 12 - LIGHTS.iter().map(steps).min().unwrap();
        assert!(light >= 4, "{light} at {pos:?}");
    }
}

#[test]
fn every_direction_can_be_dug_in_layers() {
    let terrain = terrain(42);
    let layers = |start: Pos, step: Pos| -> Vec<Cell> {
        (0..30)
            .map(|n| terrain.cell([0, 1, 2].map(|i| start[i] + n * step[i])))
            .collect()
    };
    let mut expected = vec![Cell::LooseLeaf; 4];
    expected.extend([Cell::BowedLeaf; 8]);
    expected.extend([Cell::FoldedLeaf; 18]);
    // A bay lies across each level way out, where a layer begins.
    let mut level = expected.clone();
    for distance in BAY_DISTANCES {
        level[distance as usize - 1] = Cell::Seam;
    }
    // Straight on from the middle of each wall and the ceiling. Down starts beside the landing.
    for (start, step) in [
        ([5, 32, 0], [1, 0, 0]),
        ([-5, 32, 0], [-1, 0, 0]),
        ([0, 32, 5], [0, 0, 1]),
        ([0, 32, -5], [0, 0, -1]),
        ([0, 36, 0], [0, 1, 0]),
        ([3, 31, 0], [0, -1, 0]),
    ] {
        let expected = if step[1] == 0 { &level } else { &expected };
        assert_eq!(&layers(start, step), expected, "{start:?} {step:?}");
    }
}

#[test]
fn a_bay_is_three_by_three_with_two_anchors_on_the_near_side() {
    let terrain = terrain(42);
    let mut seen = Vec::new();
    for bay in Bay::all() {
        let seams: Vec<Pos> = (0..9).map(|i| bay.pos(Spot::Seam(i))).collect();
        let anchors = [0, 1].map(|i| bay.pos(Spot::Anchor(i)));
        let far = distance(seams[4]);
        assert!(BAY_DISTANCES.contains(&far));
        for (i, &seam) in seams.iter().enumerate() {
            assert_eq!(terrain.cell(seam), Cell::Seam);
            assert_eq!(distance(seam), far);
            assert_eq!(seam[1], 34 - i as i32 / 3);
            assert_eq!(Bay::find(seam), Some((bay, Spot::Seam(i))));
            seen.push(seam);
        }
        for (i, &anchor) in anchors.iter().enumerate() {
            assert_eq!(terrain.cell(anchor), Cell::Anchor);
            assert_eq!(distance(anchor), far - 1);
            // Level with the middle row and directly in front of the outer column on its side.
            let behind = seams[3 + 2 * i];
            assert_eq!(
                (0..3).map(|k| behind[k].abs_diff(anchor[k])).sum::<u32>(),
                1
            );
            seen.push(anchor);
        }
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 8 * 11);
    // Nothing else is marked, and the way round a bay is plain rock.
    let marked = |cell| matches!(cell, Cell::Seam | Cell::Anchor);
    let count = near(26).filter(|&pos| marked(terrain.cell(pos))).count();
    assert_eq!(count, seen.len());
    assert!(seen.iter().all(|&pos| !is_protected(pos)));
}
