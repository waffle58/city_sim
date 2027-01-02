//! Deterministic forest: where trees stand, which species and how tall, one
//! square chunk at a time.

use std::collections::HashSet;

use sim::corridors::Corridors;
use sim::forest::{
    BARE_COVER, CLEARED, PATTERN_M, PlantedTree, SHORE_M, TreeEdits, square_of, stem_place, stems,
};
use sim::ground::{Ground, Window};
use sim::mapdata::STAND_HEIGHT_STEP_M;
use sim::{Terrain, unit_random};

pub use sim::forest::SPECIES;
const SPRUCE: usize = 0;
const HEMLOCK: usize = 1;
const FIR: usize = 2;
const ALDER: usize = 3;
const YOUNG: usize = 4;
const SNAG: usize = 5;

/// Farthest riverside ground that favours alder.
const RIVERSIDE_M: f32 = 45.0;
/// Resolution of the distance-to-coast field.
const COAST_CELL_M: f32 = 320.0;

/// One MultiMesh buffer per species: 12 transform floats and 4 custom ones.
pub type Chunk = [Vec<f32>; SPECIES];

/// Distance to the open sea over the whole map.
pub struct Coast {
    origin: [f32; 2],
    side: usize,
    metres: Vec<f32>,
}

impl Coast {
    pub fn new(ground: &Ground) -> Self {
        let [x0, z0, x1, z1] = ground.map().extent();
        let side = (((x1 - x0).max(z1 - z0) / COAST_CELL_M) as usize + 1).max(2);
        let Some(sea) = ground.map().sea_level else {
            return Coast {
                origin: [x0, z0],
                side: 1,
                metres: vec![f32::INFINITY],
            };
        };
        // Level 7 texels are 256 m; each cell takes the nearest one.
        let window = Window {
            level: 7,
            x: (x0 / 256.0).floor() as i32,
            z: (z0 / 256.0).floor() as i32,
            cols: (side as f32 * COAST_CELL_M / 256.0) as usize + 2,
            rows: (side as f32 * COAST_CELL_M / 256.0) as usize + 2,
        };
        let mut heights = vec![0.0; window.len()];
        ground.fill(&window, &mut heights);
        let mut metres: Vec<f32> = (0..side * side)
            .map(|i| {
                let at = |v: usize| (v as f32 * COAST_CELL_M / 256.0).round() as usize;
                let height = heights[at(i / side) * window.cols + at(i % side)];
                if height < sea - 1.0 {
                    0.0
                } else {
                    f32::INFINITY
                }
            })
            .collect();
        // Two sweeps of a chamfer distance transform.
        let diagonal = COAST_CELL_M * std::f32::consts::SQRT_2;
        let mut relax = |x: usize, z: usize, steps: [(isize, isize); 4]| {
            let mut best = metres[z * side + x];
            for (dx, dz) in steps {
                let near = x
                    .checked_add_signed(dx)
                    .zip(z.checked_add_signed(dz))
                    .filter(|&(x, z)| x < side && z < side);
                if let Some((x, z)) = near {
                    let step = if dx != 0 && dz != 0 {
                        diagonal
                    } else {
                        COAST_CELL_M
                    };
                    best = best.min(metres[z * side + x] + step);
                }
            }
            metres[z * side + x] = best;
        };
        for z in 0..side {
            for x in 0..side {
                relax(x, z, [(-1, 0), (-1, -1), (0, -1), (1, -1)]);
            }
        }
        for z in (0..side).rev() {
            for x in (0..side).rev() {
                relax(x, z, [(1, 0), (1, 1), (0, 1), (-1, 1)]);
            }
        }
        Coast {
            origin: [x0, z0],
            side,
            metres,
        }
    }

    fn distance(&self, x: f32, z: f32) -> f32 {
        let last = (self.side - 1) as f32;
        let at = |v: f32, axis: usize| {
            ((v - self.origin[axis]) / COAST_CELL_M)
                .round()
                .clamp(0.0, last) as usize
        };
        self.metres[at(z, 1) * self.side + at(x, 0)]
    }
}

/// Smooth value noise (0..1) with features about `size` metres across.
fn noise(x: f32, z: f32, size: f32, seed: u32) -> f32 {
    let (x, z) = (x / size, z / size);
    let (x0, z0) = (x.floor(), z.floor());
    let fade = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, tz) = (fade(x - x0), fade(z - z0));
    let corner = |dx: i32, dz: i32| {
        let mut h = (x0 as i32 + dx) as u32;
        h = h
            .wrapping_mul(0x9E37_79B1)
            .wrapping_add((z0 as i32 + dz) as u32)
            .wrapping_mul(0x85EB_CA77)
            .wrapping_add(seed.wrapping_mul(0xC2B2_AE3D));
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        (h ^ (h >> 15)) as f32 / u32::MAX as f32
    };
    let near = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * tx;
    let far = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * tx;
    near + (far - near) * tz
}

fn smoothstep(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What the ground offers a tree at one spot.
struct Habitat {
    height: f32,
    sea_distance: f32,
    riverside: f32,
    /// Typical height of the surrounding stand, in metres.
    stand: f32,
    /// 0 at the forest's edge, 1 well inside it.
    interior: f32,
    /// Large-scale variation that lets one species dominate a hillside.
    patch: f32,
}

impl Habitat {
    fn species(&self, roll: f32, snag: f32) -> usize {
        let regrowth = 1.0 - smoothstep(9.0, 17.0, self.stand);
        if snag < 0.022 * smoothstep(25.0, 45.0, self.stand) + 0.004 * (1.0 - regrowth) {
            return SNAG;
        }
        let low = 1.0 - smoothstep(350.0, 650.0, self.height);
        let coastal = (1.0 - smoothstep(1_500.0, 9_000.0, self.sea_distance)) * low;
        let edge = 1.0 - self.interior;
        let alder = low * (0.85 * self.riverside + 0.22 * regrowth + 0.25 * edge + 0.03);
        let young = regrowth * 2.2 + edge * 0.3 + 0.02;
        let mature = 1.0 - regrowth * 0.9;
        let spruce = mature * (0.06 + 0.9 * coastal + 0.25 * self.riverside * low);
        let hemlock = mature * (0.35 + 0.5 * smoothstep(0.35, 0.7, self.patch));
        let fir = mature
            * (1.0 - 0.75 * coastal)
            * (0.1 + 0.9 * (1.0 - smoothstep(0.3, 0.65, self.patch)));
        let weights = [
            (SPRUCE, spruce),
            (HEMLOCK, hemlock),
            (FIR, fir),
            (ALDER, alder),
            (YOUNG, young),
        ];
        let mut left = roll * weights.iter().map(|w| w.1).sum::<f32>();
        for (species, weight) in weights {
            if left < weight {
                return species;
            }
            left -= weight;
        }
        HEMLOCK
    }
}

/// Which tree an instance is, so that it can be felled by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TreeKey {
    Natural { tile: [i32; 2], stem: u16 },
    Planted { id: u32 },
}

pub struct Tree {
    pub key: TreeKey,
    species: usize,
    /// Rank relative to the local density; lower ones stay when thinned.
    rank: f32,
    instance: [f32; 16],
}

impl Tree {
    /// World x, y, z of its foot.
    pub fn foot(&self) -> [f32; 3] {
        [3, 7, 11].map(|i| self.instance[i])
    }
}

/// Everything that decides where trees stand.
pub struct Site<'a> {
    pub terrain: &'a Terrain,
    pub built_roads: &'a Corridors,
    /// `None` on flat worlds, where nothing grows by itself.
    pub coast: Option<&'a Coast>,
    pub edits: &'a TreeEdits,
    /// Starting patch `[x, z, radius]` the forest leaves open.
    pub start: Option<[f32; 3]>,
}

/// Trees of the chunk covering `[chunk * size, (chunk + 1) * size)`.
pub fn build(site: &Site, chunk: [i32; 2], size: f32) -> Chunk {
    sim::profile_scope!("RustWorker/tree_chunk");
    let mut trees = place(site, chunk, size);
    // Rank relative to the local density thins every stand alike.
    trees.sort_unstable_by(|a, b| a.rank.total_cmp(&b.rank));
    let mut out = Chunk::default();
    for tree in trees {
        out[tree.species].extend(tree.instance);
    }
    out
}

/// Side of a square of the wood map, and the crown cover that fills a byte.
const WOOD_CELL_M: f32 = 8.0;
const WOOD_FULL: f32 = 8.0;
/// Crown radius over the width a tree is drawn with.
const CROWN_RADIUS: f32 = 0.15;

/// How much crown stands over each 8 m square of a chunk: two bytes, the crowns'
/// area over the square's (255 = 8 times), and the same times their height (1 = 80 m).
pub fn wood(trees: &Chunk, chunk: [i32; 2], size: f32) -> Vec<u8> {
    let side = (size / WOOD_CELL_M).round().max(1.0) as usize;
    let low = chunk.map(|c| c as f32 * size);
    let cell = |v: f32, low: f32| (((v - low) / WOOD_CELL_M) as usize).min(side - 1);
    let mut cover = vec![[0.0f32; 2]; side * side];
    // Snags, the last species, have no crown.
    for tree in trees[..SPECIES - 1].iter().flat_map(|buffer| buffer.chunks_exact(16)) {
        let radius = CROWN_RADIUS * tree[0].hypot(tree[2]);
        let share = std::f32::consts::PI * radius * radius / (WOOD_CELL_M * WOOD_CELL_M * WOOD_FULL);
        let at = &mut cover[cell(tree[11], low[1]) * side + cell(tree[3], low[0])];
        at[0] += share;
        at[1] += share * tree[5] / 80.0;
    }
    cover
        .iter()
        .flat_map(|at| at.map(|v| (v * 255.0).round().min(255.0) as u8))
        .collect()
}

/// The tree standing closest to a spot, at most `reach` metres away.
pub fn nearest(site: &Site, at: [f32; 2], reach: f32) -> Option<Tree> {
    const SIZE: f32 = 32.0;
    let low = square_of(at.map(|v| v - reach), SIZE);
    let high = square_of(at.map(|v| v + reach), SIZE);
    let away = |tree: &Tree| (tree.instance[3] - at[0]).hypot(tree.instance[11] - at[1]);
    (low[1]..=high[1])
        .flat_map(|z| (low[0]..=high[0]).flat_map(move |x| place(site, [x, z], SIZE)))
        .filter(|tree| away(tree) <= reach)
        .min_by(|a, b| away(a).total_cmp(&away(b)))
}

/// The first tree a line of sight from `eye` to a spot on the ground passes
/// through, crown or trunk.
pub fn in_sight(site: &Site, eye: [f32; 3], ground: [f32; 3]) -> Option<Tree> {
    const SIZE: f32 = 32.0;
    /// Crowns further back than this from the spot are not looked at.
    const BACK_M: f32 = 140.0;
    const TALLEST_M: f32 = 80.0;
    let line = [0, 1, 2].map(|i| ground[i] - eye[i]);
    let level = line[0].hypot(line[2]);
    if level < 1.0 || line[1] >= 0.0 {
        return None;
    }
    // Where the line comes down to the height of the tallest trees.
    let back = (TALLEST_M / -line[1]).min(BACK_M / level).min(1.0);
    let top = [ground[0] - line[0] * back, ground[2] - line[2] * back];
    let steps = (level * back / (SIZE * 0.25)).ceil().max(1.0) as usize;
    let squares: HashSet<[i32; 2]> = (0..=steps)
        .flat_map(|i| {
            let t = i as f32 / steps as f32;
            let at = [
                top[0] + (ground[0] - top[0]) * t,
                top[1] + (ground[2] - top[1]) * t,
            ];
            // Crowns reach over from the next square.
            [[-6.0, -6.0], [6.0, -6.0], [-6.0, 6.0], [6.0, 6.0]]
                .map(|d| square_of([at[0] + d[0], at[1] + d[1]], SIZE))
        })
        .collect();
    let along = |tree: &Tree| {
        let [x, y, z] = tree.foot();
        let t = ((x - eye[0]) * line[0] + (z - eye[2]) * line[2]) / (level * level);
        let aside = (eye[0] + line[0] * t - x).hypot(eye[2] + line[2] * t - z);
        let share = (eye[1] + line[1] * t - y) / tree.instance[14];
        let crown = 1.0 + 0.16 * tree.instance[14] * (1.0 - share);
        ((-0.05..=1.0).contains(&share) && aside <= crown).then_some(t)
    };
    squares
        .into_iter()
        .flat_map(|square| place(site, square, SIZE))
        .filter_map(|tree| along(&tree).map(|t| (t, tree)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, tree)| tree)
}

fn instance(at: [f32; 3], height: f32, width: f32, turn: f32, custom: [f32; 2], age: f32) -> [f32; 16] {
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    [
        cos * width,
        0.0,
        sin * width,
        at[0],
        0.0,
        height,
        0.0,
        at[1],
        -sin * width,
        0.0,
        cos * width,
        at[2],
        custom[0],
        custom[1],
        height,
        age.min(1.0),
    ]
}

/// Surface of a chunk at the finest level.
struct Floor {
    window: Window,
    heights: Vec<f32>,
    control: Vec<[u8; 4]>,
    /// Ground below sea level where trees can stand, see `SeaMask::fill_dry`.
    dry: Vec<u8>,
    shore: f32,
}

impl Floor {
    fn new(site: &Site, window: Window) -> Self {
        let wide = window.grown(1);
        let mut around = vec![0.0; wide.len()];
        site.terrain.fill_heights(&wide, &mut around);
        let mut dry = vec![0; window.len()];
        if let Some(sea) = site.terrain.sea_mask() {
            sea.fill_dry(&window, &around, &mut dry);
        }
        let rows = around.chunks_exact(wide.cols).skip(1).take(window.rows);
        let heights = rows.flat_map(|row| &row[1..=window.cols]).copied().collect();
        let mut control = vec![[0; 4]; window.len()];
        site.terrain.paint(&window, &mut control);
        site.built_roads.paint(&window, &mut control);
        let sea = site.terrain.map().and_then(|map| map.sea_level);
        Floor {
            window,
            heights,
            control,
            dry,
            shore: sea.unwrap_or(f32::NEG_INFINITY) + SHORE_M,
        }
    }

    /// Height and grade of a spot, unless roads or water keep trees off it.
    fn at(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let cols = self.window.cols;
        let (fx, fz) = (x * 0.5 - self.window.x as f32, z * 0.5 - self.window.z as f32);
        let (tx, tz) = (fx.fract(), fz.fract());
        let at = fz as usize * cols + fx as usize;
        let (a, b) = (self.heights[at], self.heights[at + 1]);
        let (c, d) = (self.heights[at + cols], self.heights[at + cols + 1]);
        let y = (a + (b - a) * tx) * (1.0 - tz) + (c + (d - c) * tx) * tz;
        let grade = ((b + d - a - c) * 0.25).hypot((c + d - a - b) * 0.25);
        let nearest = at + tx.round() as usize + tz.round() as usize * cols;
        let is_dry = y >= self.shore || self.dry[nearest] == 255;
        (is_dry && self.control[nearest][3] <= CLEARED).then_some((y, grade))
    }
}

fn place(site: &Site, chunk: [i32; 2], size: f32) -> Vec<Tree> {
    let low = chunk.map(|c| c as f32 * size);
    let high = low.map(|v| v + size);
    let inside = |x: f32, z: f32| x >= low[0] && x < high[0] && z >= low[1] && z < high[1];
    let planted: Vec<&PlantedTree> = (site.edits)
        .planted_near([low[0], low[1], high[0] - 0.01, high[1] - 0.01])
        .filter(|tree| inside(tree.at[0], tree.at[1]))
        .collect();
    let grown = site.coast.and_then(|coast| {
        let ground = site.terrain.ground()?;
        let mask = ground.map().mask.as_ref()?;
        // Skip the work where nothing grows at all.
        let probes = (size / mask.spacing).ceil().clamp(1.0, 64.0) as usize;
        let any_cover = (0..=probes).any(|i| {
            (0..=probes).any(|j| {
                let at = |low: f32, k: usize| low + size * k as f32 / probes as f32;
                mask.sample(at(low[0], i), at(low[1], j))[0] > BARE_COVER
            })
        });
        any_cover.then_some((coast, ground, mask))
    });
    if planted.is_empty() && grown.is_none() {
        return Vec::new();
    }

    let window = |level: u32| {
        let texel = (2u32 << level) as f32;
        let first = low.map(|v| (v / texel).floor() as i32 - 1);
        let count = (size / texel).ceil() as usize + 4;
        Window {
            level,
            x: first[0],
            z: first[1],
            cols: count,
            rows: count,
        }
    };
    let floor = Floor::new(site, window(0));
    let mut trees = Vec::new();
    if let Some((coast, ground, mask)) = grown {
        let rough = window(2);
        let riverside = ground.corridors().river_influence(&rough, RIVERSIDE_M);
        let tiles = |axis: usize| {
            (low[axis] / PATTERN_M).floor() as i32
                ..=((high[axis] - 0.01) / PATTERN_M).floor() as i32
        };
        for tile in tiles(1).flat_map(|z| tiles(0).map(move |x| [x, z])) {
            for (index, stem) in stems().iter().enumerate() {
                let [x, z] = stem_place(tile, stem);
                if !inside(x, z) || site.edits.is_felled(tile, index as u16) {
                    continue;
                }
                let in_start = |[sx, sz, radius]: [f32; 3]| (x - sx).hypot(z - sz) <= radius;
                if site.start.is_some_and(in_start) {
                    continue;
                }
                let [cover, stand, rock, beach] = mask.sample(x, z);
                if cover < BARE_COVER {
                    continue;
                }
                let clump = noise(x, z, 70.0, 1) * 0.6 + noise(x, z, 23.0, 2) * 0.4;
                let interior = smoothstep(0.12, 0.72, cover / 255.0 + (clump - 0.5) * 0.45);
                let stand = if stand < 1.0 {
                    24.0
                } else {
                    stand * STAND_HEIGHT_STEP_M
                };
                let old = smoothstep(28.0, 60.0, stand);
                // Tall stands hold fewer stems; fallen giants leave gaps.
                let gap = 1.0 - smoothstep(0.66, 0.82, noise(x, z, 34.0, 3)) * (0.35 + 0.5 * old);
                let density = interior
                    * (1.0 - 0.38 * old)
                    * gap
                    * (1.0 - smoothstep(0.35, 0.8, rock / 255.0))
                    * (1.0 - smoothstep(0.1, 0.4, beach / 255.0));
                if stem.rank >= density {
                    continue;
                }
                let Some((y, grade)) = floor.at(x, z) else {
                    continue;
                };
                if stem.rank >= density * steepness(grade) {
                    continue;
                }

                let seed = (index as u64) << 40
                    | ((tile[0] as u32 as u64 & 0xF_FFFF) << 20)
                    | (tile[1] as u32 as u64 & 0xF_FFFF);
                let roll = |event: u64| unit_random(seed, event, 0xF0E5);
                let coarse = |v: f32, first: i32| (v / rough.texel()).round() as i32 - first;
                let habitat = Habitat {
                    height: y - sim::GROUND_LEVEL_M,
                    sea_distance: coast.distance(x, z),
                    riverside: riverside
                        [coarse(z, rough.z) as usize * rough.cols + coarse(x, rough.x) as usize],
                    stand,
                    interior,
                    patch: noise(x, z, 610.0, 4) * 0.45
                        + noise(x, z, 190.0, 5) * 0.35
                        + noise(x, z, 60.0, 6) * 0.2,
                };
                let species = habitat.species(roll(0), roll(1));
                let height = tree_height(species, &habitat, roll(2), roll(3));
                let slimness = 0.9 + 0.2 * roll(4) + 0.12 * (1.0 - interior);
                trees.push(Tree {
                    key: TreeKey::Natural {
                        tile,
                        stem: index as u16,
                    },
                    species,
                    rank: stem.rank / density,
                    instance: instance(
                        [x, y, z],
                        height,
                        height * slimness,
                        roll(5),
                        [roll(6), roll(7)],
                        stand / 60.0,
                    ),
                });
            }
        }
    }
    if planted.is_empty() {
        return trees;
    }
    // A brushed tree waits while the forest's own tree holds its stem.
    let held: HashSet<([i32; 2], u16)> = trees
        .iter()
        .filter_map(|tree| match tree.key {
            TreeKey::Natural { tile, stem } => Some((tile, stem)),
            TreeKey::Planted { .. } => None,
        })
        .collect();
    for tree in planted {
        let [x, z] = tree.at;
        let tile = square_of(tree.at, PATTERN_M);
        if tree.stem.is_some_and(|stem| held.contains(&(tile, stem))) {
            continue;
        }
        let Some((y, _)) = floor.at(x, z) else {
            continue;
        };
        trees.push(Tree {
            key: TreeKey::Planted { id: tree.id },
            species: tree.species as usize,
            rank: tree.roll(2),
            instance: instance(
                [x, y, z],
                tree.height,
                tree.height * (0.9 + 0.25 * tree.roll(3)),
                tree.roll(4),
                [tree.roll(5), tree.roll(6)],
                tree.height / 60.0,
            ),
        });
    }
    trees
}

/// Share of trees that hold on at a grade (rise over run).
fn steepness(grade: f32) -> f32 {
    1.0 - smoothstep(0.95, 1.6, grade)
}

fn tree_height(species: usize, site: &Habitat, roll: f32, rare: f32) -> f32 {
    let stand = site.stand * (0.5 + 0.5 * site.interior);
    // Mostly canopy trees, some suppressed below it and a few above.
    let share = if rare < 0.14 {
        0.35 + 0.35 * roll
    } else if rare > 0.96 {
        1.1 + 0.15 * roll
    } else {
        0.8 + 0.28 * roll
    };
    let height = stand * share;
    match species {
        ALDER => height.min(20.0 + 8.0 * roll),
        YOUNG => height.min(9.0 + 5.0 * roll) * (0.6 + 0.4 * rare),
        SNAG => height * 0.7,
        HEMLOCK => height * 0.93,
        _ => height,
    }
    .clamp(2.5, 78.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::test_world;
    use sim::forest::{Forest, Sweep};

    fn stems_of(chunk: &Chunk) -> Vec<&[f32]> {
        chunk
            .iter()
            .flat_map(|list| list.chunks_exact(16))
            .collect()
    }

    fn site<'a>(terrain: &'a Terrain, coast: &'a Coast, edits: &'a TreeEdits) -> Site<'a> {
        static ROADS: std::sync::OnceLock<Corridors> = std::sync::OnceLock::new();
        Site {
            terrain,
            built_roads: ROADS.get_or_init(Corridors::default),
            coast: Some(coast),
            edits,
            start: None,
        }
    }

    #[test]
    fn felled_trees_go_planted_ones_come_and_the_nearest_is_found() {
        let (terrain, roads) = (test_world::terrain(), sim::Roads::default());
        let coast = Coast::new(terrain.ground().unwrap());
        let mut forest = Forest::default();
        let spot = [-400.0, 380.0];
        let brush = |radius: f32| Sweep { from: spot, to: spot, radius };
        let within = |chunk: &Chunk| {
            let near = |t: &&[f32]| (t[3] - spot[0]).hypot(t[11] - spot[1]) <= 40.0;
            stems_of(chunk).into_iter().filter(near).count()
        };
        let chunk = |forest: &Forest| build(&site(&terrain, &coast, &forest.edits), [-2, 1], 256.0);
        let before = chunk(&forest);
        assert!(within(&before) > 40);
        // Brushed trees fill gaps only.
        assert!(forest.plant(&terrain, &roads, brush(40.0), 1.0, &[1.0; SPECIES]));
        let filled = chunk(&forest);
        assert!(within(&filled) > within(&before) && within(&filled) <= 152 + 12);

        assert!(forest.fell(&terrain, brush(40.0)));
        let cleared = chunk(&forest);
        assert_eq!(within(&cleared), 0);
        assert_eq!(stems_of(&cleared).len(), stems_of(&before).len() - within(&before));

        assert!(forest.plant_one(&terrain, &roads, spot, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0]).is_ok());
        let replanted = chunk(&forest);
        assert_eq!(within(&replanted), 1);
        assert_eq!(replanted[ALDER].len(), cleared[ALDER].len() + 16);
        let found = nearest(&site(&terrain, &coast, &forest.edits), [-398.0, 381.0], 6.0).unwrap();
        let TreeKey::Planted { id } = found.key else {
            panic!("{:?}", found.key);
        };
        assert!(forest.fell_planted(id, spot));
        assert!(nearest(&site(&terrain, &coast, &forest.edits), spot, 6.0).is_none());
        // The forest's own trees are found the same way.
        let found = nearest(&site(&terrain, &coast, &forest.edits), [-300.0, 300.0], 30.0).unwrap();
        let TreeKey::Natural { tile, stem } = found.key else {
            panic!("{:?}", found.key);
        };
        assert!(forest.fell_natural(tile, stem));
        let next = nearest(&site(&terrain, &coast, &forest.edits), [-300.0, 300.0], 30.0).unwrap();
        assert!(next.key != found.key);
    }

    #[test]
    fn a_click_on_a_crown_picks_that_tree_and_not_the_ground_behind() {
        let (flat, mut forest) = (Terrain::default_world(), Forest::default());
        let roads = sim::Roads::default();
        let coast = Coast::new(test_world::terrain().ground().unwrap());
        for at in [[100.0, 100.0], [100.0, 75.0]] {
            let spruce = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
            assert!(forest.plant_one(&flat, &roads, at, &spruce).is_ok());
        }
        let site = Site { coast: None, ..site(&flat, &coast, &forest.edits) };
        let y = flat.height_at_world(100.0, 100.0);
        // Looking north and down at 45 degrees, through 15 m up the first tree.
        let (eye, ground) = ([100.0, y + 215.0, 300.0], [100.0, y, 85.0]);
        assert_eq!(in_sight(&site, eye, ground).unwrap().foot()[2], 100.0);
        assert!(in_sight(&site, [160.0, y + 215.0, 300.0], [160.0, y, 85.0]).is_none());
        assert!(in_sight(&site, [f32::NAN; 3], ground).is_none());
    }

    #[test]
    fn the_wood_map_counts_the_crowns_that_stand() {
        let (flat, mut forest) = (Terrain::default_world(), Forest::default());
        let coast = Coast::new(test_world::terrain().ground().unwrap());
        let roads = sim::Roads::default();
        // Spruce only, in the square that starts at 80, 240 of a chunk left of the origin.
        let only: [f32; SPECIES] = std::array::from_fn(|i| f32::from(i == 0));
        assert!(forest.plant_one(&flat, &roads, [-172.0, 244.0], &only).is_ok());
        let planted = Site { coast: None, ..site(&flat, &coast, &forest.edits) };
        let map = wood(&build(&planted, [-1, 0], 256.0), [-1, 0], 256.0);
        let standing: Vec<usize> = (0..32 * 32).filter(|i| map[i * 2] > 0).collect();
        assert_eq!((map.len(), standing), (32 * 32 * 2, vec![30 * 32 + 10]));
        assert!(forest.fell_planted(0, [-172.0, 244.0]) || forest.fell_planted(1, [-172.0, 244.0]));
        let bare = Site { coast: None, ..site(&flat, &coast, &forest.edits) };
        let map = wood(&build(&bare, [-1, 0], 256.0), [-1, 0], 256.0);
        assert!(map.iter().all(|&v| v == 0));
    }

    #[test]
    fn planted_trees_show_on_flat_worlds_and_on_the_starting_patch() {
        let (flat, edits) = (Terrain::default_world(), TreeEdits::default());
        let coast = Coast::new(test_world::terrain().ground().unwrap());
        let mut forest = Forest::default();
        let roads = sim::Roads::default();
        assert!(forest.plant_one(&flat, &roads, [10.0, 10.0], &[1.0; SPECIES]).is_ok());
        let on_flat = Site { coast: None, ..site(&flat, &coast, &forest.edits) };
        assert_eq!(stems_of(&build(&on_flat, [0, 0], 256.0)).len(), 1);

        let terrain = test_world::terrain();
        let start = Some([-400.0, 380.0, 50.0]);
        let clear = |tree: &&[f32]| (tree[3] + 400.0).hypot(tree[11] - 380.0) > 50.0;
        let natural = Site { start, ..site(&terrain, &coast, &edits) };
        let chunk = build(&natural, [-2, 1], 256.0);
        assert!(!stems_of(&chunk).is_empty() && stems_of(&chunk).iter().all(clear));
        assert!(forest.plant_one(&terrain, &roads, [-400.0, 380.0], &[1.0; SPECIES]).is_ok());
        let planted = Site { start, ..site(&terrain, &coast, &forest.edits) };
        let more = build(&planted, [-2, 1], 256.0);
        assert_eq!(stems_of(&more).len(), stems_of(&chunk).len() + 1);
    }

    #[test]
    fn chunks_are_deterministic_and_reach_forest_density() {
        let terrain = test_world::terrain();
        let coast = Coast::new(terrain.ground().unwrap());
        let edits = TreeEdits::default();
        let site = site(&terrain, &coast, &edits);
        let chunk = build(&site, [-2, 1], 256.0);
        assert!(chunk == build(&site, [-2, 1], 256.0));
        let per_hectare = stems_of(&chunk).len() as f32 / 6.5536;
        assert!((120.0..=300.0).contains(&per_hectare), "{per_hectare}");
        for tree in stems_of(&chunk) {
            assert!((-512.0..-256.0).contains(&tree[3]) && (256.0..512.0).contains(&tree[11]));
            assert!((tree[7] - terrain.height_at(tree[3], tree[11])).abs() < 0.05);
        }
    }

    #[test]
    fn nothing_grows_in_rivers_on_roads_or_in_lakes() {
        let terrain = test_world::terrain();
        let map = terrain.map().unwrap();
        let coast = Coast::new(terrain.ground().unwrap());
        let edits = TreeEdits::default();
        let mut seen = 0;
        for z in -3..3 {
            for x in -3..3 {
                let chunk = build(&site(&terrain, &coast, &edits), [x, z], 256.0);
                for tree in stems_of(&chunk) {
                    let at = [tree[3], tree[11]];
                    seen += 1;
                    assert!(!map.lakes[0].contains(at[0], at[1]));
                    for p in &map.rivers[0].points {
                        assert!((p.x - at[0]).hypot(p.z - at[1]) > p.width * 0.5);
                    }
                    for p in &map.roads[0].points {
                        assert!((p[0] - at[0]).hypot(p[2] - at[1]) > 3.5);
                    }
                }
            }
        }
        assert!(seen > 2_000);
    }
}
