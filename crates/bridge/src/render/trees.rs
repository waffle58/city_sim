//! Deterministic forest: where trees stand, which species and how tall, one
//! square chunk at a time.

use std::sync::OnceLock;

use sim::corridors::Corridors;
use sim::ground::{Ground, Window};
use sim::mapdata::STAND_HEIGHT_STEP_M;
use sim::{Terrain, unit_random};

pub const SPECIES: usize = 6;
const SPRUCE: usize = 0;
const HEMLOCK: usize = 1;
const FIR: usize = 2;
const ALDER: usize = 3;
const YOUNG: usize = 4;
const SNAG: usize = 5;

/// Stems per hectare where the forest is densest.
const MAX_STEMS_PER_HA: f32 = 300.0;
/// The stem pattern repeats at this size; cover and clumping hide it.
const PATTERN_M: f32 = 512.0;
/// Farthest riverside ground that favours alder.
const RIVERSIDE_M: f32 = 45.0;
/// Resolution of the distance-to-coast field.
const COAST_CELL_M: f32 = 320.0;

/// One MultiMesh buffer per species: 12 transform floats and 4 custom ones.
pub type Chunk = [Vec<f32>; SPECIES];

/// A candidate stem. Any subset with `rank` below a limit is evenly spread.
struct Stem {
    x: f32,
    z: f32,
    rank: f32,
}

/// Best-candidate sampling on a torus: every point goes where the gap is
/// widest, so each prefix of the sequence is a blue-noise set of its own.
fn stems() -> &'static [Stem] {
    static STEMS: OnceLock<Vec<Stem>> = OnceLock::new();
    STEMS.get_or_init(|| {
        const GRID: i32 = 64;
        let count = (PATTERN_M * PATTERN_M / 10_000.0 * MAX_STEMS_PER_HA) as usize;
        let cell = PATTERN_M / GRID as f32;
        let mut grid: Vec<Vec<[f32; 2]>> = vec![Vec::new(); (GRID * GRID) as usize];
        let gap = |a: f32, b: f32| {
            let d = (a - b).abs();
            d.min(PATTERN_M - d)
        };
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            // Spacing of a perfect grid with this many points bounds the search.
            let spacing = PATTERN_M / (i as f32 + 1.0).sqrt();
            let reach = ((spacing * 1.1 / cell).ceil() as i32).min(GRID / 2);
            let nearest = |p: [f32; 2]| {
                let (cx, cz) = ((p[0] / cell) as i32, (p[1] / cell) as i32);
                let mut best = f32::INFINITY;
                for dz in -reach..=reach {
                    for dx in -reach..=reach {
                        let (x, z) = ((cx + dx).rem_euclid(GRID), (cz + dz).rem_euclid(GRID));
                        for q in &grid[(z * GRID + x) as usize] {
                            let (x, z) = (gap(p[0], q[0]), gap(p[1], q[1]));
                            best = best.min(x * x + z * z);
                        }
                    }
                }
                best
            };
            let best = (0..24)
                .map(|k| {
                    let seed = (i * 24 + k) as u64;
                    let p = [
                        unit_random(seed, 0, 0x7EE5) * PATTERN_M,
                        unit_random(seed, 1, 0x7EE5) * PATTERN_M,
                    ];
                    (nearest(p), p)
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .expect("there are candidates")
                .1;
            let (cx, cz) = ((best[0] / cell) as i32, (best[1] / cell) as i32);
            grid[(cz * GRID + cx) as usize].push(best);
            out.push(Stem {
                x: best[0],
                z: best[1],
                rank: (i as f32 + 0.5) / count as f32,
            });
        }
        out
    })
}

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
struct Site {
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

impl Site {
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

/// Trees of the chunk covering `[chunk * size, (chunk + 1) * size)`.
pub fn build(
    terrain: &Terrain,
    built_roads: &Corridors,
    coast: &Coast,
    chunk: [i32; 2],
    size: f32,
) -> Chunk {
    sim::profile_scope!("RustWorker/tree_chunk");
    let Some((ground, mask)) = terrain
        .ground()
        .and_then(|ground| Some((ground, ground.map().mask.as_ref()?)))
    else {
        return Chunk::default();
    };
    let low = chunk.map(|c| c as f32 * size);
    let high = low.map(|v| v + size);
    // Skip the work where nothing grows at all.
    let probes = (size / mask.spacing).ceil().clamp(1.0, 64.0) as usize;
    let any_cover = (0..=probes).any(|i| {
        (0..=probes).any(|j| {
            let at = |low: f32, k: usize| low + size * k as f32 / probes as f32;
            mask.sample(at(low[0], i), at(low[1], j))[0] > 8.0
        })
    });
    if !any_cover {
        return Chunk::default();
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
    let fine = window(0);
    let mut heights = vec![0.0; fine.len()];
    terrain.fill_heights(&fine, &mut heights);
    let mut control = vec![[0; 4]; fine.len()];
    terrain.paint(&fine, &mut control);
    built_roads.paint(&fine, &mut control);
    let rough = window(2);
    let riverside = ground.corridors().river_influence(&rough, RIVERSIDE_M);
    let shore = ground.map().sea_level.unwrap_or(f32::NEG_INFINITY) + 1.2;

    let mut trees: [Vec<(f32, [f32; 16])>; SPECIES] = Default::default();
    let tiles = |axis: usize| {
        (low[axis] / PATTERN_M).floor() as i32..=((high[axis] - 0.01) / PATTERN_M).floor() as i32
    };
    for tile_z in tiles(1) {
        for tile_x in tiles(0) {
            for (index, stem) in stems().iter().enumerate() {
                let x = tile_x as f32 * PATTERN_M + stem.x;
                let z = tile_z as f32 * PATTERN_M + stem.z;
                if x < low[0] || x >= high[0] || z < low[1] || z >= high[1] {
                    continue;
                }
                let [cover, stand, rock, beach] = mask.sample(x, z);
                if cover < 8.0 {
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

                let (fx, fz) = (x * 0.5 - fine.x as f32, z * 0.5 - fine.z as f32);
                let (ix, iz) = (fx as usize, fz as usize);
                let (tx, tz) = (fx.fract(), fz.fract());
                let at = iz * fine.cols + ix;
                let (a, b) = (heights[at], heights[at + 1]);
                let (c, d) = (heights[at + fine.cols], heights[at + fine.cols + 1]);
                let y = (a + (b - a) * tx) * (1.0 - tz) + (c + (d - c) * tx) * tz;
                let grade = ((b + d - a - c) * 0.25).hypot((c + d - a - b) * 0.25);
                let nearest = at + tx.round() as usize + tz.round() as usize * fine.cols;
                if y < shore || control[nearest][3] > 90 || stem.rank >= density * steepness(grade)
                {
                    continue;
                }

                let seed = (index as u64) << 40
                    | ((tile_x as u32 as u64 & 0xF_FFFF) << 20)
                    | (tile_z as u32 as u64 & 0xF_FFFF);
                let roll = |event: u64| unit_random(seed, event, 0xF0E5);
                let coarse = |v: f32, first: i32| (v / rough.texel()).round() as i32 - first;
                let site = Site {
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
                let species = site.species(roll(0), roll(1));
                let height = tree_height(species, &site, roll(2), roll(3));
                let slimness = 0.9 + 0.2 * roll(4) + 0.12 * (1.0 - interior);
                let width = height * slimness;
                let (sin, cos) = (roll(5) * std::f32::consts::TAU).sin_cos();
                trees[species].push((
                    stem.rank / density,
                    [
                        cos * width,
                        0.0,
                        sin * width,
                        x,
                        0.0,
                        height,
                        0.0,
                        y,
                        -sin * width,
                        0.0,
                        cos * width,
                        z,
                        roll(6),
                        roll(7),
                        height,
                        (stand / 60.0).min(1.0),
                    ],
                ));
            }
        }
    }
    trees.map(|mut list| {
        // Rank relative to the local density thins every stand alike.
        list.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        list.iter().flat_map(|(_, tree)| *tree).collect()
    })
}

/// Share of trees that hold on at a grade (rise over run).
fn steepness(grade: f32) -> f32 {
    1.0 - smoothstep(0.95, 1.6, grade)
}

fn tree_height(species: usize, site: &Site, roll: f32, rare: f32) -> f32 {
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

    fn stems_of(chunk: &Chunk) -> Vec<&[f32]> {
        chunk
            .iter()
            .flat_map(|list| list.chunks_exact(16))
            .collect()
    }

    #[test]
    fn chunks_are_deterministic_and_reach_forest_density() {
        let terrain = test_world::terrain();
        let coast = Coast::new(terrain.ground().unwrap());
        let roads = Corridors::default();
        let chunk = build(&terrain, &roads, &coast, [-2, 1], 256.0);
        assert!(chunk == build(&terrain, &roads, &coast, [-2, 1], 256.0));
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
        let mut seen = 0;
        for z in -3..3 {
            for x in -3..3 {
                let chunk = build(&terrain, &Corridors::default(), &coast, [x, z], 256.0);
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

    #[test]
    fn any_prefix_is_an_even_thinning() {
        // Distance to the nearest neighbour stays close to an even grid's.
        for count in [200, 1_000, 4_000] {
            let set = &stems()[..count];
            let spacing = PATTERN_M / (count as f32).sqrt();
            let mean = set
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    set.iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i)
                        .map(|(_, b)| (a.x - b.x).hypot(a.z - b.z))
                        .fold(f32::INFINITY, f32::min)
                })
                .sum::<f32>()
                / count as f32;
            assert!(mean > spacing * 0.65, "{count}: {mean} of {spacing}");
        }
    }
}
