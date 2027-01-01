//! Lakes read from the heightmap, and rivers and roads read from a splines
//! file, turned into map features with their beds carved into the ground.

use std::path::Path;

use crate::mapdata::{MapLake, MapRiver, MapRoad, RiverPoint, RoadClass};
use crate::ocean::{component, neighbourhood, neighbours};

const LAKE_DEPTH_M: f32 = 3.0;
/// How far river water lies below the lowest ground beside it.
const RIVER_FREEBOARD_M: f32 = 0.6;
/// Distance between the points of imported rivers and roads.
const FEATURE_SPACING_M: f32 = 12.0;
const RIVER_MIN_DEPTH_M: f32 = 3.0;
const RIVER_MAX_DEPTH_M: f32 = 10.0;
/// A river line this far below the ground has strayed out of its valley.
const RIVER_MAX_CUT_M: f32 = 10.0;

/// A mapped river, stream or road as image-pixel points, with its width in
/// metres.
#[derive(Clone)]
pub(crate) struct Spline {
    pub name: String,
    pub kind: SplineKind,
    pub points: Vec<[f32; 2]>,
    pub width_m: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SplineKind {
    River,
    Stream,
    Road { class: RoadClass, is_bridge: bool },
}

impl Spline {
    pub fn is_water(&self) -> bool {
        !matches!(self.kind, SplineKind::Road { .. })
    }
}

/// Flat areas ringed by higher ground, one pixel list per lake.
pub(crate) fn find_lakes(
    data: &[f32],
    width: usize,
    height: usize,
    ocean: &[bool],
    flat_tolerance: f32,
) -> Vec<Vec<usize>> {
    let (low, high) = data
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    let step = (high - low) * 0.0045;
    // The lowest value is flat sea or background, never a lake.
    // Flat across 5×5 pixels, which thin contour bands on slopes rarely are.
    let broad: Vec<bool> = {
        let lows = neighbourhood(data, width, height, f32::min);
        let lows = neighbourhood(&lows, width, height, f32::min);
        let highs = neighbourhood(data, width, height, f32::max);
        let highs = neighbourhood(&highs, width, height, f32::max);
        lows.iter()
            .zip(&highs)
            .map(|(a, b)| b - a <= flat_tolerance)
            .collect()
    };
    let smallest = (data.len() / 100_000).max(100);
    let mut seen = ocean.to_vec();
    seen.resize(data.len(), false);
    let mut lakes = Vec::new();
    for start in 0..data.len() {
        if seen[start] || !broad[start] || data[start] <= low {
            continue;
        }
        let value = data[start];
        let area = component(start, width, height, &mut seen, |i| {
            (data[i] - value).abs() <= flat_tolerance
        });
        if area.len() < smallest || area.iter().filter(|&&i| broad[i]).count() * 10 < area.len() * 3
        {
            continue;
        }
        let (mut rim, mut higher, mut lower, mut coastal) = (0, 0, 0, false);
        for &i in &area {
            for n in neighbours(i, width, height).into_iter().flatten() {
                coastal |= ocean.get(n) == Some(&true);
                if (data[n] - value).abs() > flat_tolerance {
                    rim += 1;
                    higher += usize::from(data[n] > value);
                    lower += usize::from(data[n] < value - step);
                }
            }
        }
        if !coastal && rim > 0 && higher * 100 >= rim * 65 && lower * 20 <= rim {
            lakes.push(area);
        }
    }
    absorb_shelves(data, width, height, ocean, step, lakes)
}

/// Stitched source tiles can leave one side of a lake a shade lower, which
/// would show as a straight-edged shore. Ground just below a lake belongs to it.
fn absorb_shelves(
    data: &[f32],
    width: usize,
    height: usize,
    ocean: &[bool],
    step: f32,
    mut lakes: Vec<Vec<usize>>,
) -> Vec<Vec<usize>> {
    lakes.sort_by(|a, b| data[b[0]].total_cmp(&data[a[0]]));
    let mut taken = ocean.to_vec();
    taken.resize(data.len(), false);
    let mut merged = Vec::new();
    for mut lake in lakes {
        let value = data[lake[0]];
        if taken[lake[0]] {
            continue;
        }
        let mut seen = taken.clone();
        for &i in &lake {
            seen[i] = true;
        }
        let low_enough = |i: usize| data[i] <= value && data[i] >= value - step;
        let mut shelves = Vec::new();
        for &i in &lake {
            for n in neighbours(i, width, height).into_iter().flatten() {
                if !seen[n] && low_enough(n) {
                    shelves.extend(component(n, width, height, &mut seen, low_enough));
                }
            }
        }
        // More than the lake itself is an open plain, not a shelf.
        if shelves.len() <= lake.len() {
            lake.extend(shelves);
        }
        for &i in &lake {
            taken[i] = true;
        }
        merged.push(lake);
    }
    merged
}

/// Rivers, streams and roads from `<name>_splines.csv` beside the heightmap.
/// Ditches are excluded because they are usually road or drainage features
/// rather than visible natural watercourses.
pub(crate) fn load_splines(heightmap: &Path) -> Vec<Spline> {
    let Some(stem) = heightmap.file_stem().and_then(|s| s.to_str()) else {
        return Vec::new();
    };
    let shorter = stem.rsplit_once('_').map(|(head, _)| head);
    [Some(stem), shorter]
        .into_iter()
        .flatten()
        .find_map(|name| {
            let path = heightmap.with_file_name(format!("{name}_splines.csv"));
            std::fs::read_to_string(path).ok()
        })
        .map_or_else(Vec::new, |text| parse_splines(&text))
}

fn spline_kind(name: &str, is_bridge: bool) -> Option<SplineKind> {
    let class = match name.trim_end_matches("_link") {
        "river" => return Some(SplineKind::River),
        "stream" => return Some(SplineKind::Stream),
        "motorway" | "trunk" | "primary" => RoadClass::Trunk,
        "secondary" => RoadClass::Secondary,
        "tertiary" => RoadClass::Tertiary,
        "unclassified" | "road" => RoadClass::Unclassified,
        "residential" => RoadClass::Residential,
        "service" => RoadClass::Service,
        "track" => RoadClass::Track,
        "rail" => RoadClass::Rail,
        _ => return None,
    };
    Some(SplineKind::Road { class, is_bridge })
}

fn parse_splines(text: &str) -> Vec<Spline> {
    let mut lines = text.lines().map(split_csv);
    let header = lines.next().unwrap_or_default();
    let column = |name: &str| header.iter().position(|h| h.trim() == name);
    let (Some(id), Some(kind), Some(x), Some(y)) = (
        column("spline_id"),
        column("kind"),
        column("pixel_x"),
        column("pixel_y"),
    ) else {
        return Vec::new();
    };
    let (width, name, bridge) = (column("width_m"), column("name"), column("bridge"));
    let mut splines: Vec<Spline> = Vec::new();
    let mut current = None;
    for row in lines {
        let text = |i: usize| row.get(i).map(|v| v.trim());
        let number = |i: usize| text(i).and_then(|v| v.parse::<f32>().ok());
        let is_bridge = bridge.and_then(number).is_some_and(|v| v != 0.0);
        let Some(kind) = text(kind).and_then(|k| spline_kind(k, is_bridge)) else {
            continue;
        };
        let (Some(px), Some(py)) = (number(x), number(y)) else {
            continue;
        };
        if current.as_ref() != row.get(id) {
            current = row.get(id).cloned();
            splines.push(Spline {
                name: name.and_then(text).unwrap_or_default().to_string(),
                kind,
                points: Vec::new(),
                width_m: width.and_then(number).unwrap_or(
                    if matches!(kind, SplineKind::Road { .. }) {
                        6.0
                    } else {
                        20.0
                    },
                ),
            });
        }
        if let Some(spline) = splines.last_mut() {
            spline.points.push([px, py]);
        }
    }
    splines.retain(|s| s.points.len() > 1 && s.width_m.is_finite() && s.width_m > 0.0);
    splines
}

/// Split a CSV line, keeping commas inside quoted names together.
fn split_csv(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(String::new()),
            _ => {
                if let Some(field) = fields.last_mut() {
                    field.push(c);
                }
            }
        }
    }
    fields
}

/// Corner-cutting smoothing that keeps both endpoints.
fn chaikin(points: &[[f32; 2]], rounds: usize) -> Vec<[f32; 2]> {
    let mut out = points.to_vec();
    for _ in 0..rounds {
        if out.len() < 3 {
            break;
        }
        let mut next = Vec::with_capacity(out.len() * 2);
        next.push(out[0]);
        for pair in out.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            next.push([0.75 * a[0] + 0.25 * b[0], 0.75 * a[1] + 0.25 * b[1]]);
            next.push([0.25 * a[0] + 0.75 * b[0], 0.25 * a[1] + 0.75 * b[1]]);
        }
        next.push(out[out.len() - 1]);
        out = next;
    }
    out
}

/// Points about `spacing` apart along a line, keeping both ends.
fn resample(points: &[[f32; 2]], spacing: f32) -> Vec<[f32; 2]> {
    let length = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
    let total: f32 = points.windows(2).map(|p| length(p[0], p[1])).sum();
    let count = (total / spacing).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(count + 1);
    let (mut segment, mut passed) = (0, 0.0);
    for i in 0..count {
        let target = total * i as f32 / count as f32;
        while segment + 2 < points.len()
            && passed + length(points[segment], points[segment + 1]) < target
        {
            passed += length(points[segment], points[segment + 1]);
            segment += 1;
        }
        let (a, b) = (points[segment], points[segment + 1]);
        let t = ((target - passed) / length(a, b).max(1e-6)).clamp(0.0, 1.0);
        out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
    out.push(points[points.len() - 1]);
    out
}

/// Heights in metres above the sea, and the features carved into them.
pub(crate) struct Ground<'a> {
    pub metres: &'a mut [f32],
    pub width: usize,
    pub height: usize,
    /// Ground metres per pixel.
    pub pixel_m: f32,
    /// Image position of the world origin, in pixels.
    pub center: [f64; 2],
    /// Added to heights above the sea to get world y.
    pub sea_y: f32,
}

/// Closed shorelines around a set of pixels, in pixel coordinates: marching
/// squares whose crossings follow the heights. Diagonal contacts stay separate.
fn trace_rings(
    contains: impl Fn(i64, i64) -> bool,
    crossing: impl Fn([i64; 2], [i64; 2]) -> f32,
    min: [i64; 2],
    max: [i64; 2],
) -> Vec<Vec<[f32; 2]>> {
    // An edge between two pixels: its first pixel and whether it runs down.
    type Edge = (i64, i64, bool);
    let mut next: std::collections::BTreeMap<Edge, Edge> = Default::default();
    for y in min[1] - 1..=max[1] {
        for x in min[0] - 1..=max[0] {
            let corners = [
                contains(x, y),
                contains(x + 1, y),
                contains(x + 1, y + 1),
                contains(x, y + 1),
            ];
            let edges: [Edge; 4] = [
                (x, y, false),
                (x + 1, y, true),
                (x, y + 1, false),
                (x, y, true),
            ];
            // Walking the cell clockwise, the line leaves where wet turns dry
            // and came in where dry turned wet just before.
            for i in 0..4 {
                if corners[i] && !corners[(i + 1) % 4] {
                    let entry = (0..4)
                        .map(|back| (i + 3 - back) % 4)
                        .find(|&j| !corners[j] && corners[(j + 1) % 4])
                        .expect("a wet run starts somewhere");
                    next.insert(edges[entry], edges[i]);
                }
            }
        }
    }
    let point = |(x, y, down): Edge| {
        let other = if down { [x, y + 1] } else { [x + 1, y] };
        let t = crossing([x, y], other);
        if down {
            [x as f32, y as f32 + t]
        } else {
            [x as f32 + t, y as f32]
        }
    };
    let mut rings = Vec::new();
    while let Some((&start, _)) = next.first_key_value() {
        let (mut ring, mut at) = (Vec::new(), start);
        while let Some(to) = next.remove(&at) {
            ring.push(point(at));
            at = to;
        }
        rings.push(ring);
    }
    rings
}

fn ring_area(ring: &[[f32; 2]]) -> f32 {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f32>()
        * 0.5
}

/// Corner-cutting smoothing of a closed ring.
fn smooth_ring(ring: &[[f32; 2]]) -> Vec<[f32; 2]> {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .flat_map(|(a, b)| {
            [0.25, 0.75].map(|t| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
        })
        .collect()
}

impl Ground<'_> {
    fn world(&self, p: [f32; 2]) -> [f32; 2] {
        [
            (p[0] as f64 - self.center[0]) as f32 * self.pixel_m,
            (p[1] as f64 - self.center[1]) as f32 * self.pixel_m,
        ]
    }

    fn pixel(&self, p: [f32; 2]) -> usize {
        let x = (p[0].round().max(0.0) as usize).min(self.width - 1);
        let y = (p[1].round().max(0.0) as usize).min(self.height - 1);
        y * self.width + x
    }

    pub fn lake(&mut self, area: &[usize]) -> MapLake {
        let level = self.metres[area[0]];
        let inside: std::collections::HashSet<usize> = area.iter().copied().collect();
        for &i in area {
            self.metres[i] = level - LAKE_DEPTH_M;
            for n in neighbours(i, self.width, self.height).into_iter().flatten() {
                if !inside.contains(&n) {
                    // A bank, so the surface never floats past the shore.
                    self.metres[n] = self.metres[n].max(level + 0.4);
                }
            }
        }
        let (width, height) = (self.width as i64, self.height as i64);
        let (mut min, mut max) = ([i64::MAX; 2], [i64::MIN; 2]);
        for &i in area {
            let at = [i as i64 % width, i as i64 / width];
            for axis in 0..2 {
                min[axis] = min[axis].min(at[axis]);
                max[axis] = max[axis].max(at[axis]);
            }
        }
        let in_image = |x: i64, y: i64| (0..width).contains(&x) && (0..height).contains(&y);
        let sample = |[x, y]: [i64; 2]| {
            if in_image(x, y) {
                self.metres[(y * width + x) as usize]
            } else {
                level + LAKE_DEPTH_M
            }
        };
        let mut rings = trace_rings(
            |x, y| in_image(x, y) && inside.contains(&((y * width + x) as usize)),
            |a, b| {
                let (a, b) = (sample(a), sample(b));
                ((level - a) / (b - a)).clamp(0.05, 0.95)
            },
            min,
            max,
        );
        rings.sort_by(|a, b| ring_area(b).abs().total_cmp(&ring_area(a).abs()));
        MapLake {
            name: String::new(),
            surface_y: level + self.sea_y,
            max_depth: LAKE_DEPTH_M,
            rings: rings
                .iter()
                .map(|ring| {
                    smooth_ring(ring)
                        .into_iter()
                        .map(|p| self.world(p))
                        .collect()
                })
                .collect(),
        }
    }

    /// Carve a river into the ground. It comes back in pieces where it meets
    /// the sea or leaves its valley.
    pub fn river(&mut self, river: &Spline, ocean: &[bool], original: &[f32]) -> Vec<MapRiver> {
        let is_stream = river.kind == SplineKind::Stream;
        // Smooth the pixel-stepped centreline so the banks do not zig-zag.
        // Two passes soften source raster stair steps without erasing bends.
        let mut source = river.points.clone();
        source.dedup();
        if source.len() < 2 {
            return Vec::new();
        }
        let smooth = chaikin(&source, if is_stream { 2 } else { 3 });
        let mut points = resample(&smooth, FEATURE_SPACING_M / self.pixel_m);
        let last = points[points.len() - 1];
        if original[self.pixel(points[0])] < original[self.pixel(last)] {
            points.reverse();
        }
        // Water never runs uphill: follow the lowest ground passed so far.
        let mut level = f32::INFINITY;
        let surface: Vec<Option<f32>> = points
            .iter()
            .map(|&p| {
                let i = self.pixel(p);
                let ground = original[i];
                level = level.min(ground);
                let sea = ocean.get(i) == Some(&true);
                (!sea && ground - level <= RIVER_MAX_CUT_M).then_some(level)
            })
            .collect();
        // A sub-pixel stream cannot have an accurately resolved channel in
        // the DEM. Limit its cut to the nearest samples rather than carving
        // a broad valley that overwhelms its mapped width.
        let surface_half = river.width_m * 0.5 / self.pixel_m;
        let subpixel = river.width_m < self.pixel_m;
        let bed_half = if subpixel {
            surface_half.max(0.75)
        } else {
            surface_half.max(1.0) + 0.25
        };
        let bank = if subpixel { 0.75 } else { bed_half * 0.5 + 2.0 };
        // Wider mapped rivers need a deeper channel; the estimate is bounded
        // for noisy source splines.
        let depth = if subpixel {
            1.5
        } else {
            (river.width_m * 0.08).clamp(RIVER_MIN_DEPTH_M, RIVER_MAX_DEPTH_M)
        };
        for (pair, levels) in points.windows(2).zip(surface.windows(2)) {
            if let [Some(from), Some(to)] = levels {
                self.carve(
                    pair[0],
                    pair[1],
                    bed_half,
                    bank,
                    [*from, *to],
                    depth,
                    original,
                );
            }
        }

        let wet: Vec<(usize, f32)> = surface
            .iter()
            .enumerate()
            .filter_map(|(i, level)| level.map(|level| (i, level)))
            .collect();
        wet.chunk_by(|a, b| a.0 + 1 == b.0)
            .filter(|run| run.len() > 1)
            .map(|run| {
                let fall = (run[0].1 - run[run.len() - 1].1)
                    / ((run.len() - 1) as f32 * FEATURE_SPACING_M);
                MapRiver {
                    name: river.name.clone(),
                    is_stream,
                    points: run
                        .iter()
                        .map(|&(i, level)| {
                            let [x, z] = self.world(points[i]);
                            RiverPoint {
                                x,
                                z,
                                surface_y: level - RIVER_FREEBOARD_M + self.sea_y,
                                width: river.width_m,
                                depth: depth - RIVER_FREEBOARD_M,
                                speed: (0.4 + fall.sqrt() * 9.0).min(3.5),
                            }
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// Lay a road on the ground, with its bumps smoothed along the way.
    pub fn road(&self, road: &Spline) -> Option<MapRoad> {
        let SplineKind::Road { class, is_bridge } = road.kind else {
            return None;
        };
        let points = resample(&chaikin(&road.points, 2), FEATURE_SPACING_M / self.pixel_m);
        let mut heights: Vec<f32> = points.iter().map(|&p| self.metres[self.pixel(p)]).collect();
        let last = heights.len() - 1;
        if is_bridge {
            let (from, to) = (heights[0], heights[last]);
            for (i, height) in heights.iter_mut().enumerate() {
                *height = from + (to - from) * i as f32 / last as f32;
            }
        } else {
            for _ in 0..8 {
                let before = heights.clone();
                for i in 1..last {
                    heights[i] = (before[i - 1] + before[i] * 2.0 + before[i + 1]) * 0.25;
                }
            }
        }
        Some(MapRoad {
            name: road.name.clone(),
            class,
            is_bridge,
            width: road.width_m,
            points: points
                .iter()
                .zip(heights)
                .map(|(&p, height)| {
                    let [x, z] = self.world(p);
                    [x, height.max(0.5) + self.sea_y, z]
                })
                .collect(),
        })
    }

    /// Cuts the bed inside `half` and eases the banks up to the ground over a
    /// second band, so the river edge is not a hard pixel-stepped cut.
    fn carve(
        &mut self,
        a: [f32; 2],
        b: [f32; 2],
        half: f32,
        bank: f32,
        level: [f32; 2],
        depth: f32,
        original: &[f32],
    ) {
        let reach = half + bank;
        let range = |from: f32, to: f32, size: usize| {
            let low = (from.min(to) - reach).floor().max(0.0) as usize;
            let high = ((from.max(to) + reach).ceil().max(0.0) as usize).min(size - 1);
            low..=high
        };
        let along = [b[0] - a[0], b[1] - a[1]];
        let squared = along[0] * along[0] + along[1] * along[1];
        for y in range(a[1], b[1], self.height) {
            for x in range(a[0], b[0], self.width) {
                let to = [x as f32 - a[0], y as f32 - a[1]];
                let t = ((to[0] * along[0] + to[1] * along[1]) / squared).clamp(0.0, 1.0);
                let distance = (to[0] - along[0] * t).hypot(to[1] - along[1] * t);
                if distance > reach {
                    continue;
                }
                let bed = level[0] + (level[1] - level[0]) * t - depth;
                let index = y * self.width + x;
                let ground = &mut self.metres[index];
                let target = if distance <= half {
                    bed
                } else {
                    let s = (distance - half) / bank;
                    bed + (original[index] - bed) * (s * s * (3.0 - 2.0 * s))
                };
                *ground = ground.min(target);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ground(metres: &mut [f32], width: usize, pixel_m: f32) -> Ground<'_> {
        Ground {
            width,
            height: metres.len() / width,
            metres,
            pixel_m,
            center: [0.0, 0.0],
            sea_y: 0.0,
        }
    }

    fn stream(points: Vec<[f32; 2]>) -> Spline {
        Spline {
            name: String::new(),
            kind: SplineKind::Stream,
            points,
            width_m: 3.0,
        }
    }

    #[test]
    fn lake_shores_enclose_the_lake_and_trace_its_islands() {
        let mut metres = vec![12.0; 400];
        let area: Vec<usize> = (4..14)
            .flat_map(|y| (3..15).map(move |x| (x, y)))
            .filter(|&(x, y)| !(7..10).contains(&x) || !(7..10).contains(&y))
            .map(|(x, y)| y * 20 + x)
            .collect();
        for &i in &area {
            metres[i] = 10.0;
        }
        let mut ground = ground(&mut metres, 20, 1.0);
        let lake = ground.lake(&area);
        assert_eq!((lake.surface_y, lake.rings.len()), (10.0, 2));
        let (shore, island) = (ring_area(&lake.rings[0]), ring_area(&lake.rings[1]));
        assert!(shore * island < 0.0, "islands wind the other way");
        assert!((120.0..140.0).contains(&shore.abs()), "{shore}");
        assert!((3.0..9.0).contains(&island.abs()), "{island}");
        assert!(lake.contains(4.0, 5.0) && !lake.contains(8.0, 8.0) && !lake.contains(1.0, 1.0));
        assert!(area.iter().all(|&i| ground.metres[i] == 7.0));
    }

    #[test]
    fn diagonal_pixels_trace_separate_rings() {
        let wet = [[0, 0], [1, 1]];
        let rings = trace_rings(|x, y| wet.contains(&[x, y]), |_, _| 0.5, [0, 0], [1, 1]);
        assert_eq!(rings.len(), 2);
        assert!(rings.iter().all(|ring| ring.len() == 4));
    }

    #[test]
    fn splines_keep_short_streams_and_classify_roads() {
        let text = "spline_id,kind,name,width_m,bridge,pixel_x,pixel_y\n\
                    1,stream,a,3,0,2,5\n1,stream,a,3,0,18,5\n\
                    2,secondary_link,\"Hwy, 112\",9,1,2,5\n2,secondary_link,x,9,1,18,5\n\
                    3,ditch,d,1,0,2,5\n3,ditch,d,1,0,18,5\n";
        let splines = parse_splines(text);
        assert_eq!(splines.len(), 2);
        assert_eq!(splines[0].kind, SplineKind::Stream);
        assert_eq!(splines[1].name, "Hwy, 112");
        let road = SplineKind::Road {
            class: RoadClass::Secondary,
            is_bridge: true,
        };
        assert_eq!(splines[1].kind, road);
    }

    #[test]
    fn roads_follow_smoothed_ground() {
        let mut metres: Vec<f32> = (0..400).map(|i| 30.0 + ((i % 20) % 2) as f32).collect();
        let road = Spline {
            kind: SplineKind::Road {
                class: RoadClass::Track,
                is_bridge: false,
            },
            ..stream(vec![[2.0, 5.0], [18.0, 5.0]])
        };
        let road = ground(&mut metres, 20, 12.0).road(&road).unwrap();
        assert!(road.points.len() > 10);
        let inner = &road.points[3..road.points.len() - 3];
        assert!(inner.iter().all(|p| (30.3..30.7).contains(&p[1])));
    }

    #[test]
    fn flat_basins_are_lakes_but_terraces_on_a_slope_are_not() {
        let (width, height) = (90, 60);
        // A slope that steps up every ten columns from the lowest value.
        let mut data: Vec<f32> = (0..width * height)
            .map(|i| (i % width / 10) as f32 * 0.05)
            .collect();
        for y in 20..40 {
            for x in 52..68 {
                data[y * width + x] = 0.1;
            }
        }
        let lakes = find_lakes(&data, width, height, &[], 0.0);
        assert_eq!(lakes.len(), 1);
        assert_eq!(lakes[0].len(), 20 * 16);
    }

    #[test]
    fn a_lake_takes_in_a_shelf_one_shade_below_it() {
        let (width, height) = (60, 40);
        let data: Vec<f32> = (0..width * height)
            .map(|i| match (i % width, i / width) {
                (10..=29, 10..=29) => 15.0,
                (30..=34, 10..=29) => 14.0,
                (0, 0) => 0.0,
                (59, 39) => 255.0,
                _ => 40.0,
            })
            .collect();
        let lakes = find_lakes(&data, width, height, &[], 0.0);
        assert_eq!(lakes.len(), 1);
        assert_eq!(lakes[0].len(), 25 * 20);
        assert_eq!(data[lakes[0][0]], 15.0, "level follows the higher side");
    }

    #[test]
    fn rivers_get_a_bed_below_a_surface_that_only_falls() {
        // Falls eastwards apart from a small hump in the middle.
        let mut metres: Vec<f32> = (0..20 * 11).map(|i| 30.0 - (i % 20) as f32).collect();
        for row in 0..11 {
            metres[row * 20 + 10] = 25.0;
        }
        let original = metres.clone();
        let mut ground = ground(&mut metres, 20, 10.0);
        let river = Spline {
            name: "Bend".into(),
            kind: SplineKind::River,
            points: vec![[18.0, 5.0], [10.0, 5.0], [2.0, 5.0]],
            width_m: 20.0,
        };
        let rivers = ground.river(&river, &[], &original);
        assert_eq!(rivers.len(), 1);
        let points = &rivers[0].points;
        assert!(points.windows(2).all(|p| p[1].surface_y <= p[0].surface_y));
        assert!(points[0].x < points[1].x, "flows east");
        assert!(metres[5 * 20 + 10] <= 22.0, "hump not cut");
        assert_eq!(metres[0], 30.0);
    }

    #[test]
    fn narrow_streams_cut_a_shallow_bed_once() {
        let original = vec![10.0; 20 * 20];
        let mut metres = original.clone();
        let mut ground = ground(&mut metres, 20, 10.0);
        let line = stream(vec![[2.0, 10.0], [10.0, 10.0], [18.0, 10.0]]);
        ground.river(&line, &[], &original);
        let once = ground.metres.to_vec();
        ground.river(&line, &[], &original);
        assert_eq!(ground.metres, once);
        assert!(once[10 * 20 + 10] < 9.4, "bed must stay below the water");
        assert!(once.iter().all(|&height| height >= 8.5));
        assert_eq!(once[8 * 20 + 10], 10.0, "distant banks stay");
    }

    #[test]
    fn crossing_streams_carve_independently_of_import_order() {
        let original: Vec<f32> = (0..20 * 20)
            .map(|i| 30.0 - (i % 20) as f32 * 0.1 - (i / 20) as f32 * 0.08)
            .collect();
        let streams = [
            stream(vec![[2.0, 10.0], [18.0, 10.0]]),
            stream(vec![[10.0, 2.0], [10.0, 18.0]]),
        ];
        let results = [[0, 1], [1, 0]].map(|order| {
            let mut metres = original.clone();
            let mut ground = ground(&mut metres, 20, 10.0);
            for index in order {
                ground.river(&streams[index], &[], &original);
            }
            metres
        });
        assert_eq!(results[0], results[1]);
    }
}
