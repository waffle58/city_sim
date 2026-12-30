//! Lakes read from the heightmap and rivers read from a splines file, turned
//! into water surfaces with beds carved under them.

use std::path::Path;

use crate::ocean::{component, neighbourhood, neighbours};

const LAKE_DEPTH_M: f32 = 3.0;
const RIVER_DEPTH_M: f32 = 3.0;
/// A river line this far below the ground has strayed out of its valley.
const RIVER_MAX_CUT_M: f32 = 10.0;

/// A river as image-pixel points, with its width in metres.
pub(crate) struct River {
    pub points: Vec<[f32; 2]>,
    pub width_m: f32,
}

/// Flat areas ringed by higher ground, one pixel list per lake.
pub(crate) fn find_lakes(
    data: &[f32],
    width: usize,
    height: usize,
    ocean: &[bool],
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
        lows.iter().zip(&highs).map(|(a, b)| a == b).collect()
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
        let area = component(start, width, height, &mut seen, |i| data[i] == value);
        if area.len() < smallest || area.iter().filter(|&&i| broad[i]).count() * 10 < area.len() * 3
        {
            continue;
        }
        let (mut rim, mut higher, mut lower, mut coastal) = (0, 0, 0, false);
        for &i in &area {
            for n in neighbours(i, width, height).into_iter().flatten() {
                coastal |= ocean.get(n) == Some(&true);
                if data[n] != value {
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

/// Rivers from `<name>_splines.csv` beside the heightmap. Streams and ditches
/// are left out.
pub(crate) fn load_rivers(heightmap: &Path) -> Vec<River> {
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
        .map_or_else(Vec::new, |text| parse_rivers(&text))
}

fn parse_rivers(text: &str) -> Vec<River> {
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
    let width = column("width_m");
    let mut rivers: Vec<River> = Vec::new();
    let mut current = None;
    for row in lines {
        let number = |i: usize| row.get(i).and_then(|v| v.trim().parse::<f32>().ok());
        if row.get(kind).map(|k| k.trim()) != Some("river") {
            continue;
        }
        let (Some(px), Some(py)) = (number(x), number(y)) else {
            continue;
        };
        if current.as_ref() != row.get(id) {
            current = row.get(id).cloned();
            rivers.push(River {
                points: Vec::new(),
                width_m: width.and_then(number).unwrap_or(20.0),
            });
        }
        if let Some(river) = rivers.last_mut() {
            river.points.push([px, py]);
        }
    }
    rivers.retain(|r| r.points.len() > 1);
    rivers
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

/// Heights in metres above the sea, and the water surfaces drawn over them.
pub(crate) struct Ground<'a> {
    pub metres: &'a mut [f32],
    pub width: usize,
    pub height: usize,
    /// Ground metres per pixel.
    pub pixel_m: f32,
    /// Image position of the world origin, in pixels.
    pub center: [f64; 2],
    /// Triangle list in world metres; `y` is above the sea.
    pub surface: Vec<[f32; 3]>,
}

impl Ground<'_> {
    fn vertex(&self, px: f32, py: f32, y: f32) -> [f32; 3] {
        [
            (px as f64 - self.center[0]) as f32 * self.pixel_m,
            y,
            (py as f64 - self.center[1]) as f32 * self.pixel_m,
        ]
    }

    fn quad(&mut self, corners: [[f32; 3]; 4]) {
        let [a, b, c, d] = corners;
        self.surface.extend([a, b, c, b, d, c]);
    }

    pub fn lake(&mut self, area: &[usize]) {
        let level = self.metres[area[0]];
        let inside: std::collections::HashSet<usize> = area.iter().copied().collect();
        let mut covered = inside.clone();
        for &i in area {
            self.metres[i] = level - LAKE_DEPTH_M;
            for n in neighbours(i, self.width, self.height).into_iter().flatten() {
                if !inside.contains(&n) {
                    // A bank, so the surface never floats past the shore.
                    self.metres[n] = self.metres[n].max(level + 0.4);
                    covered.insert(n);
                }
            }
        }
        // One rectangle per run of covered pixels, grown down equal rows.
        let mut pixels: Vec<usize> = covered.into_iter().collect();
        pixels.sort_unstable();
        let mut open: std::collections::HashMap<(usize, usize), usize> = Default::default();
        let mut rectangles: Vec<[usize; 4]> = Vec::new();
        let mut i = 0;
        while i < pixels.len() {
            let (from, row) = (pixels[i] % self.width, pixels[i] / self.width);
            let mut to = from;
            while pixels.get(i + 1) == Some(&(pixels[i] + 1)) && to + 1 < self.width {
                i += 1;
                to += 1;
            }
            i += 1;
            match open.get(&(from, to)) {
                Some(&r) if rectangles[r][3] + 1 == row => rectangles[r][3] = row,
                _ => {
                    open.insert((from, to), rectangles.len());
                    rectangles.push([from, row, to, row]);
                }
            }
        }
        for [x0, y0, x1, y1] in rectangles {
            let (left, top) = (x0 as f32 - 0.5, y0 as f32 - 0.5);
            let (right, bottom) = (x1 as f32 + 0.5, y1 as f32 + 0.5);
            self.quad([
                self.vertex(left, top, level),
                self.vertex(right, top, level),
                self.vertex(left, bottom, level),
                self.vertex(right, bottom, level),
            ]);
        }
    }

    pub fn river(&mut self, river: &River, ocean: &[bool]) {
        let pixel = |p: [f32; 2]| {
            let x = (p[0].round().max(0.0) as usize).min(self.width - 1);
            let y = (p[1].round().max(0.0) as usize).min(self.height - 1);
            y * self.width + x
        };
        let mut points = river.points.clone();
        let first = self.metres[pixel(points[0])];
        if first < self.metres[pixel(points[points.len() - 1])] {
            points.reverse();
        }
        // Water never runs uphill: follow the lowest ground passed so far.
        let mut level = f32::INFINITY;
        let surface: Vec<Option<f32>> = points
            .iter()
            .map(|&p| {
                let i = pixel(p);
                let ground = self.metres[i];
                level = level.min(ground);
                let sea = ocean.get(i) == Some(&true);
                (!sea && ground - level <= RIVER_MAX_CUT_M).then_some(level)
            })
            .collect();
        // At least a sample either side, or smoothing would refill the bed.
        let half = (river.width_m * 0.5 / self.pixel_m).max(1.0);
        for i in 1..points.len() {
            let (Some(from), Some(to)) = (surface[i - 1], surface[i]) else {
                continue;
            };
            let (a, b) = (points[i - 1], points[i]);
            let along = [b[0] - a[0], b[1] - a[1]];
            let length = along[0].hypot(along[1]);
            if length < 1e-3 {
                continue;
            }
            self.carve(a, b, half, [from, to]);
            let side = [
                -along[1] / length * (half + 0.25),
                along[0] / length * (half + 0.25),
            ];
            let (from, to) = (from - 0.6, to - 0.6);
            self.quad([
                self.vertex(a[0] - side[0], a[1] - side[1], from),
                self.vertex(b[0] - side[0], b[1] - side[1], to),
                self.vertex(a[0] + side[0], a[1] + side[1], from),
                self.vertex(b[0] + side[0], b[1] + side[1], to),
            ]);
        }
    }

    fn carve(&mut self, a: [f32; 2], b: [f32; 2], half: f32, level: [f32; 2]) {
        let range = |from: f32, to: f32, size: usize| {
            let low = (from.min(to) - half).floor().max(0.0) as usize;
            let high = ((from.max(to) + half).ceil().max(0.0) as usize).min(size - 1);
            low..=high
        };
        let along = [b[0] - a[0], b[1] - a[1]];
        let squared = along[0] * along[0] + along[1] * along[1];
        for y in range(a[1], b[1], self.height) {
            for x in range(a[0], b[0], self.width) {
                let to = [x as f32 - a[0], y as f32 - a[1]];
                let t = ((to[0] * along[0] + to[1] * along[1]) / squared).clamp(0.0, 1.0);
                if (to[0] - along[0] * t).hypot(to[1] - along[1] * t) <= half {
                    let bed = level[0] + (level[1] - level[0]) * t - RIVER_DEPTH_M;
                    let ground = &mut self.metres[y * self.width + x];
                    *ground = ground.min(bed);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let lakes = find_lakes(&data, width, height, &[]);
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
        let lakes = find_lakes(&data, width, height, &[]);
        assert_eq!(lakes.len(), 1);
        assert_eq!(lakes[0].len(), 25 * 20);
        assert_eq!(data[lakes[0][0]], 15.0, "level follows the higher side");
    }

    #[test]
    fn rivers_get_a_bed_below_a_surface_that_only_falls() {
        let text = "spline_id,kind,name,width_m,pixel_x,pixel_y\n\
                    1,river,\"Bend, the\",20,2,5\n1,river,x,20,10,5\n1,river,x,20,18,5\n\
                    2,stream,y,20,2,9\n2,stream,y,20,18,9\n";
        let rivers = parse_rivers(text);
        assert_eq!(rivers.len(), 1);
        // Falls eastwards apart from a small hump in the middle.
        let mut metres: Vec<f32> = (0..20 * 11).map(|i| 30.0 - (i % 20) as f32).collect();
        for row in 0..11 {
            metres[row * 20 + 10] = 25.0;
        }
        let mut ground = Ground {
            metres: &mut metres,
            width: 20,
            height: 11,
            pixel_m: 10.0,
            center: [0.0, 0.0],
            surface: Vec::new(),
        };
        ground.river(&rivers[0], &[]);
        assert_eq!(ground.surface.len(), 12);
        let heights: Vec<f32> = ground.surface.iter().map(|v| v[1]).collect();
        assert!(heights.iter().all(|&y| (11.4..=27.4).contains(&y)));
        assert!(metres[5 * 20 + 10] <= 22.0, "hump not cut");
        assert_eq!(metres[0], 30.0);
    }
}
