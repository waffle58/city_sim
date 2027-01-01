//! Terrain detail finer than the map data: erosion gullies running down the
//! slopes and broken rock on cliffs.
//!
//! The patterns are tiles of random-phase waves computed once. Gullies need a
//! tile per slope direction, and two neighbouring directions are blended.

use crate::ground::Window;

const SIDE: usize = 512;
const DIRECTIONS: usize = 8;
/// Levels (2, 4 and 8 m texels) fine enough to show any of it.
const LEVELS: usize = 3;

pub(crate) struct Detail {
    /// Per level: each texel's value in every direction's tile, then in the
    /// rock tile. Kept together because one height reads three of them.
    levels: Vec<Vec<[f32; DIRECTIONS + 1]>>,
}

/// Sum of tileable plane waves `(cycles_x, cycles_z, phase, amplitude)`.
fn waves(list: &[(f32, f32, f32, f32)]) -> Vec<f32> {
    let turn = std::f32::consts::TAU;
    let mut out = vec![0.0f32; SIDE * SIDE];
    for &(kx, kz, phase, amplitude) in list {
        let column: Vec<[f32; 2]> = (0..SIDE)
            .map(|x| {
                let angle = turn * kx * x as f32 / SIDE as f32;
                [angle.cos(), angle.sin()]
            })
            .collect();
        for (z, row) in out.chunks_exact_mut(SIDE).enumerate() {
            let angle = turn * (kz * z as f32 / SIDE as f32 + phase);
            let (cos, sin) = (angle.cos() * amplitude, angle.sin() * amplitude);
            for (value, c) in row.iter_mut().zip(&column) {
                *value += c[0] * cos - c[1] * sin;
            }
        }
    }
    out
}

/// Folds the waves into creases: sharp valley lines between rounded ridges.
fn creased(mut tile: Vec<f32>) -> Vec<f32> {
    let power = tile.iter().map(|v| v * v).sum::<f32>() / tile.len() as f32;
    let scale = 1.0 / power.sqrt().max(1e-6);
    tile.iter_mut().for_each(|v| {
        let fold = (*v * scale * *v * scale + 0.04).sqrt();
        // Rare high crests are held down so no spikes appear.
        *v = fold / (1.0 + 0.3 * fold);
    });
    let mean = tile.iter().sum::<f32>() / tile.len() as f32;
    tile.iter_mut().for_each(|v| *v -= mean);
    tile
}

/// Half the resolution through a wrapping [1 2 1] filter.
fn halved(tile: &[f32], side: usize) -> Vec<f32> {
    let half = side / 2;
    let mut out = Vec::with_capacity(half * half);
    for z in 0..half {
        for x in 0..half {
            let mut sum = 0.0;
            for (dz, wz) in [(side - 1, 0.25), (0, 0.5), (1, 0.25)] {
                for (dx, wx) in [(side - 1, 0.25), (0, 0.5), (1, 0.25)] {
                    sum += tile[(z * 2 + dz) % side * side + (x * 2 + dx) % side] * wz * wx;
                }
            }
            out.push(sum);
        }
    }
    out
}

fn smoothstep(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Direction of a slope in half turns (0..1, opposite directions equal).
#[inline]
fn half_turns(x: f32, z: f32) -> f32 {
    // A polynomial arctangent is plenty for choosing between eight tiles, and
    // without branches the compiler can work on several slopes at once.
    let (ax, az) = (x.abs(), z.abs());
    let ratio = ax.min(az) / ax.max(az).max(1e-9);
    let angle = ratio * (0.3095 - 0.0611 * ratio * ratio);
    let angle = if az > ax { 0.5 - angle } else { angle };
    if x * z < 0.0 { 1.0 - angle } else { angle }
}

impl Detail {
    pub fn new() -> Self {
        let random = |a: usize, b: u64| crate::random::unit_random(0x5EED, a as u64, b);
        let period = SIDE as f32 * crate::TERRAIN_CELL_SIZE;
        let mut tiles: Vec<Vec<f32>> = (0..DIRECTIONS)
            .map(|direction| {
                let angle = std::f32::consts::PI * direction as f32 / DIRECTIONS as f32;
                let (sin, cos) = angle.sin_cos();
                let list: Vec<_> = (0..56)
                    .map(|i| {
                        let seed = direction * 64 + i;
                        // Wavelength across the slope; folding halves it.
                        let length = 15.0 * (3.6f32).powf(random(seed, 0));
                        let across = period / length;
                        let down = across * 0.3 * (random(seed, 1) * 2.0 - 1.0);
                        (
                            (cos * down - sin * across).round(),
                            (sin * down + cos * across).round(),
                            random(seed, 2),
                            length,
                        )
                    })
                    .collect();
                creased(waves(&list))
            })
            .collect();
        let rock: Vec<_> = (0..90)
            .map(|i| {
                let seed = 1000 + i;
                let length = 9.0 * (5.0f32).powf(random(seed, 0));
                let (sin, cos) = (std::f32::consts::TAU * random(seed, 1)).sin_cos();
                let cycles = period / length;
                (
                    (cos * cycles).round(),
                    (sin * cycles).round(),
                    random(seed, 2),
                    length,
                )
            })
            .collect();
        tiles.push(creased(waves(&rock)));

        let mut levels = vec![tiles];
        for level in 1..LEVELS {
            let side = SIDE >> (level - 1);
            levels.push(levels[level - 1].iter().map(|t| halved(t, side)).collect());
        }
        let interleave = |tiles: &Vec<Vec<f32>>| {
            (0..tiles[0].len())
                .map(|i| std::array::from_fn(|tile| tiles[tile][i]))
                .collect()
        };
        Detail {
            levels: levels.iter().map(interleave).collect(),
        }
    }

    pub fn levels(&self) -> u32 {
        LEVELS as u32
    }

    /// Writes `base` plus detail into `out`. `base` covers the window grown by
    /// one texel.
    pub fn apply(&self, window: &Window, base: &[f32], sea: Option<f32>, out: &mut [f32]) {
        let tile = &self.levels[window.level as usize];
        let side = SIDE >> window.level;
        let mask = side as i32 - 1;
        let stride = window.cols + 2;
        let inverse = 0.5 / window.texel();
        let shore = sea.unwrap_or(f32::NEG_INFINITY);
        // Per column: strength of gullies and of rock, and the slope's direction.
        let mut strengths = vec![[0.0f32; 2]; window.cols];
        let mut turns = vec![0.0f32; window.cols];
        for (z, line) in out.chunks_exact_mut(window.cols).enumerate() {
            let above = &base[z * stride + 1..][..window.cols];
            let middle = &base[(z + 1) * stride..][..stride];
            let (left, right) = (&middle[..window.cols], &middle[2..][..window.cols]);
            let middle = &middle[1..][..window.cols];
            let below = &base[(z + 2) * stride + 1..][..window.cols];
            for (x, (strength, turn)) in strengths.iter_mut().zip(&mut turns).enumerate() {
                let gx = (right[x] - left[x]) * inverse;
                let gz = (below[x] - above[x]) * inverse;
                let slope = (gx * gx + gz * gz).sqrt();
                // Beaches and the sea bed stay smooth.
                let dry = ((middle[x] - shore - 0.5) * 0.25).clamp(0.0, 1.0);
                *strength = [
                    1.3 * smoothstep(0.10, 0.65, slope) * dry,
                    (0.08 + 1.8 * smoothstep(0.75, 1.4, slope)) * dry,
                ];
                *turn = half_turns(gx, gz) * DIRECTIONS as f32;
            }
            let row = &tile[((window.z + z as i32) & mask) as usize * side..][..side];
            for (x, height) in line.iter_mut().enumerate() {
                let values = &row[((window.x + x as i32) & mask) as usize];
                let [gullies, rock] = strengths[x];
                let first = turns[x] as usize;
                let blend = turns[x] - first as f32;
                let (a, b) = (
                    values[first % DIRECTIONS],
                    values[(first + 1) % DIRECTIONS],
                );
                *height =
                    middle[x] + (a + (b - a) * blend) * gullies + values[DIRECTIONS] * rock;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_directions_cover_half_a_turn() {
        for i in 0..64 {
            let angle = std::f32::consts::PI * (i as f32 + 0.5) / 64.0;
            for sign in [1.0, -1.0] {
                let got = half_turns(angle.cos() * sign, angle.sin() * sign);
                let error = (got - (i as f32 + 0.5) / 64.0).abs();
                assert!(error < 0.01, "angle {i}: {got}");
            }
        }
    }

    #[test]
    fn detail_leaves_flats_nearly_untouched_and_marks_slopes() {
        let detail = Detail::new();
        let window = Window {
            level: 0,
            x: 40,
            z: -90,
            cols: 128,
            rows: 128,
        };
        let spread = |grade: f32| {
            let base: Vec<f32> = (0..130 * 130)
                .map(|i| 700.0 + (i % 130) as f32 * 2.0 * grade)
                .collect();
            let mut out = vec![0.0; window.len()];
            detail.apply(&window, &base, Some(500.0), &mut out);
            out.iter()
                .enumerate()
                .map(|(i, h)| (h - base[(i / 128 + 1) * 130 + i % 128 + 1]).abs())
                .fold(0.0, f32::max)
        };
        assert!(spread(0.0) < 0.25, "flat: {}", spread(0.0));
        assert!((0.6..3.0).contains(&spread(0.6)), "slope: {}", spread(0.6));
    }
}
