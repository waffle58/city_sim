//! Rivers, creeks and canals the player draws: a channel cut along a path, with
//! water that only runs downhill and joins whatever water lies at its ends.
//!
//! The bed is a terrain edit of its own, so undo, roads and lakes see it like
//! any other digging. The water line is worked out once, when it is drawn.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::corridors::{Corridors, Strip, StripKind};
use crate::flow::{FlowIndex, WaterKind};
use crate::ground::Window;
use crate::mapdata::{MapRiver, RiverPoint};
use crate::roads::Roads;
use crate::terrain::{EditSource, Terrain};
use crate::HEIGHT_UNIT;

pub const WIDTH_M: [f32; 2] = [2.0, 120.0];
pub const DEPTH_M: [f32; 2] = [0.4, 12.0];
const MAX_LENGTH_M: f32 = 8_000.0;
/// Banks stand at least this far above the water.
const FREEBOARD_M: f32 = 0.35;
/// Deepest cut through high ground and highest bank across low ground.
const MAX_CUT_M: f32 = 25.0;
const MAX_LEVEE_M: f32 = 3.0;
/// Rise per metre of a cut bank, and fall per metre of a raised one.
const CUT_SLOPE: f32 = 0.65;
const LEVEE_SLOPE: f32 = 0.5;
const LEVEE_TOP_M: f32 = 3.0;
/// How far a river reaches into the water it joins.
const JOIN_M: f32 = 30.0;
/// An outlet keeps the level of its lake over ground at most this much lower,
/// so that the river does not drain the lake at its first step.
const OUTLET_DIP_M: f32 = 0.8;
const OUTLET_M: f32 = 60.0;
/// Narrower beds would fall between the 2 m vertices.
const MIN_HALF_BED_M: f32 = 2.2;
/// Roads must clear the water by this much.
const ROAD_CLEARANCE_M: f32 = 2.0;
/// Narrower rivers are drawn and listed as streams.
const STREAM_M: f32 = 6.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerRiver {
    pub id: u32,
    /// What the player drew, in the order the water runs.
    pub path: Vec<[f32; 2]>,
    pub width: f32,
    pub depth: f32,
    /// The course, ordered downstream.
    pub points: Vec<RiverPoint>,
    /// First and last point of `points` outside the water at the ends.
    pub open: [u32; 2],
    /// Surfaces of the water it leaves and of the water it joins.
    pub source: Option<f32>,
    pub mouth: Option<f32>,
}

/// What a path would become.
#[derive(Clone, Debug)]
pub struct RiverPlan {
    pub river: PlayerRiver,
    pub length: f32,
    /// Fall of the surface from end to end.
    pub fall: f32,
    pub deepest_cut: f32,
    pub highest_levee: f32,
    pub starts_in: Option<WaterKind>,
    pub ends_in: Option<WaterKind>,
    /// Height of the raised bank at each point, 0 where the ground holds the water.
    levee: Vec<f32>,
    cut: Vec<f32>,
}

/// Why a path cannot be a river, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverProblem {
    pub reason: &'static str,
    pub at: [f32; 2],
}

/// All of the player's rivers with what is derived from them.
#[derive(Debug, Default)]
pub struct PlayerRivers {
    pub list: Vec<PlayerRiver>,
    /// The same rivers in the form of the map's own.
    pub courses: Vec<MapRiver>,
    pub(crate) index: FlowIndex,
    corridors: Option<Corridors>,
    /// Bumped with every change.
    pub revision: u32,
}

struct Station {
    at: [f32; 2],
    /// Surface and kind of water already here.
    cover: Option<(f32, WaterKind)>,
    /// Lowest and highest ground across the river.
    low: f32,
    high: f32,
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// A smooth line through all points, with one point about every `spacing` metres.
fn curve(path: &[[f32; 2]], spacing: f32) -> Vec<[f32; 2]> {
    let mut knots: Vec<[f32; 2]> = Vec::with_capacity(path.len());
    for &p in path {
        if knots.last().map_or(true, |&last| distance(last, p) > 1.0) {
            knots.push(p);
        }
    }
    let last = knots.len().saturating_sub(1);
    let direction = |i: usize| {
        let (a, b) = (knots[i.saturating_sub(1)], knots[(i + 1).min(last)]);
        let run = distance(a, b).max(1e-3);
        [(b[0] - a[0]) / run, (b[1] - a[1]) / run]
    };
    let mut fine: Vec<[f32; 2]> = knots.first().copied().into_iter().collect();
    for i in 0..last {
        let (a, b) = (knots[i], knots[i + 1]);
        let run = distance(a, b);
        let (from, to) = (direction(i), direction(i + 1));
        let steps = ((run / 2.0).ceil() as usize).max(1);
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            fine.push([0, 1].map(|k| {
                (2.0 * t3 - 3.0 * t2 + 1.0) * a[k]
                    + (t3 - 2.0 * t2 + t) * run * from[k]
                    + (3.0 * t2 - 2.0 * t3) * b[k]
                    + (t3 - t2) * run * to[k]
            }));
        }
    }
    let length: f32 = fine.windows(2).map(|p| distance(p[0], p[1])).sum();
    let count = ((length / spacing).round() as usize).max(2);
    let gap = length / count as f32;
    let mut out: Vec<[f32; 2]> = fine.first().copied().into_iter().collect();
    let mut walked = 0.0;
    for pair in fine.windows(2) {
        let run = distance(pair[0], pair[1]);
        while out.len() < count && walked + run >= gap * out.len() as f32 {
            let t = (gap * out.len() as f32 - walked) / run.max(1e-6);
            out.push([0, 1].map(|k| pair[0][k] + (pair[1][k] - pair[0][k]) * t));
        }
        walked += run;
    }
    out.extend(fine.last());
    out
}

/// Distance from a line and how far along it, 0 to 1.
fn nearest(a: [f32; 2], b: [f32; 2], x: f32, z: f32) -> (f32, f32) {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let t = ((x - a[0]) * dx + (z - a[1]) * dz) / (dx * dx + dz * dz).max(1e-6);
    let t = t.clamp(0.0, 1.0);
    ((x - a[0] - dx * t).hypot(z - a[1] - dz * t), t)
}

impl PlayerRiver {
    fn half_bed(&self) -> f32 {
        (self.width * 0.5).max(MIN_HALF_BED_M)
    }

    /// [min_x, min_z, max_x, max_z] of the water.
    pub fn bounds(&self) -> [f32; 4] {
        let reach = self.half_bed() + 2.0;
        let mut out = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in &self.points {
            out = [
                out[0].min(p.x - reach),
                out[1].min(p.z - reach),
                out[2].max(p.x + reach),
                out[3].max(p.z + reach),
            ];
        }
        out
    }

    fn covers(&self, x: f32, z: f32, slack: f32) -> bool {
        let reach = self.width * 0.5 + slack;
        self.points
            .windows(2)
            .any(|p| nearest([p[0].x, p[0].z], [p[1].x, p[1].z], x, z).0 <= reach)
    }

    fn course(&self) -> MapRiver {
        MapRiver {
            name: String::new(),
            is_stream: self.width < STREAM_M,
            points: self.points.clone(),
        }
    }
}

impl PlayerRivers {
    pub(crate) fn new(list: Vec<PlayerRiver>, revision: u32) -> Self {
        let courses: Vec<MapRiver> = list.iter().map(PlayerRiver::course).collect();
        let strips: Vec<Strip> = (courses.iter().enumerate())
            .flat_map(|(owner, river)| {
                river.points.windows(2).map(move |p| Strip {
                    kind: StripKind::River { contained: false },
                    a: [p[0].x, p[0].z],
                    b: [p[1].x, p[1].z],
                    y: [p[0].surface_y, p[1].surface_y],
                    half_width: [p[0].width * 0.5, p[1].width * 0.5],
                    depth: p[0].depth,
                    owner: owner as u32,
                })
            })
            .collect();
        PlayerRivers {
            index: FlowIndex::of_rivers(&courses),
            corridors: (!strips.is_empty()).then(|| Corridors::new(strips)),
            list,
            courses,
            revision,
        }
    }

    pub(crate) fn paint(&self, window: &Window, control: &mut [[u8; 4]]) {
        if let Some(corridors) = &self.corridors {
            corridors.paint(window, control);
        }
    }

    /// Raises ground heights to the water in the channels: to a lake, a full
    /// river is as good as ground.
    pub(crate) fn fill(&self, window: &Window, heights: &mut [f32]) {
        let [x0, z0, x1, z1] = window.bounds();
        let texel = window.texel();
        for river in &self.list {
            let [left, top, right, bottom] = river.bounds();
            if left > x1 || right < x0 || top > z1 || bottom < z0 {
                continue;
            }
            let half = river.half_bed();
            let open = &river.points[river.open[0] as usize..=river.open[1] as usize];
            for pair in open.windows(2) {
                let (a, b) = (&pair[0], &pair[1]);
                let first = |low: f32, from: i32| ((low - half) / texel).ceil() as i32 - from;
                let last = |high: f32, from: i32| ((high + half) / texel).floor() as i32 - from;
                let rows = first(a.z.min(b.z), window.z).max(0)
                    ..=last(a.z.max(b.z), window.z).min(window.rows as i32 - 1);
                for row in rows {
                    let cols = first(a.x.min(b.x), window.x).max(0)
                        ..=last(a.x.max(b.x), window.x).min(window.cols as i32 - 1);
                    for col in cols {
                        let x = (window.x + col) as f32 * texel;
                        let z = (window.z + row) as f32 * texel;
                        let (off, t) = nearest([a.x, a.z], [b.x, b.z], x, z);
                        if off <= half {
                            // A little lower, so that a lake still covers its river mouths.
                            let y = a.surface_y + (b.surface_y - a.surface_y) * t - 0.05;
                            let height = &mut heights[row as usize * window.cols + col as usize];
                            *height = height.max(y);
                        }
                    }
                }
            }
        }
    }
}

impl RiverPlan {
    /// The first road that is too low to pass over this river.
    pub fn blocking_road(&self, roads: &Roads, terrain: &Terrain) -> Option<RiverProblem> {
        let reach = self.river.half_bed() + 4.0;
        self.river.points.iter().find_map(|p| {
            let (id, d, _) = roads.closest_segment([p.x, p.z], reach)?;
            let clears = matches!(
                roads.get_segment(id)?.elevation,
                crate::roads::ElevationMode::Fixed { .. }
            ) && roads.height_at_distance(id, d, terrain)
                >= p.surface_y + ROAD_CLEARANCE_M;
            (!clears).then_some(RiverProblem {
                reason: "A road is in the way. Raise it as a bridge first, or go around it.",
                at: [p.x, p.z],
            })
        })
    }

    /// New heights, in raw units, of the vertices the channel changes.
    fn cells(&self, terrain: &Terrain) -> Vec<(u32, u32, f32)> {
        struct Nearest {
            off: f32,
            surface: f32,
            levee: f32,
        }
        let half = self.river.half_bed();
        let points = &self.river.points;
        let (cell, origin) = (terrain.cell_size, terrain.origin);
        let mut found: HashMap<(u32, u32), Nearest> = HashMap::new();
        for (i, pair) in points.windows(2).enumerate() {
            let (a, b) = (&pair[0], &pair[1]);
            let cut = self.cut[i].max(self.cut[i + 1]).max(0.0) + 2.0;
            let levee = self.levee[i].max(self.levee[i + 1]);
            let raised = if levee > 0.0 {
                LEVEE_TOP_M + (levee + FREEBOARD_M) / LEVEE_SLOPE * 1.5
            } else {
                0.0
            };
            let reach = half + (cut / CUT_SLOPE).max(raised);
            let span = |low: f32, high: f32, axis: usize, count: u32| {
                let first = ((low - reach - origin[axis]) / cell).ceil().max(0.0) as u32;
                let last = ((high + reach - origin[axis]) / cell).floor().max(0.0) as u32;
                first..=last.min(count - 1)
            };
            for y in span(a.z.min(b.z), a.z.max(b.z), 1, terrain.rows) {
                for x in span(a.x.min(b.x), a.x.max(b.x), 0, terrain.cols) {
                    let wx = origin[0] + x as f32 * cell;
                    let wz = origin[1] + y as f32 * cell;
                    let (off, t) = nearest([a.x, a.z], [b.x, b.z], wx, wz);
                    if off > reach {
                        continue;
                    }
                    let mix = |a: f32, b: f32| a + (b - a) * t;
                    let here = Nearest {
                        off,
                        surface: mix(a.surface_y, b.surface_y),
                        levee: mix(self.levee[i], self.levee[i + 1]),
                    };
                    let known = found.entry((x, y));
                    let known = known.or_insert(Nearest {
                        off: f32::INFINITY,
                        ..here
                    });
                    if off < known.off {
                        *known = here;
                    }
                }
            }
        }
        let mut out: Vec<(u32, u32, f32)> = found
            .into_iter()
            .filter_map(|((x, y), n)| {
                let ground = terrain.natural_raw_at(x as i32, y as i32) * HEIGHT_UNIT;
                let bank = n.off - half;
                let ceiling = if bank <= 0.0 {
                    n.surface - self.river.depth * (1.0 - (n.off / half).powi(4))
                } else {
                    n.surface + bank * CUT_SLOPE
                };
                let mut height = ground.min(ceiling);
                if n.levee > 0.0 && bank > 0.0 {
                    let rim = n.surface + FREEBOARD_M - (bank - LEVEE_TOP_M).max(0.0) * LEVEE_SLOPE;
                    let (wx, wz) = (origin[0] + x as f32 * cell, origin[1] + y as f32 * cell);
                    if rim > height && terrain.water_flow(wx, wz).is_none() {
                        height = rim;
                    }
                }
                let raw = (height / HEIGHT_UNIT).clamp(0.0, u16::MAX as f32);
                ((height - ground).abs() > 0.01).then_some((x, y, raw))
            })
            .collect();
        out.sort_unstable_by_key(|&(x, y, _)| (y, x));
        out
    }
}

impl Terrain {
    fn station(&self, line: &[[f32; 2]], i: usize, half: f32) -> Station {
        let at = line[i];
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
        let run = distance(a, b).max(1e-3);
        let side = [-(b[1] - a[1]) / run, (b[0] - a[0]) / run];
        let cover = |x, z| {
            self.water_flow(x, z)
                .map(|water| (water.surface_y, water.kind))
        };
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        for off in [-half - 3.0, -half, 0.0, half, half + 3.0] {
            let [x, z] = [at[0] + side[0] * off, at[1] + side[1] * off];
            let ground = self.natural_height_at(x, z);
            if off.abs() <= half {
                high = high.max(ground);
            }
            // Water beside the river holds it as well as a bank would.
            low = low.min(cover(x, z).map_or(ground, |(y, _)| ground.max(y + FREEBOARD_M)));
        }
        Station {
            at,
            cover: cover(at[0], at[1]),
            low,
            high,
        }
    }

    /// The river that a path would give. Water takes the downhill direction,
    /// whichever way the path was drawn.
    pub fn plan_river(
        &self,
        path: &[[f32; 2]],
        width: f32,
        depth: f32,
    ) -> Result<RiverPlan, RiverProblem> {
        let fail = |reason, at| Err(RiverProblem { reason, at });
        let start = path.first().copied().unwrap_or_default();
        if path.iter().flatten().any(|v| !v.is_finite()) || !(width + depth).is_finite() {
            return fail("This path is not valid.", [0.0, 0.0]);
        }
        let width = width.clamp(WIDTH_M[0], WIDTH_M[1]);
        let depth = depth.clamp(DEPTH_M[0], DEPTH_M[1]);
        let drawn: f32 = path.windows(2).map(|p| distance(p[0], p[1])).sum();
        if drawn < width.max(10.0) {
            return fail("This is too short for a river of this width.", start);
        }
        if drawn > MAX_LENGTH_M {
            return fail("A river can be at most 8 km long. Draw it in parts.", start);
        }
        let [x0, z0, x1, z1] = self.extent();
        let spacing = (width * 0.25).clamp(3.0, 12.0);
        let line = curve(path, spacing);
        if let Some(&at) = (line.iter())
            .find(|[x, z]| !(*x > x0 && *x < x1 && *z > z0 && *z < z1))
        {
            return fail("This is outside the city limits.", at);
        }

        let half = width * 0.5;
        let mut stations: Vec<Station> =
            (0..line.len()).map(|i| self.station(&line, i, half)).collect();
        let mut path = path.to_vec();
        // A river needs a little of the water at its ends, not all of it.
        let keep = (JOIN_M / spacing).ceil() as usize;
        let is_wet = |s: &Station| s.cover.is_some();
        let lead = stations.iter().take_while(|s| is_wet(s)).count();
        if lead == stations.len() {
            return fail("There is already water all along here.", start);
        }
        let trail = stations.iter().rev().take_while(|s| is_wet(s)).count();
        stations.truncate(stations.len() - trail.saturating_sub(keep));
        stations.drain(..lead.saturating_sub(keep));
        let (mut lead, mut trail) = (lead.min(keep), trail.min(keep));

        let own = |s: &Station| s.cover.map_or(s.low - FREEBOARD_M, |(y, _)| y);
        let last = stations.len() - 1;
        if own(&stations[0]) < own(&stations[last]) - 0.01 {
            stations.reverse();
            path.reverse();
            std::mem::swap(&mut lead, &mut trail);
        }
        let (source, mouth) = (stations[0].cover, stations[last].cover);
        let open = [lead, last - trail];

        let mut level = f32::INFINITY;
        let lowest: Vec<f32> = stations
            .iter()
            .map(|s| {
                level = level.min(own(s));
                level
            })
            .collect();
        // Looking ahead before averaging keeps the water under every bank.
        const AHEAD: usize = 3;
        let mut surface: Vec<f32> = (0..=last)
            .map(|i| {
                let around = (0..=2 * AHEAD).map(|j| (i + j).saturating_sub(AHEAD) + AHEAD);
                let sum: f32 = around.map(|j| lowest[j.min(last)]).sum();
                sum / (2 * AHEAD + 1) as f32
            })
            .collect();
        if let Some((water, _)) = source {
            for i in 0..=last {
                let run = (i + 1).saturating_sub(open[0]) as f32 * spacing;
                if i >= open[0] && (run > OUTLET_M || own(&stations[i]) < water - OUTLET_DIP_M) {
                    break;
                }
                surface[i] = surface[i].max(water - 0.002 * run);
            }
        }
        if let Some((water, _)) = mouth {
            for (i, y) in surface.iter_mut().enumerate() {
                *y = if i > open[1] { water } else { y.max(water) };
            }
        }

        let cut: Vec<f32> = (stations.iter().zip(&surface))
            .map(|(s, y)| s.high - y)
            .collect();
        let levee: Vec<f32> = (stations.iter().zip(&surface))
            .map(|(s, y)| if is_wet(s) { 0.0 } else { (y + FREEBOARD_M - s.low).max(0.0) })
            .map(|height| if height < 0.05 { 0.0 } else { height })
            .collect();
        for i in open[0]..=open[1] {
            let s = &stations[i];
            if s.cover.is_some_and(|(y, _)| y > surface[i] + 1.0) {
                return fail("The water here stands higher than the river. Start from it, or go around.", s.at);
            }
            if cut[i] > MAX_CUT_M {
                return fail("The ground is too high here. Go around it, or lower it first.", s.at);
            }
            if levee[i] > MAX_LEVEE_M {
                return fail("The ground is too low here to hold the water. Go around it, or raise it first.", s.at);
            }
        }

        let points: Vec<RiverPoint> = (0..=last)
            .map(|i| {
                let (a, b) = (i.saturating_sub(4), (i + 4).min(last));
                let fall = (surface[a] - surface[b]) / ((b - a) as f32 * spacing);
                RiverPoint {
                    x: stations[i].at[0],
                    z: stations[i].at[1],
                    surface_y: surface[i],
                    width,
                    depth,
                    speed: (0.4 + fall.max(0.0).sqrt() * 9.0).min(3.5),
                }
            })
            .collect();
        let most = |values: &[f32]| values.iter().copied().fold(0.0, f32::max);
        Ok(RiverPlan {
            length: points
                .windows(2)
                .map(|p| distance([p[0].x, p[0].z], [p[1].x, p[1].z]))
                .sum(),
            fall: surface[0] - surface[last],
            deepest_cut: most(&cut[open[0]..=open[1]]),
            highest_levee: most(&levee),
            starts_in: source.map(|(_, kind)| kind),
            ends_in: mouth.map(|(_, kind)| kind),
            river: PlayerRiver {
                id: 0,
                path,
                width,
                depth,
                points,
                open: open.map(|i| i as u32),
                source: source.map(|(y, _)| y),
                mouth: mouth.map(|(y, _)| y),
            },
            levee,
            cut,
        })
    }

    /// Cuts the channel and lets the water in. Returns the river's id, which is
    /// `id` while no other river has it: one that comes back keeps its name.
    pub fn create_river(&mut self, plan: RiverPlan, id: Option<u32>) -> u32 {
        let cells = plan.cells(self);
        let mut river = plan.river;
        let mut list = self.rivers.list.clone();
        river.id = id
            .filter(|id| list.iter().all(|river| river.id != *id))
            .unwrap_or_else(|| list.iter().map(|river| river.id).max().unwrap_or(0) + 1);
        let id = river.id;
        self.apply_edit(EditSource::River(id), &cells);
        let bounds = river.bounds();
        list.push(river);
        self.set_rivers(list, bounds);
        id
    }

    /// Takes a river away and gives the ground back.
    pub fn remove_river(&mut self, id: u32) -> Option<PlayerRiver> {
        let mut list = self.rivers.list.clone();
        let index = list.iter().position(|river| river.id == id)?;
        let river = list.remove(index);
        self.revert_source(EditSource::River(id));
        self.set_rivers(list, river.bounds());
        Some(river)
    }

    /// The player's river within `slack` metres of a spot.
    pub fn player_river_at(&self, x: f32, z: f32, slack: f32) -> Option<&PlayerRiver> {
        let mut newest_first = self.rivers.list.iter().rev();
        newest_first.find(|river| river.covers(x, z, slack))
    }

    fn set_rivers(&mut self, list: Vec<PlayerRiver>, changed: [f32; 4]) {
        self.rivers = Arc::new(PlayerRivers::new(list, self.rivers.revision + 1));
        let chunks = self.chunks_in(changed);
        self.touch_chunks(chunks);
        self.revision += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lakes::Hollow;

    const STROKE: EditSource = EditSource::PlayerBrush(1);

    /// A 2 km square that falls 1 m in 50 towards +x, with `extra` metres added.
    fn slope(extra: impl Fn(f32, f32) -> f32) -> Terrain {
        let mut terrain = Terrain::flat(1000, 1000, 2.0, crate::TERRAIN_GROUND_LEVEL);
        let base = terrain.height_at_world(0.0, 0.0);
        let cells: Vec<_> = (0..terrain.rows)
            .flat_map(|y| (0..terrain.cols).map(move |x| (x, y)))
            .map(|(x, y)| {
                let (wx, wz) = (
                    terrain.origin[0] + x as f32 * 2.0,
                    terrain.origin[1] + y as f32 * 2.0,
                );
                (x, y, (base - wx * 0.02 + extra(wx, wz)) / HEIGHT_UNIT)
            })
            .collect();
        terrain.apply_edit(STROKE, &cells);
        terrain
    }

    fn assert_holds_water(terrain: &Terrain, river: &PlayerRiver) {
        for p in &river.points[river.open[0] as usize..=river.open[1] as usize] {
            let depth = p.surface_y - terrain.height_at_world(p.x, p.z);
            assert!(depth > river.depth * 0.4, "{depth} m deep at {} {}", p.x, p.z);
        }
        let falls = river.points.windows(2);
        assert!(falls.clone().all(|p| p[1].surface_y <= p[0].surface_y + 1e-3));
        // No water above the ground beside it.
        for p in falls.skip(3) {
            let (dx, dz) = (p[1].x - p[0].x, p[1].z - p[0].z);
            let run = dx.hypot(dz);
            for side in [-1.0, 1.0] {
                let off = side * (river.half_bed() + 2.5) / run;
                let bank = terrain.height_at_world(p[0].x - dz * off, p[0].z + dx * off);
                assert!(bank > p[0].surface_y - 0.05, "bank {bank} under {}", p[0].surface_y);
            }
        }
    }

    #[test]
    fn a_creek_runs_downhill_whichever_way_it_is_drawn_and_undo_restores_the_ground() {
        let mut terrain = slope(|x, z| (x * 0.07).sin() * 0.6 + (z * 0.05).cos() * 0.5);
        let before = terrain.heights_vec();
        let path = [[400.0, 60.0], [100.0, -40.0], [-300.0, 30.0]];
        let plan = terrain.plan_river(&path, 3.0, 0.8).unwrap();
        assert!(plan.river.points[0].x < -299.0 && plan.fall > 12.0);
        assert!(plan.ends_in.is_none());
        let river = plan.river.clone();
        let id = terrain.create_river(plan, None);
        assert_holds_water(&terrain, &river);
        // The line passes the clicked point.
        let flow = terrain.water_flow(100.0, -40.0).unwrap();
        assert!(flow.kind == WaterKind::Stream && flow.direction[0] > 0.8);
        assert_eq!(terrain.player_river_at(100.0, -39.0, 0.0).unwrap().id, id);
        assert!(terrain.player_river_at(100.0, -30.0, 0.0).is_none());

        assert!(terrain.remove_river(id).is_some() && terrain.remove_river(id).is_none());
        assert_eq!(terrain.heights_vec(), before);
        assert!(terrain.water_flow(100.0, -40.0).is_none());
    }

    #[test]
    fn a_wide_river_cuts_ridges_crosses_dips_and_refuses_mountains() {
        let bump = |x: f32, at: f32, height: f32| height * (-((x - at) / 40.0).powi(2)).exp();
        let mut terrain = slope(|x, _| bump(x, -200.0, 8.0) + bump(x, 200.0, -1.5));
        let path = [[-500.0, 0.0], [0.0, 80.0], [500.0, 0.0]];
        let plan = terrain.plan_river(&path, 30.0, 3.0).unwrap();
        assert!(plan.deepest_cut > 4.0 && plan.deepest_cut < 12.0);
        let river = plan.river.clone();
        terrain.create_river(plan, None);
        assert_holds_water(&terrain, &river);

        let steep = slope(|x, _| bump(x, 0.0, 60.0));
        let problem = steep.plan_river(&path, 30.0, 3.0).unwrap_err();
        assert!(problem.reason.contains("too high") && problem.at[0].abs() < 80.0);
        assert!(steep.plan_river(&[[0.0, 0.0], [3.0, 0.0]], 30.0, 3.0).is_err());
        assert!(steep.plan_river(&[[0.0, 0.0], [5000.0, 0.0]], 30.0, 3.0).is_err());
    }

    #[test]
    fn an_outlet_leaves_its_lake_full_and_rivers_feed_lakes() {
        // A bowl 6 m deep and 60 m wide in the slope.
        let bowl = |x: f32, z: f32| -6.0 * (1.0 - (x.hypot(z) / 60.0).powi(2)).max(0.0);
        let mut terrain = slope(bowl);
        let hollow = Hollow::around(&terrain, [0.0, 0.0]);
        let level = hollow.max_level() - 0.1;
        let lake = terrain.create_lake(&hollow, level).unwrap();

        let plan = terrain.plan_river(&[[0.0, 0.0], [300.0, 20.0]], 4.0, 1.0).unwrap();
        assert_eq!(plan.starts_in, Some(WaterKind::PlayerLake(lake)));
        let outlet = terrain.create_river(plan, None);
        terrain.refresh_lakes();
        let stands = terrain.lakes[0].surface_y();
        assert!((stands - level).abs() < 0.15, "{stands} after {level}");

        let plan = terrain.plan_river(&[[0.0, 0.0], [-300.0, 20.0]], 4.0, 1.0).unwrap();
        assert_eq!(plan.ends_in, Some(WaterKind::PlayerLake(lake)));
        terrain.create_river(plan, None);
        terrain.refresh_lakes();
        let shape = terrain.lakes[0].shape.clone().unwrap();
        assert!(shape.ports.iter().any(|port| port.rate > 0.0 && port.at[0] < 0.0));
        assert!(shape.ports.iter().any(|port| port.rate < 0.0 && port.at[0] > 0.0));

        // The water of the lake is not lost with its outlet.
        terrain.remove_river(outlet);
        terrain.refresh_lakes();
        assert!((terrain.lakes[0].surface_y() - level).abs() < 0.15);
    }

    #[test]
    fn rivers_survive_saving() {
        let mut terrain = slope(|_, _| 0.0);
        let plan = terrain.plan_river(&[[-200.0, 0.0], [200.0, 50.0]], 12.0, 2.0).unwrap();
        let id = terrain.create_river(plan, None);
        let text = serde_json::to_string(&terrain.save_data()).unwrap();
        let mut loaded =
            Terrain::from_save_data(serde_json::from_str(&text).unwrap(), None).unwrap();
        assert_eq!(loaded.rivers.list[0].points, terrain.rivers.list[0].points);
        assert!(loaded.rivers.revision > 0 && loaded.water_flow(0.0, 25.0).is_some());
        assert!(loaded.remove_river(id).is_some());
        assert!(loaded.water_flow(0.0, 25.0).is_none());
    }
}
