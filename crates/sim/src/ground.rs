//! The unedited ground of a map: one height function shared by rendering,
//! picking, roads and trees.
//!
//! Heights live on a 2 m lattice. Each coarser level of the lattice doubles the
//! spacing and is low-pass filtered, so distant ground neither shimmers nor
//! needs more samples than it can show.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::corridors::{Corridors, Strip, StripKind};
use crate::detail::Detail;
use crate::flow::FlowIndex;
use crate::mapdata::{MapData, MapLake, MapLayer, RiverPoint};
use crate::TERRAIN_CELL_SIZE;

const TILE: i32 = 16;
const TILE_SAMPLES: usize = (TILE * TILE) as usize;
/// Shores count as strips this wide, so coarse windows still paint them.
const SHORE_HALF_WIDTH_M: f32 = 3.0;
/// About 32 MB of finest-level tiles.
const MAX_CACHED_TILES: usize = 32_768;

/// A rectangle of lattice points at one level, in units of that level's texel.
/// Texel (x, z) sits at world `(x, z) * texel()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub level: u32,
    pub x: i32,
    pub z: i32,
    pub cols: usize,
    pub rows: usize,
}

impl Window {
    pub fn texel(&self) -> f32 {
        TERRAIN_CELL_SIZE * (1u32 << self.level) as f32
    }

    pub fn len(&self) -> usize {
        self.cols * self.rows
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// [min_x, min_z, max_x, max_z] in metres.
    pub fn bounds(&self) -> [f32; 4] {
        let texel = self.texel();
        [
            self.x as f32 * texel,
            self.z as f32 * texel,
            (self.x + self.cols as i32 - 1) as f32 * texel,
            (self.z + self.rows as i32 - 1) as f32 * texel,
        ]
    }

    pub fn grown(&self, border: i32) -> Self {
        Window {
            x: self.x - border,
            z: self.z - border,
            cols: self.cols + 2 * border as usize,
            rows: self.rows + 2 * border as usize,
            ..*self
        }
    }
}

/// One resolution of a map layer, in metres.
struct Grid {
    origin: [f32; 2],
    spacing: f32,
    cols: usize,
    rows: usize,
    data: Samples,
}

enum Samples {
    /// The layer's own values: map index, offset and scale.
    Stored {
        layer: usize,
        offset: f32,
        scale: f32,
    },
    Filtered(Vec<f32>),
}

/// Catmull-Rom weights; they pass through the samples without faceted slopes.
fn cubic(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        0.5 * (-t3 + 2.0 * t2 - t),
        0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
        0.5 * (-3.0 * t3 + 4.0 * t2 + t),
        0.5 * (t3 - t2),
    ]
}

impl Grid {
    fn stored(layer: &MapLayer, index: usize) -> Self {
        Grid {
            origin: layer.origin,
            spacing: layer.spacing,
            cols: layer.cols as usize,
            rows: layer.rows as usize,
            data: Samples::Stored {
                layer: index,
                offset: layer.offset,
                scale: layer.scale,
            },
        }
    }

    /// Writes the samples of row `z` from column `first` on, in metres, with
    /// the edge samples repeated beyond the grid.
    fn decode(&self, map: &MapData, z: usize, first: i64, out: &mut [f32]) {
        let start = z * self.cols;
        let last = self.cols as i64 - 1;
        let at = |i: usize| start + (first + i as i64).clamp(0, last) as usize;
        match &self.data {
            Samples::Stored {
                layer,
                offset,
                scale,
            } => {
                let source = &map.layers[*layer].data;
                for (i, value) in out.iter_mut().enumerate() {
                    *value = offset + source[at(i)] as f32 * scale;
                }
            }
            Samples::Filtered(source) => {
                for (i, value) in out.iter_mut().enumerate() {
                    *value = source[at(i)];
                }
            }
        }
    }

    /// Half the resolution through a [1 2 1] filter, keeping the origin.
    fn halved(&self, map: &MapData) -> Self {
        let (cols, rows) = (self.cols.div_ceil(2), self.rows.div_ceil(2));
        let mut source = vec![0.0; self.cols];
        let mut narrow = vec![0.0; cols * self.rows];
        for (z, out) in narrow.chunks_exact_mut(cols).enumerate() {
            self.decode(map, z, 0, &mut source);
            for (x, value) in out.iter_mut().enumerate() {
                let i = x * 2;
                let (left, right) = (i.saturating_sub(1), (i + 1).min(self.cols - 1));
                *value = (source[left] + source[right]) * 0.25 + source[i] * 0.5;
            }
        }
        let mut data = vec![0.0; cols * rows];
        for (z, out) in data.chunks_exact_mut(cols).enumerate() {
            let i = z * 2;
            let row = |z: usize| &narrow[z * cols..(z + 1) * cols];
            let (near, mid, far) = (
                row(i.saturating_sub(1)),
                row(i),
                row((i + 1).min(self.rows - 1)),
            );
            for x in 0..cols {
                out[x] = (near[x] + far[x]) * 0.25 + mid[x] * 0.5;
            }
        }
        Grid {
            origin: self.origin,
            spacing: self.spacing * 2.0,
            cols,
            rows,
            data: Samples::Filtered(data),
        }
    }

    /// Sample positions along one axis: the first of four source indices, and
    /// their weights. Positions beyond the grid repeat its edge.
    fn axis(
        &self,
        first: i32,
        texel: f32,
        count: usize,
        axis: usize,
        size: usize,
    ) -> Vec<(i64, [f32; 4])> {
        (0..count)
            .map(|i| {
                let world = (first + i as i32) as f64 * texel as f64;
                let at = ((world - self.origin[axis] as f64) / self.spacing as f64)
                    .clamp(0.0, (size - 1) as f64);
                (at.floor() as i64 - 1, cubic(at.fract() as f32))
            })
            .collect()
    }

    fn fill(&self, map: &MapData, window: &Window, out: &mut [f32]) {
        let texel = window.texel();
        let columns = self.axis(window.x, texel, window.cols, 0, self.cols);
        let rows = self.axis(window.z, texel, window.rows, 1, self.rows);
        // Only the touched span of each source row is decoded.
        let first = columns.first().map_or(0, |c| c.0);
        let last = columns.last().map_or(0, |c| c.0 + 3);
        let span = (last - first + 1) as usize;
        let mut decoded = vec![0.0f32; span];
        let offsets: Vec<(usize, [f32; 4])> = columns
            .iter()
            .map(|&(start, weights)| ((start - first) as usize, weights))
            .collect();

        // The four horizontally interpolated source rows in use.
        let mut cache: [(i64, Vec<f32>); 4] =
            std::array::from_fn(|_| (i64::MIN, vec![0.0; window.cols]));
        for (line, &(start, weights)) in out.chunks_exact_mut(window.cols).zip(&rows) {
            for source in start..start + 4 {
                let source = source.clamp(0, self.rows as i64 - 1);
                let slot = &mut cache[(source & 3) as usize];
                if slot.0 == source {
                    continue;
                }
                slot.0 = source;
                self.decode(map, source as usize, first, &mut decoded);
                for (value, (at, w)) in slot.1.iter_mut().zip(&offsets) {
                    let s = &decoded[*at..*at + 4];
                    *value = s[0] * w[0] + s[1] * w[1] + s[2] * w[2] + s[3] * w[3];
                }
            }
            let row = |i: i64| {
                let source = (start + i).clamp(0, self.rows as i64 - 1);
                &cache[(source & 3) as usize].1[..]
            };
            let (a, b, c, d) = (row(0), row(1), row(2), row(3));
            for x in 0..line.len() {
                line[x] =
                    a[x] * weights[0] + b[x] * weights[1] + c[x] * weights[2] + d[x] * weights[3];
            }
        }
    }

    /// Distance to the nearest edge along one axis; negative outside.
    fn inside(&self, first: i32, texel: f32, count: usize, axis: usize, size: usize) -> Vec<f32> {
        let low = self.origin[axis];
        let high = low + (size - 1) as f32 * self.spacing;
        (0..count)
            .map(|i| {
                let world = (first + i as i32) as f32 * texel;
                (world - low).min(high - world)
            })
            .collect()
    }
}

/// A map layer and its successively halved copies.
struct Pyramid {
    levels: Vec<Grid>,
}

impl Pyramid {
    fn new(map: &MapData, index: usize) -> Self {
        let mut levels = vec![Grid::stored(&map.layers[index], index)];
        while let Some(last) = levels.last() {
            if last.cols < 64 || last.rows < 64 || last.spacing > 300.0 {
                break;
            }
            levels.push(last.halved(map));
        }
        Pyramid { levels }
    }

    fn grid(&self, texel: f32) -> &Grid {
        self.levels
            .iter()
            .rev()
            .find(|grid| grid.spacing <= texel * 1.01)
            .unwrap_or(&self.levels[0])
    }
}

pub struct Ground {
    map: Arc<MapData>,
    layers: Vec<Pyramid>,
    corridors: Corridors,
    /// [min_x, min_z, max_x, max_z] of each lake.
    lake_bounds: Vec<[f32; 4]>,
    detail: &'static Detail,
    flow: OnceLock<FlowIndex>,
    tiles: Mutex<HashMap<(i32, i32), Arc<[f32; TILE_SAMPLES]>>>,
}

impl std::fmt::Debug for Ground {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Ground(map {})", self.map.id)
    }
}

impl Ground {
    pub fn new(map: Arc<MapData>) -> Self {
        static DETAIL: OnceLock<Detail> = OnceLock::new();
        let layers = (0..map.layers.len())
            .map(|i| Pyramid::new(&map, i))
            .collect();
        let lake_bounds: Vec<_> = map.lakes.iter().map(lake_bounds).collect();
        Ground {
            corridors: Corridors::new(map_strips(&map, &lake_bounds)),
            lake_bounds,
            layers,
            detail: DETAIL.get_or_init(Detail::new),
            flow: OnceLock::new(),
            tiles: Mutex::default(),
            map,
        }
    }

    pub fn map(&self) -> &Arc<MapData> {
        &self.map
    }

    /// Surface of the larger water that a point of a river already lies in.
    pub fn receiving_water(&self, river: usize, point: &RiverPoint) -> Option<f32> {
        receiving_water(&self.map, &self.lake_bounds, &self.corridors, river, point)
    }

    /// Flow of the map's rivers and lakes, indexed on first use.
    pub fn flow(&self) -> &FlowIndex {
        self.flow
            .get_or_init(|| FlowIndex::new(&self.map, &self.lake_bounds))
    }

    /// Index of the map lake over a spot.
    pub fn lake_at(&self, x: f32, z: f32) -> Option<usize> {
        let mut lakes = self.map.lakes.iter().zip(&self.lake_bounds);
        lakes.position(|(lake, [x0, z0, x1, z1])| {
            x >= *x0 && x <= *x1 && z >= *z0 && z <= *z1 && lake.contains(x, z)
        })
    }

    pub fn corridors(&self) -> &Corridors {
        &self.corridors
    }

    /// Ground heights in metres at every texel of a window.
    pub fn fill(&self, window: &Window, out: &mut [f32]) {
        assert_eq!(out.len(), window.len());
        if window.is_empty() {
            return;
        }
        if window.level < self.detail.levels() {
            // Detail follows the slope, which needs one more texel all round.
            let wide = window.grown(1);
            let mut base = vec![0.0; wide.len()];
            self.fill_layer(0, &wide, &mut base);
            self.detail.apply(window, &base, self.map.sea_level, out);
        } else {
            self.fill_layer(0, window, out);
        }
        self.corridors.shape(window, out);
    }

    /// The map's layers alone, without detail, rivers or roads.
    pub(crate) fn fill_smooth(&self, window: &Window, out: &mut [f32]) {
        self.fill_layer(0, window, out);
    }

    /// Paint the surface control (RGBA: track, water's edge, paved shoulder,
    /// cleared ground) of a window. Lakes count as cleared ground.
    pub fn paint(&self, window: &Window, control: &mut [[u8; 4]]) {
        for (lake, bounds) in self.map.lakes.iter().zip(&self.lake_bounds) {
            paint_lake(lake, bounds, window, control);
        }
        self.corridors.paint(window, control);
    }

    fn fill_layer(&self, index: usize, window: &Window, out: &mut [f32]) {
        let Some(pyramid) = self.layers.get(index) else {
            out.fill(0.0);
            return;
        };
        let texel = window.texel();
        let grid = pyramid.grid(texel);
        let Some(next) = self.layers.get(index + 1) else {
            grid.fill(&self.map, window, out);
            return;
        };
        let full = &pyramid.levels[0];
        let across = full.inside(window.x, texel, window.cols, 0, full.cols);
        let down = full.inside(window.z, texel, window.rows, 1, full.rows);
        let shallowest = |depths: &[f32]| depths.iter().copied().fold(f32::INFINITY, f32::min);
        let deepest = |depths: &[f32]| depths.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        // Ease into the coarser layer so its edge never shows as a step.
        let band = next.levels[0].spacing * 4.0;
        if shallowest(&across).min(shallowest(&down)) >= band {
            grid.fill(&self.map, window, out);
            return;
        }
        self.fill_layer(index + 1, window, out);
        if deepest(&across).min(deepest(&down)) <= 0.0 {
            return;
        }
        let mut fine = vec![0.0; window.len()];
        grid.fill(&self.map, window, &mut fine);
        for ((line, fine), &dz) in out
            .chunks_exact_mut(window.cols)
            .zip(fine.chunks_exact(window.cols))
            .zip(&down)
        {
            for ((height, fine), &dx) in line.iter_mut().zip(fine).zip(&across) {
                let weight = (dx.min(dz) / band).clamp(0.0, 1.0);
                *height += (fine - *height) * weight;
            }
        }
    }

    /// Height of one 2 m lattice point, through a cache of small tiles.
    pub fn vertex(&self, x: i32, z: i32) -> f32 {
        let key = (x.div_euclid(TILE), z.div_euclid(TILE));
        let local = (z.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize;
        if let Some(tile) = self.cached().get(&key) {
            return tile[local];
        }
        let window = Window {
            level: 0,
            x: key.0 * TILE,
            z: key.1 * TILE,
            cols: TILE as usize,
            rows: TILE as usize,
        };
        let mut tile = [0.0; TILE_SAMPLES];
        self.fill(&window, &mut tile);
        let mut tiles = self.cached();
        if tiles.len() >= MAX_CACHED_TILES {
            tiles.clear();
        }
        tiles.insert(key, Arc::new(tile));
        tile[local]
    }

    fn cached(&self) -> std::sync::MutexGuard<'_, HashMap<(i32, i32), Arc<[f32; TILE_SAMPLES]>>> {
        // A panic cannot leave a tile half written, so the cache stays usable.
        self.tiles
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Bilinear height anywhere, exact on lattice points.
    pub fn sample(&self, x: f32, z: f32) -> f32 {
        let (fx, fz) = (x / TERRAIN_CELL_SIZE, z / TERRAIN_CELL_SIZE);
        let (x0, z0) = (fx.floor(), fz.floor());
        let (tx, tz) = (fx - x0, fz - z0);
        let at = |dx: i32, dz: i32| self.vertex(x0 as i32 + dx, z0 as i32 + dz);
        let near = at(0, 0);
        if tx == 0.0 && tz == 0.0 {
            return near;
        }
        let near = near + (at(1, 0) - near) * tx;
        let far = at(0, 1);
        let far = far + (at(1, 1) - far) * tx;
        near + (far - near) * tz
    }
}

/// Marks a lake's water as cleared ground.
pub(crate) fn paint_lake(
    lake: &MapLake,
    [left, top, right, bottom]: &[f32; 4],
    window: &Window,
    control: &mut [[u8; 4]],
) {
    let [x0, z0, x1, z1] = window.bounds();
    if *left > x1 || *right < x0 || *top > z1 || *bottom < z0 {
        return;
    }
    let texel = window.texel();
    let cols = window.cols as i64;
    let texel_at = |x: f32| ((x / texel).ceil() as i64 - window.x as i64).clamp(0, cols) as usize;
    let mut crossings = Vec::new();
    for (i, line) in control.chunks_exact_mut(window.cols).enumerate() {
        let z = (window.z + i as i32) as f32 * texel;
        if z < *top || z > *bottom {
            continue;
        }
        crossings.clear();
        for ring in &lake.rings {
            for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                if (a[1] > z) != (b[1] > z) {
                    crossings.push(a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]));
                }
            }
        }
        crossings.sort_by(f32::total_cmp);
        for span in crossings.chunks_exact(2) {
            for pixel in &mut line[texel_at(span[0])..texel_at(span[1])] {
                pixel[3] = 255;
            }
        }
    }
}

fn lake_bounds(lake: &MapLake) -> [f32; 4] {
    let none = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    lake.rings.iter().flatten().fold(none, |b, p| {
        [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ]
    })
}

/// Surface of the larger water that a river's point already lies in: the sea, a
/// lake or a wider river.
fn receiving_water(
    map: &MapData,
    lakes: &[[f32; 4]],
    rivers: &Corridors,
    river: usize,
    p: &RiverPoint,
) -> Option<f32> {
    if let Some(sea) = map.sea_level {
        if p.surface_y <= sea + 0.15 {
            return Some(sea);
        }
    }
    let lake = map.lakes.iter().zip(lakes).find(|(lake, bounds)| {
        let [x0, z0, x1, z1] = **bounds;
        p.x >= x0 && p.x <= x1 && p.z >= z0 && p.z <= z1 && lake.contains(p.x, p.z)
    });
    if let Some((lake, _)) = lake {
        return Some(lake.surface_y);
    }
    rivers.wider_river(p.x, p.z, p.width, river as u32)
}

fn river_strips(map: &MapData, contained: impl Fn(usize, &RiverPoint) -> bool) -> Vec<Strip> {
    let mut strips = Vec::new();
    for (index, river) in map.rivers.iter().enumerate() {
        let closed: Vec<bool> = river.points.iter().map(|p| contained(index, p)).collect();
        for (i, pair) in river.points.windows(2).enumerate() {
            let (a, b) = (&pair[0], &pair[1]);
            strips.push(Strip {
                kind: StripKind::River {
                    contained: closed[i] && closed[i + 1],
                },
                a: [a.x, a.z],
                b: [b.x, b.z],
                y: [a.surface_y, b.surface_y],
                half_width: [a.width * 0.5, b.width * 0.5],
                depth: (a.depth + b.depth) * 0.5,
                owner: index as u32,
            });
        }
    }
    strips
}

/// Everything the map draws on the ground.
fn map_strips(map: &MapData, lakes: &[[f32; 4]]) -> Vec<Strip> {
    let rivers = Corridors::new(river_strips(map, |_, _| true));
    let mut strips = river_strips(map, |index, p| {
        receiving_water(map, lakes, &rivers, index, p).is_none()
    });
    for lake in &map.lakes {
        for ring in &lake.rings {
            for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                strips.push(Strip {
                    kind: StripKind::Shore,
                    a: *a,
                    b: *b,
                    y: [lake.surface_y; 2],
                    half_width: [SHORE_HALF_WIDTH_M; 2],
                    depth: 0.0,
                    owner: 0,
                });
            }
        }
    }
    for (index, road) in map.roads.iter().enumerate() {
        let kind = match (road.class.is_paved(), road.is_bridge) {
            (true, false) => StripKind::PavedRoad,
            (true, true) => StripKind::Bridge,
            (false, false) => StripKind::Track,
            (false, true) => continue,
        };
        for pair in road.points.windows(2) {
            strips.push(Strip {
                kind,
                a: [pair[0][0], pair[0][2]],
                b: [pair[1][0], pair[1][2]],
                y: [pair[0][1], pair[1][1]],
                half_width: [road.width * 0.5; 2],
                depth: 0.0,
                owner: index as u32,
            });
        }
    }
    strips
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapdata::MapRiver;
    use crate::mapdata::{MapRoad, RiverPoint, RoadClass};

    /// Hills of an 8 m layer inside a 64 m one, with a river, a stream across
    /// the slope and a road.
    fn hills() -> Arc<MapData> {
        let layer = |half: f32, spacing: f32| {
            let side = (half * 2.0 / spacing) as u32 + 1;
            let heights: Vec<f32> = (0..side * side)
                .map(|i| {
                    let x = (i % side) as f32 * spacing - half;
                    let z = (i / side) as f32 * spacing - half;
                    600.0 + 40.0 * (x / 220.0).sin() * (z / 170.0).cos() + x * 0.02
                })
                .collect();
            MapLayer::from_metres([-half; 2], spacing, side, side, &heights)
        };
        let line = |z: f32, y: f32, width: f32| {
            (0..40)
                .map(|i| RiverPoint {
                    x: 400.0 - i as f32 * 20.0,
                    z,
                    surface_y: y - i as f32 * 0.2,
                    width,
                    depth: 2.0,
                    speed: 1.0,
                })
                .collect()
        };
        Arc::new(MapData {
            id: 9,
            layers: vec![layer(1024.0, 8.0), layer(4096.0, 64.0)],
            sea_level: Some(500.0),
            rivers: vec![
                MapRiver {
                    name: "River".into(),
                    is_stream: false,
                    points: line(100.0, 600.0, 24.0),
                },
                MapRiver {
                    name: "Stream".into(),
                    is_stream: true,
                    points: line(-200.0, 606.0, 3.0),
                },
            ],
            roads: vec![MapRoad {
                name: "Road".into(),
                class: RoadClass::Tertiary,
                is_bridge: false,
                width: 7.0,
                points: (0..40)
                    .map(|i| [i as f32 * 20.0 - 400.0, 612.0, 430.0])
                    .collect(),
            }],
            ..Default::default()
        })
    }

    #[test]
    fn heights_do_not_depend_on_the_window_they_are_read_through() {
        let ground = Ground::new(hills());
        for level in 0..6 {
            // Straddles the edge of the fine layer.
            let wide = Window {
                level,
                x: (380 >> level) - 20,
                z: -31,
                cols: 160,
                rows: 90,
            };
            let part = Window {
                x: wide.x + 37,
                z: wide.z + 11,
                cols: 21,
                rows: 33,
                ..wide
            };
            let (mut a, mut b) = (vec![0.0; wide.len()], vec![0.0; part.len()]);
            ground.fill(&wide, &mut a);
            ground.fill(&part, &mut b);
            for (i, value) in b.iter().enumerate() {
                let (x, z) = (i % part.cols + 37, i / part.cols + 11);
                assert_eq!(*value, a[z * wide.cols + x], "level {level} at {x},{z}");
            }
        }
        assert_eq!(ground.sample(12.0, -48.0), ground.vertex(6, -24));
    }

    #[test]
    fn rivers_run_in_closed_channels_and_roads_lie_on_their_beds() {
        let map = hills();
        let ground = Ground::new(map.clone());
        for river in &map.rivers {
            let bank = river.points[0].width * 0.5 + crate::corridors::RIVER_OVERLAP_M;
            for p in &river.points[1..39] {
                assert!(ground.sample(p.x, p.z) < p.surface_y - 0.1, "dry bed");
                for side in [-bank - 1.0, bank + 1.0] {
                    let shore = ground.sample(p.x, p.z + side);
                    assert!(shore > p.surface_y, "{} leaks at {}", river.name, p.x);
                }
            }
        }
        for p in &map.roads[0].points[1..39] {
            for side in [-3.5, 0.0, 3.5] {
                let bed = ground.sample(p[0], p[2] + side);
                assert!((p[1] - bed - 0.08).abs() < 0.01, "{bed}");
            }
        }
    }

    #[test]
    fn coarse_ground_never_covers_a_road_or_river() {
        let map = hills();
        let ground = Ground::new(map.clone());
        for level in 1..4 {
            let window = Window {
                level,
                x: -(256 >> level),
                z: -(256 >> level),
                cols: 512 >> level,
                rows: 512 >> level,
            };
            let mut heights = vec![0.0; window.len()];
            ground.fill(&window, &mut heights);
            let texel = window.texel();
            let at = |x: f32, z: f32| {
                let (fx, fz) = (x / texel - window.x as f32, z / texel - window.z as f32);
                let (i, j) = (fx as usize, fz as usize);
                let (tx, tz) = (fx.fract(), fz.fract());
                let h = |i: usize, j: usize| heights[j * window.cols + i];
                (h(i, j) * (1.0 - tx) + h(i + 1, j) * tx) * (1.0 - tz)
                    + (h(i, j + 1) * (1.0 - tx) + h(i + 1, j + 1) * tx) * tz
            };
            for p in &map.rivers[0].points[1..39] {
                assert!(at(p.x, p.z) < p.surface_y, "river at level {level}");
            }
            for p in &map.roads[0].points[1..39] {
                assert!(at(p[0], p[2]) < p[1], "road at level {level}");
            }
        }
    }
}
