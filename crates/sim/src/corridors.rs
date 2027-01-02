//! Rivers and roads as strips on the ground: a spatial index over their
//! segments, how they shape the terrain under them, and how they paint it.

use std::mem::discriminant;

use crate::ground::Window;

/// Index cell size in metres; windows larger than a few hundred cells scan
/// every segment instead.
const CELL_M: f32 = 128.0;
const MAX_INDEXED_CELLS: i64 = 1024;
/// Farthest distance from a strip's edge at which it still changes anything.
const REACH_M: f32 = 14.0;
/// Gap between a road surface and the ground under it.
pub const ROAD_CLEARANCE_M: f32 = 0.08;
/// Ribbons reach this far past the mapped bank, where the ground hides them.
pub const RIVER_OVERLAP_M: f32 = 1.6;

/// Rise of a river bank per metre from the water's edge, in and out of water.
const BANK_SLOPE: f32 = 0.5;
/// Banks are raised at most this far above the water.
const RIM_M: f32 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripKind {
    /// `contained` is false where the water runs into the sea, a lake or
    /// another river, so no bank may be raised across it.
    River {
        contained: bool,
    },
    /// The edge of a lake or island.
    Shore,
    PavedRoad,
    /// A deck above the ground, which is only cut where it would bury it.
    Bridge,
    /// Painted on the ground rather than drawn as a mesh.
    Track,
    /// A player's road: it grades the terrain itself and only paints here.
    BuiltRoad {
        paved: bool,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Strip {
    pub kind: StripKind,
    pub a: [f32; 2],
    pub b: [f32; 2],
    /// Surface heights at both ends.
    pub y: [f32; 2],
    pub half_width: [f32; 2],
    /// Water depth at the centre; 0 for roads.
    pub depth: f32,
    /// Index of the river or road this belongs to, to tell joining ones apart.
    pub owner: u32,
}

/// Closest approach of a texel to a strip.
#[derive(Clone, Copy)]
struct Near {
    distance: f32,
    half_width: f32,
    y: f32,
}

fn smoothstep(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Share of a texel covered by a strip of the given half width.
fn coverage(distance: f32, half_width: f32, texel: f32) -> f32 {
    let half = texel * 0.5;
    let overlap = (distance + half).min(half_width) - (distance - half).max(-half_width);
    (overlap / texel).clamp(0.0, 1.0)
}

impl Strip {
    fn max_half(&self) -> f32 {
        self.half_width[0].max(self.half_width[1])
    }

    fn closest(&self, x: f32, z: f32) -> Near {
        let along = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        let to = [x - self.a[0], z - self.a[1]];
        let squared = (along[0] * along[0] + along[1] * along[1]).max(1e-6);
        let t = ((to[0] * along[0] + to[1] * along[1]) / squared).clamp(0.0, 1.0);
        Near {
            distance: (to[0] - along[0] * t).hypot(to[1] - along[1] * t),
            half_width: self.half_width[0] + (self.half_width[1] - self.half_width[0]) * t,
            y: self.y[0] + (self.y[1] - self.y[0]) * t,
        }
    }

    /// Visit the texels within `reach` of the strip's edge.
    fn visit(&self, window: &Window, reach: f32, mut each: impl FnMut(usize, Near)) {
        let reach = self.max_half() + reach;
        let texel = window.texel();
        let range = |a: f32, b: f32, first: i32, count: usize| {
            let low = ((a.min(b) - reach) / texel).ceil() as i64 - first as i64;
            let high = ((a.max(b) + reach) / texel).floor() as i64 - first as i64;
            (low.max(0), high.min(count as i64 - 1))
        };
        let (x0, x1) = range(self.a[0], self.b[0], window.x, window.cols);
        let (z0, z1) = range(self.a[1], self.b[1], window.z, window.rows);
        let along = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        let inverse = 1.0 / (along[0] * along[0] + along[1] * along[1]).max(1e-6);
        for z in z0..=z1 {
            let dz = (window.z + z as i32) as f32 * texel - self.a[1];
            for x in x0..=x1 {
                let dx = (window.x + x as i32) as f32 * texel - self.a[0];
                let t = ((dx * along[0] + dz * along[1]) * inverse).clamp(0.0, 1.0);
                let (ex, ez) = (dx - along[0] * t, dz - along[1] * t);
                let squared = ex * ex + ez * ez;
                if squared <= reach * reach {
                    each(
                        z as usize * window.cols + x as usize,
                        Near {
                            distance: squared.sqrt(),
                            half_width: self.half_width[0]
                                + (self.half_width[1] - self.half_width[0]) * t,
                            y: self.y[0] + (self.y[1] - self.y[0]) * t,
                        },
                    );
                }
            }
        }
    }
}

/// Strips with a uniform grid over them.
#[derive(Debug, Default)]
pub struct Corridors {
    strips: Vec<Strip>,
    origin: [i32; 2],
    size: [i32; 2],
    /// Cell `i` lists `entries[starts[i]..starts[i + 1]]`.
    starts: Vec<u32>,
    entries: Vec<u32>,
    /// Every strip, widest first, for windows too large for the grid.
    by_width: Vec<u32>,
}

/// The level a river floor, bank or road bed asks for at one texel.
#[derive(Clone, Copy)]
struct Bed {
    weight: f32,
    y: f32,
}

impl Corridors {
    pub fn new(strips: Vec<Strip>) -> Self {
        let strips: Vec<Strip> = strips
            .into_iter()
            .filter(|s| {
                let values = [
                    s.a[0],
                    s.a[1],
                    s.b[0],
                    s.b[1],
                    s.y[0],
                    s.y[1],
                    s.half_width[0],
                    s.half_width[1],
                ];
                values.iter().all(|v| v.is_finite() && v.abs() < 1e6)
            })
            .collect();
        if strips.is_empty() {
            return Self::default();
        }
        let cell = |v: f32| (v / CELL_M).floor() as i32;
        let bounds = |s: &Strip| {
            let reach = s.max_half() + REACH_M;
            [
                cell(s.a[0].min(s.b[0]) - reach),
                cell(s.a[1].min(s.b[1]) - reach),
                cell(s.a[0].max(s.b[0]) + reach),
                cell(s.a[1].max(s.b[1]) + reach),
            ]
        };
        let (mut low, mut high) = ([i32::MAX; 2], [i32::MIN; 2]);
        for s in &strips {
            let [x0, z0, x1, z1] = bounds(s);
            low = [low[0].min(x0), low[1].min(z0)];
            high = [high[0].max(x1), high[1].max(z1)];
        }
        let size = [high[0] - low[0] + 1, high[1] - low[1] + 1];
        let cells = |s: &Strip| {
            let [x0, z0, x1, z1] = bounds(s);
            (z0..=z1)
                .flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
                .map(|(x, z)| ((z - low[1]) * size[0] + x - low[0]) as usize)
        };
        let mut starts = vec![0u32; (size[0] as usize) * size[1] as usize + 1];
        for s in &strips {
            cells(s).for_each(|c| starts[c + 1] += 1);
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut next = starts.clone();
        let mut entries = vec![0; *starts.last().expect("grid has cells") as usize];
        for (i, s) in strips.iter().enumerate() {
            cells(s).for_each(|c| {
                entries[next[c] as usize] = i as u32;
                next[c] += 1;
            });
        }
        let mut by_width: Vec<u32> = (0..strips.len() as u32).collect();
        by_width.sort_by(|&a, &b| {
            let width = |i: u32| strips[i as usize].max_half();
            width(b).total_cmp(&width(a))
        });
        Corridors {
            by_width,
            strips,
            origin: low,
            size,
            starts,
            entries,
        }
    }

    /// The lowest bed or surface of the strips that may reach into a window.
    pub(crate) fn lowest_near(&self, window: &Window) -> Option<f32> {
        let strips = self.near(window, 0.0).into_iter();
        strips.map(|s| s.y[0].min(s.y[1]) - s.depth - 0.5).reduce(f32::min)
    }

    /// Strips at least `width` metres wide that may reach into a window. Every
    /// result is merged with order-independent operations, so neither order nor
    /// repeats matter.
    fn near(&self, window: &Window, width: f32) -> Vec<&Strip> {
        if self.strips.is_empty() {
            return Vec::new();
        }
        let margin = window.texel();
        let [x0, z0, x1, z1] = window.bounds();
        let cell = |v: f32, axis: usize| {
            ((v / CELL_M).floor() as i32 - self.origin[axis]).clamp(0, self.size[axis] - 1)
        };
        let (cx0, cx1) = (cell(x0 - margin, 0), cell(x1 + margin, 0));
        let (cz0, cz1) = (cell(z0 - margin, 1), cell(z1 + margin, 1));
        if (cx1 - cx0 + 1) as i64 * (cz1 - cz0 + 1) as i64 > MAX_INDEXED_CELLS {
            return self
                .by_width
                .iter()
                .map(|&i| &self.strips[i as usize])
                .take_while(|s| s.max_half() * 2.0 >= width)
                .filter(|s| {
                    let reach = s.max_half() + REACH_M + margin;
                    s.a[0].min(s.b[0]) - reach <= x1
                        && s.a[0].max(s.b[0]) + reach >= x0
                        && s.a[1].min(s.b[1]) - reach <= z1
                        && s.a[1].max(s.b[1]) + reach >= z0
                })
                .collect();
        }
        let mut ids: Vec<u32> = Vec::new();
        for z in cz0..=cz1 {
            for x in cx0..=cx1 {
                let c = (z * self.size[0] + x) as usize;
                ids.extend(&self.entries[self.starts[c] as usize..self.starts[c + 1] as usize]);
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter()
            .map(|i| &self.strips[i as usize])
            .filter(|s| s.max_half() * 2.0 >= width)
            .collect()
    }

    /// Surface of a river wider than `width` at a point on its water, leaving
    /// out the river `owner`.
    pub(crate) fn wider_river(&self, x: f32, z: f32, width: f32, owner: u32) -> Option<f32> {
        if self.strips.is_empty() {
            return None;
        }
        let cell = [x, z].map(|v| (v / CELL_M).floor() as i32);
        let (cx, cz) = (cell[0] - self.origin[0], cell[1] - self.origin[1]);
        if cx < 0 || cz < 0 || cx >= self.size[0] || cz >= self.size[1] {
            return None;
        }
        let c = (cz * self.size[0] + cx) as usize;
        self.entries[self.starts[c] as usize..self.starts[c + 1] as usize]
            .iter()
            .map(|&i| &self.strips[i as usize])
            .filter(|s| {
                matches!(s.kind, StripKind::River { .. })
                    && s.owner != owner
                    && s.max_half() * 2.0 > width
            })
            .find_map(|s| {
                let near = s.closest(x, z);
                (near.distance < near.half_width).then_some(near.y)
            })
    }

    /// Cut river channels, hold their banks and lay road beds into a window of
    /// heights. Fine levels get the real cross-section; where a strip is
    /// narrower than a texel the ground is only kept below its surface.
    pub(crate) fn shape(&self, window: &Window, heights: &mut [f32]) {
        let texel = window.texel();
        let detailed = window.level <= 1;
        // Strips narrower than this share of a texel leave no trace.
        let (river_share, road_share) = (0.2, 0.35);
        let narrowest = if window.level <= 2 {
            0.0
        } else {
            texel * river_share
        };
        let near = self.near(window, narrowest);
        if near.is_empty() {
            return;
        }
        // Diagonal texel corners around a narrow strip must drop with it.
        let widen = if window.level == 0 { 0.0 } else { texel * 0.7 };
        let mut raised = heights.to_vec();
        let mut lowered = heights.to_vec();
        let mut ceiling = vec![f32::INFINITY; heights.len()];
        let mut beds = vec![
            Bed {
                weight: 0.0,
                y: 0.0
            };
            heights.len()
        ];
        // A texel follows only the closest segment of each river or road. On a
        // steep one the others would cut stairs into it.
        let mut closest: Vec<Option<(Near, &Strip)>> = vec![None; heights.len()];
        let mut touched: Vec<usize> = Vec::new();
        for course in near.chunk_by(|a, b| a.owner == b.owner && discriminant(&a.kind) == discriminant(&b.kind)) {
            let kind = course[0].kind;
            let max_half = course.iter().map(|s| s.max_half()).fold(0.0, f32::max);
            let wide_enough = |share: f32| max_half * 2.0 >= texel * share;
            let mut gather = |reach: f32| {
                for &strip in course {
                    strip.visit(window, reach + widen, |i, n| match &mut closest[i] {
                        Some((old, _)) if old.distance <= n.distance => {}
                        slot => {
                            if slot.is_none() {
                                touched.push(i);
                            }
                            *slot = Some((n, strip));
                        }
                    });
                }
                touched
                    .drain(..)
                    .filter_map(|i| closest[i].take().map(|(n, strip)| (i, n, strip)))
                    .collect::<Vec<_>>()
            };
            match kind {
                StripKind::River { .. } if detailed || wide_enough(river_share) => {
                    // Texels of 8 m and more cannot show how a bank eases out.
                    let widest = if detailed { REACH_M } else { 0.0 };
                    for (i, n, strip) in gather(widest) {
                        let ground = heights[i];
                        let edge = (n.distance - widen).max(0.0) - n.half_width;
                        let fills =
                            detailed && strip.kind == (StripKind::River { contained: true });
                        if edge <= 0.0 {
                            let across = 1.0 + edge / n.half_width.max(0.1);
                            let round = n.y - 0.2 - strip.depth * (1.0 - across * across);
                            // One straight slope through the waterline: the
                            // lattice would show any bend there as teeth.
                            let bed = if detailed {
                                round.max(n.y - 0.2 + edge * BANK_SLOPE)
                            } else {
                                round
                            };
                            ceiling[i] = ceiling[i].min(bed);
                            if fills {
                                raised[i] = raised[i].max(bed);
                            }
                        } else if detailed {
                            // Ease from the water's edge into the untouched ground.
                            let bank = REACH_M.min(7.0 + n.half_width);
                            let hold = 1.0 - smoothstep(3.0, bank, edge);
                            let slope = n.y - 0.2 + edge * BANK_SLOPE;
                            let cut = (slope - ground).min(0.0);
                            lowered[i] = lowered[i].min(ground + cut * hold);
                            if fills {
                                let fill = (slope.min(n.y + RIM_M) - ground).max(0.0);
                                raised[i] = raised[i].max(ground + fill * hold);
                            }
                        }
                    }
                }
                StripKind::PavedRoad | StripKind::Track if window.level <= 2 => {
                    let paved = kind == StripKind::PavedRoad;
                    // Two metres of lattice past the shoulder keep its edge buried.
                    let (shoulder, bank) = if paved { (3.0, 6.0) } else { (0.5, 3.5) };
                    let drop = if paved { ROAD_CLEARANCE_M } else { 0.0 };
                    // Wide beds cut deeper into a hillside, so they ease out further.
                    let bank = if max_half > 10.0 { REACH_M - shoulder } else { bank };
                    for (i, n, _) in gather(shoulder + bank) {
                        let flat = n.half_width + shoulder + widen * 0.5;
                        let bed = Bed {
                            weight: 1.0 - smoothstep(flat, flat + bank, n.distance),
                            y: n.y - drop,
                        };
                        let old = &mut beds[i];
                        if (bed.weight, -bed.y) > (old.weight, -old.y) {
                            *old = bed;
                        }
                    }
                }
                StripKind::Bridge if window.level <= 2 => {
                    for (i, n, _) in gather(8.0) {
                        let edge = (n.distance - n.half_width - 1.5 - widen).max(0.0);
                        ceiling[i] = ceiling[i].min(n.y - 0.3 + edge);
                    }
                }
                StripKind::PavedRoad | StripKind::Bridge if wide_enough(road_share) => {
                    for (i, n, _) in gather(0.0) {
                        ceiling[i] = ceiling[i].min(n.y - ROAD_CLEARANCE_M - texel * 0.01);
                    }
                }
                _ => {}
            }
        }
        for (i, height) in heights.iter_mut().enumerate() {
            // Where one river's bank meets another's channel the channel wins.
            let bank = if lowered[i] < *height {
                lowered[i]
            } else {
                raised[i]
            };
            let shaped = bank.min(ceiling[i]);
            *height = shaped + (beds[i].y - shaped) * beds[i].weight;
        }
    }

    /// Paint the surface control (RGBA: track, river bank, paved shoulder,
    /// cleared ground) of a window, keeping the strongest value per texel.
    pub fn paint(&self, window: &Window, control: &mut [[u8; 4]]) {
        let texel = window.texel();
        // Thinner strips would leave no mark at this resolution.
        for strip in self.near(window, texel * 0.12) {
            strip.visit(window, 6.0 + texel * 0.5, |i, n| {
                let covered = |extra: f32| coverage(n.distance, n.half_width + extra, texel);
                let weights = match strip.kind {
                    StripKind::River { .. } => {
                        let bank = (n.half_width * 0.5).clamp(1.5, 5.0);
                        let gravel = if texel > bank {
                            covered(bank * 0.5)
                        } else {
                            1.0 - smoothstep(0.3, bank + 0.3, n.distance - n.half_width)
                        };
                        [0.0, gravel, 0.0, covered(1.5)]
                    }
                    StripKind::Shore if texel > 5.0 => [0.0, covered(0.0), 0.0, covered(0.0)],
                    StripKind::Shore => {
                        let gravel = 1.0 - smoothstep(0.5, 5.0, n.distance);
                        [0.0, gravel, 0.0, coverage(n.distance, 2.0, texel)]
                    }
                    StripKind::PavedRoad => [0.0, 0.0, covered(1.8), covered(3.0)],
                    StripKind::Bridge => [0.0, 0.0, 0.0, covered(2.0)],
                    StripKind::Track => [covered(0.0), 0.0, 0.0, covered(1.0)],
                    StripKind::BuiltRoad { paved: true } => [0.0, 0.0, covered(1.5), covered(2.5)],
                    StripKind::BuiltRoad { paved: false } => [covered(0.0), 0.0, 0.0, covered(1.5)],
                };
                for (old, new) in control[i].iter_mut().zip(weights) {
                    *old = (*old).max((new * 255.0 + 0.5) as u8);
                }
            });
        }
    }

    /// Marks the texels under paved map roads, whose meshes cannot move.
    pub(crate) fn paved(&self, window: &Window) -> Vec<bool> {
        let mut mask = vec![false; window.len()];
        for strip in self.near(window, 0.0) {
            if strip.kind == StripKind::PavedRoad {
                strip.visit(window, 1.5, |i, n| {
                    mask[i] |= n.distance <= n.half_width + 1.5;
                });
            }
        }
        mask
    }

    /// Closeness to a river, 1 at its edge and 0 from `reach` metres on.
    pub fn river_influence(&self, window: &Window, reach: f32) -> Vec<f32> {
        let mut out = vec![0.0f32; window.len()];
        let wide = Window {
            x: window.x - (reach / window.texel()).ceil() as i32,
            z: window.z - (reach / window.texel()).ceil() as i32,
            cols: window.cols + 2 * (reach / window.texel()).ceil() as usize,
            rows: window.rows + 2 * (reach / window.texel()).ceil() as usize,
            ..*window
        };
        for strip in self.near(&wide, 0.0) {
            if matches!(strip.kind, StripKind::River { .. }) {
                // Small streams carry a thinner band of riverside trees.
                let reach = reach * (strip.max_half() / 6.0).clamp(0.25, 1.0);
                strip.visit(window, reach, |i, n| {
                    let edge = (n.distance - n.half_width).max(0.0);
                    out[i] = out[i].max(1.0 - edge / reach);
                });
            }
        }
        out
    }
}
