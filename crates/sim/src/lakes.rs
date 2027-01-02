//! Lakes the player makes: water poured into a hollow up to a chosen level.
//!
//! Only the spot and the wanted level are saved. The shape always follows from
//! the ground, so digging, damming and undoing keep the water where it belongs.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::flow::{balanced, Port};
use crate::ground::Window;
use crate::mapdata::MapLake;
use crate::terrain::Terrain;

/// Metres between texels, as on the terrain itself, so that no ditch is missed.
const TEXEL: f32 = crate::TERRAIN_CELL_SIZE;
/// Texels along a side of the searched square (4 km) and of its tiles.
const SIDE: usize = 2048;
const TILE: usize = 64;
/// Largest lake, in texels: 3 km2.
const MAX_TEXELS: usize = 750_000;
const MIN_DEPTH_M: f32 = 0.3;
const MIN_AREA_M2: f32 = 30.0;

pub type Ring = Vec<[f32; 2]>;

/// The water of a lake on the present ground.
#[derive(Clone, Debug)]
pub struct LakeShape {
    /// Shoreline, surface and greatest depth.
    pub lake: MapLake,
    pub area_m2: f32,
    /// The drawn outline: reaches a texel under the banks.
    pub sheet: Vec<Ring>,
    /// [min_x, min_z, max_x, max_z] of the sheet.
    pub bounds: [f32; 4],
    /// Where the water would first run over, when the search got that far.
    pub spill: Option<[f32; 2]>,
    /// Rivers in and out.
    pub ports: Vec<Port>,
    lowest: [f32; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerLake {
    pub id: u32,
    /// A spot on the lake's bed.
    pub seed: [f32; 2],
    /// The level the player chose; the water stands lower while it drains.
    pub level: f32,
    /// `None` while the ground holds no water here.
    #[serde(skip)]
    pub shape: Option<Arc<LakeShape>>,
    /// Ground revisions around the lake when `shape` was made, 0 for never.
    #[serde(skip)]
    seen: u64,
}

/// A square of searched ground.
struct Tile {
    heights: [f32; TILE * TILE],
    /// The level at which water from the spot gets here.
    reached_at: [f32; TILE * TILE],
    /// The texel it comes from.
    reached_from: [u32; TILE * TILE],
}

/// The ground around one spot, searched once and then asked for many levels.
pub struct Hollow {
    pub seed: [f32; 2],
    pub ground_y: f32,
    /// Lattice position of texel 0.
    corner: [i32; 2],
    /// Loaded as the search gets to them.
    tiles: Vec<Option<Box<Tile>>>,
    /// The level at which water runs out of the hollow, and the texel where it
    /// has left. Infinite when the search stopped at a level below that.
    spill: f32,
    escape: usize,
}

/// Tile of a texel, and its place in there.
fn place(index: usize) -> (usize, usize) {
    let (col, row) = (index % SIDE, index / SIDE);
    (
        row / TILE * (SIDE / TILE) + col / TILE,
        row % TILE * TILE + col % TILE,
    )
}

impl Hollow {
    /// The hollow a spot lies in, searched from its lowest ground, so that the
    /// levels and the water are the same wherever in it one asks.
    pub fn around(terrain: &Terrain, spot: [f32; 2]) -> Self {
        let first = Self::new(terrain, spot, None);
        match first.bed() {
            Some(bed) => Self::new(terrain, bed, None),
            None => first,
        }
    }

    /// The lowest ground under the spill level, if below the searched spot.
    fn bed(&self) -> Option<[f32; 2]> {
        let mut best = (self.ground_y - 0.01, None);
        for (t, tile) in self.tiles.iter().enumerate() {
            let Some(tile) = tile else { continue };
            let (x, z) = (t % (SIDE / TILE) * TILE, t / (SIDE / TILE) * TILE);
            for i in 0..TILE * TILE {
                if tile.reached_at[i] < self.spill && tile.heights[i] < best.0 {
                    best = (tile.heights[i], Some((z + i / TILE) * SIDE + x + i % TILE));
                }
            }
        }
        best.1.map(|index| self.texel(index))
    }

    /// Searches as far as water at `level` gets, or until it runs off for `None`.
    pub fn new(terrain: &Terrain, seed: [f32; 2], level: Option<f32>) -> Self {
        let start = SIDE / 2 * SIDE + SIDE / 2;
        let mut out = Hollow {
            seed,
            ground_y: terrain.height_at_world(seed[0], seed[1]),
            corner: seed.map(|v| (v / TEXEL).round() as i32 - SIDE as i32 / 2),
            tiles: (0..(SIDE / TILE).pow(2)).map(|_| None).collect(),
            spill: f32::INFINITY,
            escape: start,
        };
        let [x0, z0, x1, z1] = terrain.extent();
        // Lowest first, so each texel is met at the lowest level that reaches
        // it. Among equals the lower ground goes first, straight downhill.
        let mut front = BinaryHeap::new();
        out.reach(terrain, start, 0.0, start, &mut front);
        let mut met = 0;
        while let Some(Reverse((at, height, index))) = front.pop() {
            let at = f32::from_bits(at);
            if level.is_some_and(|level| at >= level) {
                break;
            }
            let (col, row) = (index % SIDE, index / SIDE);
            let [x, z] = out.texel(index);
            let on_border = col == 0 || row == 0 || col == SIDE - 1 || row == SIDE - 1;
            let outside = x <= x0 || x >= x1 || z <= z0 || z >= z1;
            met += 1;
            let at_sea = terrain.sea_covers(x, z, f32::from_bits(height));
            if on_border || outside || at_sea || met > MAX_TEXELS {
                (out.spill, out.escape) = (at, index);
                break;
            }
            for next in [index - 1, index + 1, index - SIDE, index + SIDE] {
                out.reach(terrain, next, at, index, &mut front);
            }
        }
        out
    }

    fn reach(
        &mut self,
        terrain: &Terrain,
        index: usize,
        level: f32,
        from: usize,
        front: &mut BinaryHeap<Reverse<(u32, u32, usize)>>,
    ) {
        let (tile, local) = place(index);
        let corner = self.corner;
        let tile = self.tiles[tile].get_or_insert_with(|| {
            let along = SIDE / TILE;
            let window = Window {
                level: 0,
                x: corner[0] + (tile % along * TILE) as i32,
                z: corner[1] + (tile / along * TILE) as i32,
                cols: TILE,
                rows: TILE,
            };
            let mut tile = Box::new(Tile {
                heights: [0.0; TILE * TILE],
                reached_at: [f32::INFINITY; TILE * TILE],
                reached_from: [0; TILE * TILE],
            });
            terrain.fill_heights(&window, &mut tile.heights);
            terrain.rivers.fill(&window, &mut tile.heights);
            tile
        });
        if tile.reached_at[local] == f32::INFINITY {
            // Heights are never negative, so their bits sort like them.
            let height = tile.heights[local].max(0.0);
            let at = level.max(height);
            tile.reached_at[local] = at;
            tile.reached_from[local] = from as u32;
            front.push(Reverse((at.to_bits(), height.to_bits(), index)));
        }
    }

    fn texel(&self, index: usize) -> [f32; 2] {
        let (col, row) = ((index % SIDE) as i32, (index / SIDE) as i32);
        [
            (self.corner[0] + col) as f32 * TEXEL,
            (self.corner[1] + row) as f32 * TEXEL,
        ]
    }

    /// The highest level that does not run off.
    pub fn max_level(&self) -> f32 {
        self.spill
    }

    /// Water at `level`, or at the spill level when that is lower.
    pub fn shape(&self, level: f32) -> Option<LakeShape> {
        let level = level.min(self.spill);
        let is_wet = |index: usize| {
            let (tile, local) = place(index);
            let tile = self.tiles[tile].as_ref();
            tile.is_some_and(|tile| tile.reached_at[local] < level)
        };
        let [mut left, mut top, mut right, mut bottom] = [SIDE, SIDE, 0, 0];
        for (t, tile) in self.tiles.iter().enumerate() {
            let Some(tile) = tile else { continue };
            let (x, z) = (t % (SIDE / TILE) * TILE, t / (SIDE / TILE) * TILE);
            for (i, _) in (tile.reached_at.iter().enumerate()).filter(|(_, at)| **at < level) {
                let (col, row) = (x + i % TILE, z + i / TILE);
                (left, right) = (left.min(col), right.max(col));
                (top, bottom) = (top.min(row), bottom.max(row));
            }
        }
        if left > right {
            return None;
        }
        // Two dry texels all round, so that outlines always close.
        let mut basin = Basin {
            corner: [
                self.corner[0] + left as i32 - 2,
                self.corner[1] + top as i32 - 2,
            ],
            cols: right - left + 5,
            heights: Vec::new(),
            wet: Vec::new(),
        };
        for row in 0..bottom - top + 5 {
            for col in 0..basin.cols {
                let (col, row) = ((left + col).checked_sub(2), (top + row).checked_sub(2));
                let index = match (col, row) {
                    (Some(col), Some(row)) if col < SIDE && row < SIDE => row * SIDE + col,
                    _ => {
                        basin.heights.push(f32::INFINITY);
                        basin.wet.push(false);
                        continue;
                    }
                };
                let (tile, local) = place(index);
                let tile = self.tiles[tile].as_ref();
                basin.heights.push(tile.map_or(f32::INFINITY, |tile| tile.heights[local]));
                basin.wet.push(is_wet(index));
            }
        }
        // Back along the way out to the last water.
        let spill = self.spill.is_finite().then(|| {
            let mut outlet = self.escape;
            loop {
                let (tile, local) = place(outlet);
                let from = self.tiles[tile].as_ref().map(|t| t.reached_from[local] as usize);
                match from {
                    Some(from) if from != outlet && !is_wet(outlet) => outlet = from,
                    _ => break self.texel(outlet),
                }
            }
        });
        basin.shape(level, spill)
    }
}

/// The part of a hollow that holds water.
struct Basin {
    corner: [i32; 2],
    cols: usize,
    heights: Vec<f32>,
    wet: Vec<bool>,
}

impl Basin {
    fn at(&self, x: f32, z: f32) -> [f32; 2] {
        [
            (self.corner[0] as f32 + x) * TEXEL,
            (self.corner[1] as f32 + z) * TEXEL,
        ]
    }

    fn shape(&self, level: f32, spill: Option<[f32; 2]>) -> Option<LakeShape> {
        let (cols, wet) = (self.cols, &self.wet);
        let lowest = (0..wet.len())
            .filter(|&i| wet[i])
            .min_by(|&a, &b| self.heights[a].total_cmp(&self.heights[b]))?;
        let area_m2 = wet.iter().filter(|&&wet| wet).count() as f32 * TEXEL * TEXEL;
        let shore = self.rings(wet, |inside, outside| {
            let (low, high) = (self.heights[inside], self.heights[outside]);
            if high > level && high.is_finite() {
                ((level - low) / (high - low)).clamp(0.02, 0.98)
            } else {
                0.5
            }
        });
        let mut under_banks = wet.clone();
        for i in (0..wet.len()).filter(|&i| wet[i]) {
            for row in [i - cols, i, i + cols] {
                under_banks[row - 1..=row + 1].fill(true);
            }
        }
        let sheet = self.rings(&under_banks, |_, _| 0.5);
        let none = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        let bounds = sheet.first()?.iter().fold(none, |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        });
        Some(LakeShape {
            lake: MapLake {
                name: String::new(),
                surface_y: level,
                max_depth: level - self.heights[lowest],
                rings: shore,
            },
            area_m2,
            sheet,
            bounds,
            spill,
            ports: Vec::new(),
            lowest: self.at((lowest % cols) as f32, (lowest / cols) as f32),
        })
    }

    /// Outlines of a mask, the largest first. `crossing` says how far from a
    /// wet to a dry texel the line runs.
    fn rings(&self, wet: &[bool], crossing: impl Fn(usize, usize) -> f32) -> Vec<Ring> {
        let (side, rows) = (self.cols, wet.len() / self.cols);
        // An edge is its first texel * 2, plus 1 when it runs down.
        let mut follows: HashMap<usize, usize> = HashMap::new();
        let mut starts = Vec::new();
        for row in 0..rows - 1 {
            for col in 0..side - 1 {
                let a = row * side + col;
                let corners = [a, a + 1, a + side + 1, a + side].map(|i| wet[i]);
                if corners == [false; 4] || corners == [true; 4] {
                    continue;
                }
                let edges = [a * 2, (a + 1) * 2 + 1, (a + side) * 2, a * 2 + 1];
                // Each run of wet corners is cut off by one line.
                for first in (0..4).filter(|&i| corners[i] && !corners[(i + 3) % 4]) {
                    let mut last = first;
                    while corners[(last + 1) % 4] {
                        last = (last + 1) % 4;
                    }
                    follows.insert(edges[(first + 3) % 4], edges[last]);
                    starts.push(edges[(first + 3) % 4]);
                }
            }
        }
        let mut rings = Vec::new();
        for start in starts {
            let mut ring = Ring::new();
            let mut edge = start;
            while let Some(next) = follows.remove(&edge) {
                let (a, down) = (edge / 2, edge % 2 == 1);
                let b = if down { a + side } else { a + 1 };
                let t = if wet[a] {
                    crossing(a, b)
                } else {
                    1.0 - crossing(b, a)
                };
                let (x, z) = ((a % side) as f32, (a / side) as f32);
                ring.push(if down {
                    self.at(x, z + t)
                } else {
                    self.at(x + t, z)
                });
                edge = next;
            }
            let ring = simplified(&ring, TEXEL * 0.12);
            if ring.len() >= 3 && ring_area(&ring).abs() > TEXEL * TEXEL {
                rings.push(ring);
            }
        }
        rings.sort_by(|a, b| ring_area(b).abs().total_cmp(&ring_area(a).abs()));
        rings
    }
}

fn ring_area(ring: &[[f32; 2]]) -> f32 {
    let origin = ring.first().copied().unwrap_or_default();
    let twice: f32 = ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(a, b)| {
            (a[0] - origin[0]) * (b[1] - origin[1]) - (b[0] - origin[0]) * (a[1] - origin[1])
        })
        .sum();
    twice * 0.5
}

/// Drops points closer than `tolerance` to the line between their neighbours.
fn simplified(ring: &[[f32; 2]], tolerance: f32) -> Ring {
    if ring.len() < 4 {
        return ring.to_vec();
    }
    let mut keep = vec![false; ring.len()];
    let middle = ring.len() / 2;
    keep[0] = true;
    keep[middle] = true;
    let mut spans = vec![(0, middle), (middle, ring.len())];
    while let Some((from, to)) = spans.pop() {
        let (a, b) = (ring[from], ring[to % ring.len()]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dz);
        let away = |i: usize| {
            let (x, z) = (ring[i][0] - a[0], ring[i][1] - a[1]);
            if length < 1e-4 {
                x.hypot(z)
            } else {
                (x * dz - z * dx).abs() / length
            }
        };
        let farthest = (from + 1..to).max_by(|&i, &j| away(i).total_cmp(&away(j)));
        if let Some(i) = farthest.filter(|&i| away(i) > tolerance) {
            keep[i] = true;
            spans.extend([(from, i), (i, to)]);
        }
    }
    let kept = ring.iter().zip(keep).filter(|(_, keep)| *keep);
    kept.map(|(p, _)| *p).collect()
}

impl LakeShape {
    fn is_worth_keeping(&self) -> bool {
        self.lake.max_depth >= MIN_DEPTH_M && self.area_m2 >= MIN_AREA_M2
    }

    fn with_ports(mut self, terrain: &Terrain, seed: [f32; 2]) -> Self {
        let made = &terrain.rivers;
        let mut rivers = made.index.crossings(&made.courses, &self.lake, self.bounds);
        if let Some(ground) = terrain.ground() {
            let of_map = &ground.map().rivers;
            rivers.extend(ground.flow().crossings(of_map, &self.lake, self.bounds));
        }
        let leaves = rivers.iter().any(|port| port.rate < 0.0);
        let mut spill = self.spill;
        if !rivers.is_empty() && !leaves {
            // The way out lies further than the water itself reached.
            let full = Hollow::new(terrain, seed, None);
            spill = full.shape(self.lake.surface_y).and_then(|s| s.spill);
        }
        self.ports = balanced(rivers, spill);
        self
    }

    pub fn contains(&self, x: f32, z: f32) -> bool {
        let [x0, z0, x1, z1] = self.bounds;
        x >= x0 && x <= x1 && z >= z0 && z <= z1 && self.lake.contains(x, z)
    }
}

impl Terrain {
    /// Why no lake can start at a spot, whatever its level.
    pub fn lake_spot_problem(&self, x: f32, z: f32) -> Option<&'static str> {
        let [x0, z0, x1, z1] = self.extent();
        if !(x > x0 && x < x1 && z > z0 && z < z1) {
            return Some("This is outside the city limits.");
        }
        let ground = self.height_at_world(x, z);
        let on_map_water = self.map().is_some_and(|map| {
            self.sea_covers(x, z, ground)
                || map
                    .lakes
                    .iter()
                    .any(|lake| ground < lake.surface_y && lake.contains(x, z))
        });
        (on_map_water || self.player_lake_at(x, z).is_some())
            .then_some("There is already water here.")
    }

    /// The lake that `surface_y` would give in a hollow, or why there is none.
    pub fn plan_lake(&self, hollow: &Hollow, surface_y: f32) -> Result<LakeShape, &'static str> {
        let [x, z] = hollow.seed;
        if let Some(problem) = self.lake_spot_problem(x, z) {
            return Err(problem);
        }
        if hollow.max_level() - hollow.ground_y < MIN_DEPTH_M {
            return Err("Water would run off here. Dig a hollow or raise a dam first.");
        }
        if !surface_y.is_finite() || surface_y > hollow.max_level() + 0.01 {
            return Err("The water would run over the edge. Choose a lower level.");
        }
        let shape = hollow
            .shape(surface_y)
            .filter(LakeShape::is_worth_keeping)
            .ok_or("This level is too shallow for a lake.")?;
        let floods_another = self.lakes.iter().any(|other| {
            other.shape.is_some() && shape.lake.contains(other.seed[0], other.seed[1])
        });
        if floods_another {
            return Err("This would flood another lake. Remove that one first.");
        }
        Ok(shape)
    }

    pub fn create_lake(&mut self, hollow: &Hollow, surface_y: f32) -> Result<u32, &'static str> {
        let shape = self.plan_lake(hollow, surface_y)?;
        let shape = shape.with_ports(self, hollow.seed);
        let id = self.lakes.iter().map(|lake| lake.id).max().unwrap_or(0) + 1;
        self.touch_lake(shape.bounds);
        let mut lake = PlayerLake {
            id,
            seed: shape.lowest,
            level: surface_y.min(hollow.max_level()),
            shape: Some(Arc::new(shape)),
            seen: 0,
        };
        lake.seen = self.revisions_around(&lake);
        self.lakes.push(lake);
        Ok(id)
    }

    pub fn remove_lake(&mut self, id: u32) -> bool {
        let Some(index) = self.lakes.iter().position(|lake| lake.id == id) else {
            return false;
        };
        if let Some(shape) = self.lakes.remove(index).shape {
            self.touch_lake(shape.bounds);
        }
        true
    }

    /// The player lake whose water covers a spot, the highest one if several do.
    pub fn player_lake_at(&self, x: f32, z: f32) -> Option<&PlayerLake> {
        self.lakes
            .iter()
            .filter(|lake| lake.shape.as_ref().is_some_and(|s| s.contains(x, z)))
            .max_by(|a, b| a.surface_y().total_cmp(&b.surface_y()))
    }

    /// Pours the lakes again whose ground changed. Cheap when nothing did.
    pub fn refresh_lakes(&mut self) {
        if self.lakes.is_empty() || self.lakes_seen_revision == Some(self.revision) {
            return;
        }
        let mut lakes = std::mem::take(&mut self.lakes);
        for lake in &mut lakes {
            if lake.seen == self.revisions_around(lake) {
                continue;
            }
            let before = lake.shape.take();
            lake.pour(self, before.as_deref());
            let unchanged = match (&before, &lake.shape) {
                (Some(a), Some(b)) => {
                    a.lake.surface_y == b.lake.surface_y && a.lake.rings == b.lake.rings
                }
                (None, None) => true,
                _ => false,
            };
            if !unchanged {
                for shape in [&before, &lake.shape].into_iter().flatten() {
                    self.touch_lake(shape.bounds);
                }
            }
        }
        // Touching a lake counts as a change too, so look once more at the end.
        for lake in &mut lakes {
            lake.seen = self.revisions_around(lake);
        }
        self.lakes = lakes;
        self.lakes_seen_revision = Some(self.revision);
    }

    /// Has `refresh_lakes` pour the lakes near these areas again, or all.
    pub(crate) fn recheck_lakes(&mut self, areas: Option<&[[f32; 4]]>) {
        // As far as a search goes from its spot.
        const REACH_M: f32 = SIDE as f32 * 0.5 * TEXEL;
        for lake in &mut self.lakes {
            let [x, z] = lake.seed;
            let is_near = |[x0, z0, x1, z1]: &[f32; 4]| {
                x > x0 - REACH_M && x < x1 + REACH_M && z > z0 - REACH_M && z < z1 + REACH_M
            };
            if areas.is_none_or(|areas| areas.iter().any(is_near)) {
                lake.seen = 0;
            }
        }
        self.lakes_seen_revision = None;
    }

    /// Everything drawn or planted on a lake's ground has to be done again.
    fn touch_lake(&mut self, bounds: [f32; 4]) {
        let chunks = self.chunks_in(bounds);
        self.touch_chunks(chunks);
        self.revision += 1;
        self.lakes_revision += 1;
    }

    pub(crate) fn chunks_in(&self, [x0, z0, x1, z1]: [f32; 4]) -> Vec<usize> {
        let chunk_m = crate::TERRAIN_CHUNK_CELLS as f32 * self.cell_size;
        let along = |v: f32, axis: usize, count: u32| {
            (((v - self.origin[axis]) / chunk_m).floor().max(0.0) as u32).min(count - 1)
        };
        let (cols, rows) = (self.chunks_x(), self.chunks_y());
        (along(z0, 1, rows)..=along(z1, 1, rows))
            .flat_map(|z| {
                (along(x0, 0, cols)..=along(x1, 0, cols)).map(move |x| (z * cols + x) as usize)
            })
            .collect()
    }

    /// Changes whenever ground that could matter to a lake does. Never 0.
    fn revisions_around(&self, lake: &PlayerLake) -> u64 {
        // Water below its chosen level may come back from as far as it ran.
        let reach = match &lake.shape {
            Some(shape) if shape.lake.surface_y >= lake.level => 8.0,
            _ => 2_050.0,
        };
        let [x, z] = lake.seed;
        let [x0, z0, x1, z1] = lake.shape.as_ref().map_or([x, z, x, z], |s| s.bounds);
        let around = [x0 - reach, z0 - reach, x1 + reach, z1 + reach];
        let chunks = self.chunks_in(around).into_iter();
        1 + chunks
            .map(|chunk| self.chunk_revision(chunk) as u64)
            .sum::<u64>()
    }
}

impl PlayerLake {
    /// The present surface, or the chosen level while the lake is dry.
    pub fn surface_y(&self) -> f32 {
        self.shape.as_ref().map_or(self.level, |s| s.lake.surface_y)
    }

    fn pour(&mut self, terrain: &Terrain, before: Option<&LakeShape>) {
        // Ground raised over the old deepest spot leaves the rest of the lake.
        let is_buried = terrain.height_at_world(self.seed[0], self.seed[1]) >= self.level;
        if let Some(before) = before.filter(|_| is_buried) {
            let [x0, z0, x1, z1] = before.bounds;
            let step = ((x1 - x0).max(z1 - z0) / 64.0).max(2.0);
            let (cols, rows) = (((x1 - x0) / step) as usize, ((z1 - z0) / step) as usize);
            let deepest = (0..=rows)
                .flat_map(|row| (0..=cols).map(move |col| [col, row]))
                .map(|[col, row]| [x0 + col as f32 * step, z0 + row as f32 * step])
                .filter(|p| before.lake.contains(p[0], p[1]))
                .map(|p| (terrain.height_at_world(p[0], p[1]), p))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            match deepest {
                Some((height, spot)) if height < self.level => self.seed = spot,
                _ => return,
            }
        }
        self.shape = Hollow::new(terrain, self.seed, Some(self.level))
            .shape(self.level)
            .filter(LakeShape::is_worth_keeping)
            .map(|shape| Arc::new(shape.with_ports(terrain, self.seed)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EditSource;

    /// A flat world with a 40 m wide, 4 m deep square pit at the origin.
    fn with_pit() -> (Terrain, f32) {
        let mut terrain = Terrain::flat(1024, 1024, 2.0, crate::TERRAIN_GROUND_LEVEL);
        let rim = terrain.height_at_world(500.0, 500.0);
        dig(&mut terrain, 1, [502, 522], [502, 522], rim - 4.0);
        (terrain, rim)
    }

    fn dig(terrain: &mut Terrain, stroke: u64, x: [u32; 2], y: [u32; 2], metres: f32) {
        let units = terrain.raw_at(0, 0) * metres / terrain.height_at_world(-1000.0, -1000.0);
        let cells: Vec<_> = (y[0]..=y[1])
            .flat_map(|y| (x[0]..=x[1]).map(move |x| (x, y, units)))
            .collect();
        terrain.apply_edit(EditSource::PlayerBrush(stroke), &cells);
    }

    #[test]
    fn a_pit_holds_water_to_its_rim_and_open_ground_holds_none() {
        let (mut terrain, rim) = with_pit();
        let hollow = Hollow::new(&terrain, [0.0, 0.0], None);
        assert!((hollow.max_level() - rim).abs() < 0.02);
        assert!(terrain.plan_lake(&hollow, rim + 1.0).is_err());
        let open = Hollow::new(&terrain, [300.0, 300.0], None);
        assert!(terrain.plan_lake(&open, rim).is_err());

        let id = terrain.create_lake(&hollow, rim - 1.0).unwrap();
        let lake = terrain.player_lake_at(5.0, 5.0).unwrap();
        let shape = lake.shape.clone().unwrap();
        assert!((shape.area_m2 - 1_700.0).abs() < 200.0);
        assert!((shape.lake.max_depth - 3.0).abs() < 0.05);
        assert_eq!(shape.sheet.len(), 1);
        assert!(shape.bounds[0] < -20.0 && shape.bounds[2] > 20.0);
        assert!(terrain.player_lake_at(40.0, 0.0).is_none());
        assert!(terrain.remove_lake(id) && !terrain.remove_lake(id));
        assert!(terrain.player_lake_at(5.0, 5.0).is_none());
    }

    #[test]
    fn a_hollow_gives_the_same_lake_from_its_side_as_from_its_bed() {
        let (mut terrain, rim) = with_pit();
        dig(&mut terrain, 2, [506, 510], [506, 510], rim - 6.0);
        let side = Hollow::around(&terrain, [10.0, 10.0]);
        let bed = Hollow::around(&terrain, side.seed);
        assert!((side.ground_y - (rim - 6.0)).abs() < 0.05);
        assert_eq!(side.ground_y, bed.ground_y);
        assert_eq!(side.max_level(), bed.max_level());
        // Below the shelf that was clicked, only the deep end holds water.
        let low = terrain.plan_lake(&side, rim - 4.5).unwrap();
        assert_eq!(low.area_m2, terrain.plan_lake(&bed, rim - 4.5).unwrap().area_m2);
    }

    #[test]
    fn digging_an_outlet_drains_a_lake_and_undoing_it_fills_it_again() {
        let (mut terrain, rim) = with_pit();
        let hollow = Hollow::new(&terrain, [0.0, 0.0], None);
        terrain.create_lake(&hollow, rim - 0.5).unwrap();
        // A trench 2 m deep, from the pit to the edge of the world.
        dig(&mut terrain, 2, [512, 1024], [510, 514], rim - 2.0);
        terrain.refresh_lakes();
        assert!((terrain.lakes[0].surface_y() - (rim - 2.0)).abs() < 0.05);
        let outlet = terrain.lakes[0].shape.as_ref().unwrap().spill.unwrap();
        assert!(outlet[0] > 15.0 && outlet[1].abs() < 8.0);
        terrain.revert_source(EditSource::PlayerBrush(2));
        terrain.refresh_lakes();
        assert_eq!(terrain.lakes[0].surface_y(), rim - 0.5);
        let revision = terrain.revision;
        terrain.refresh_lakes();
        assert_eq!(terrain.revision, revision);
    }

    #[test]
    fn raised_ground_leaves_an_island_and_saving_keeps_the_lake() {
        let (mut terrain, rim) = with_pit();
        let hollow = Hollow::new(&terrain, [0.0, 0.0], None);
        terrain.create_lake(&hollow, rim - 1.0).unwrap();
        dig(&mut terrain, 2, [508, 516], [508, 516], rim + 1.0);
        terrain.refresh_lakes();
        let shape = terrain.lakes[0].shape.clone().unwrap();
        assert_eq!(shape.lake.rings.len(), 2);
        assert!(!shape.contains(0.0, 0.0) && shape.contains(15.0, 15.0));

        let text = serde_json::to_string(&terrain.save_data()).unwrap();
        let loaded = Terrain::from_save_data(serde_json::from_str(&text).unwrap(), None).unwrap();
        let again = loaded.lakes[0].shape.clone().unwrap();
        assert!((again.area_m2 - shape.area_m2).abs() < 1.0);
    }
}
