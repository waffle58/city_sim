//! Which of the ground below sea level the sea really reaches.
//!
//! The mask follows from the map and the present ground alone, so nothing is
//! saved. Water the map's sea covers stays wet, also when it is cut off; other
//! low ground is wet only where a way below sea level leads to it.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use crate::{
    ground::{Ground, Window},
    Terrain, TERRAIN_CELL_SIZE,
};

/// Cells along a tile; the bits of one row.
const TILE: usize = 64;
const CELLS: usize = TILE * TILE;
/// Enclosed low ground this large is an inland sea rather than a dry hollow.
const INLAND_SEA_M2: f32 = 1_000_000.0;
/// Detail and banks lower the ground of a tile by less than this.
const RELIEF_M: f32 = 4.0;
/// Steps to a neighbour and to a diagonal one, in 0.1 m.
const STRAIGHT: u32 = 20;
const DIAGONAL: u32 = 28;
const NONE: u32 = u32::MAX;

/// One bit per cell, a row per word.
type Bits = [u64; TILE];
const EMPTY: Bits = [0; TILE];
const FULL: Bits = [u64::MAX; TILE];

fn combine(a: &Bits, b: &Bits, with: impl Fn(u64, u64) -> u64) -> Bits {
    std::array::from_fn(|row| with(a[row], b[row]))
}

/// Everything in `open` that `seed` connects to within a tile.
fn spread(seed: &Bits, open: &Bits) -> Bits {
    let along = |mut seed: u64, open: u64| {
        let (mut left, mut right) = (open, open);
        for step in [1, 2, 4, 8, 16, 32] {
            seed |= left & (seed << step);
            left &= left << step;
        }
        for step in [1, 2, 4, 8, 16, 32] {
            seed |= right & (seed >> step);
            right &= right >> step;
        }
        seed
    };
    let mut out = combine(seed, open, |a, b| a & b);
    loop {
        let before = out;
        let mut last = 0;
        for row in (0..TILE).chain((0..TILE).rev()) {
            out[row] = along(out[row] | (last & open[row]), open[row]);
            last = out[row];
        }
        if out == before {
            return out;
        }
    }
}

/// The cells of the next tile that touch `wet` ones across an edge. Sides are
/// west, east, north and south.
fn across(wet: &Bits, side: usize) -> Bits {
    let mut out = EMPTY;
    match side {
        0 => (0..TILE).for_each(|row| out[row] = (wet[row] & 1) << 63),
        1 => (0..TILE).for_each(|row| out[row] = wet[row] >> 63),
        2 => out[TILE - 1] = wet[0],
        _ => out[0] = wet[TILE - 1],
    }
    out
}

/// A tile of the unedited map.
enum Natural {
    Dry,
    Sea,
    Mixed(Box<Mixed>),
}

struct Mixed {
    low: Bits,
    wet: Bits,
}

/// The sea of the unedited map, in tiles over the whole drawn world.
struct NaturalSea {
    level: f32,
    /// Lattice position of the first cell.
    corner: [i32; 2],
    cols: usize,
    rows: usize,
    tiles: Vec<Natural>,
}

impl NaturalSea {
    /// `origin` is the lattice position of the terrain's first vertex.
    fn new(ground: &Ground, origin: [i32; 2], level: f32) -> Self {
        let [x0, z0, x1, z1] = ground.map().extent();
        let tile = |v: f32, axis: usize| {
            ((v / TERRAIN_CELL_SIZE).floor() as i32 - origin[axis]).div_euclid(TILE as i32)
        };
        let first = [tile(x0, 0), tile(z0, 1)];
        let mut out = NaturalSea {
            level,
            corner: [0, 1].map(|axis| origin[axis] + first[axis] * TILE as i32),
            cols: (tile(x1, 0) - first[0] + 1) as usize,
            rows: (tile(z1, 1) - first[1] + 1) as usize,
            tiles: Vec::new(),
        };
        out.tiles = out.classify(ground);
        out.flood(ground);
        out
    }

    fn classify(&self, ground: &Ground) -> Vec<Natural> {
        let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
        let (next, found) = (AtomicUsize::new(0), std::sync::Mutex::new(Vec::new()));
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| loop {
                    let row = next.fetch_add(1, Ordering::Relaxed);
                    if row >= self.rows {
                        break;
                    }
                    let tiles = self.classify_row(ground, row);
                    found.lock().unwrap().push((row, tiles));
                });
            }
        });
        let mut rows = found.into_inner().unwrap();
        rows.sort_by_key(|(row, _)| *row);
        rows.into_iter().flat_map(|(_, tiles)| tiles).collect()
    }

    fn classify_row(&self, ground: &Ground, row: usize) -> Vec<Natural> {
        // Smooth ground every 8 m settles most tiles.
        const COARSE: usize = TILE / 4;
        let coarse = Window {
            level: 2,
            x: self.corner[0].div_euclid(4) - 1,
            z: (self.corner[1] + (row * TILE) as i32).div_euclid(4) - 1,
            cols: self.cols * COARSE + 3,
            rows: COARSE + 3,
        };
        let mut heights = vec![0.0; coarse.len()];
        ground.fill_smooth(&coarse, &mut heights);
        let mut fine = vec![0.0; CELLS];
        (0..self.cols)
            .map(|col| {
                let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
                for line in heights.chunks_exact(coarse.cols) {
                    for &y in &line[col * COARSE..][..COARSE + 3] {
                        (low, high) = (low.min(y), high.max(y));
                    }
                }
                // The ground may swing a little further between the samples.
                let swing = (high - low) * 0.15;
                let window = self.window(row * self.cols + col);
                let bed = ground.corridors().lowest_near(&window);
                if low - swing > self.level + RELIEF_M && bed.is_none_or(|y| y > self.level) {
                    return Natural::Dry;
                }
                if high + swing < self.level && bed.is_none() {
                    return Natural::Sea;
                }
                ground.fill(&window, &mut fine);
                let mut low = EMPTY;
                for (i, _) in fine.iter().enumerate().filter(|(_, y)| **y < self.level) {
                    low[i / TILE] |= 1 << (i % TILE);
                }
                match low {
                    EMPTY => Natural::Dry,
                    FULL => Natural::Sea,
                    _ => Natural::Mixed(Box::new(Mixed { low, wet: EMPTY })),
                }
            })
            .collect()
    }

    fn window(&self, tile: usize) -> Window {
        Window {
            level: 0,
            x: self.corner[0] + (tile % self.cols * TILE) as i32,
            z: self.corner[1] + (tile / self.cols * TILE) as i32,
            cols: TILE,
            rows: TILE,
        }
    }

    /// Keeps the low ground that is open water, and dries the rest.
    fn flood(&mut self, ground: &Ground) {
        let mut seen: Vec<Bits> = Vec::new();
        let mut slots = vec![NONE; self.tiles.len()];
        for (slot, tile) in slots.iter_mut().zip(&self.tiles) {
            if !matches!(tile, Natural::Dry) {
                *slot = seen.len() as u32;
                seen.push(EMPTY);
            }
        }
        for start in 0..self.tiles.len() {
            while slots[start] != NONE {
                let left = combine(&self.low(start), &seen[slots[start] as usize], |a, b| a & !b);
                let Some(row) = left.iter().position(|bits| *bits != 0) else {
                    break;
                };
                let col = left[row].trailing_zeros();
                let mut seed = EMPTY;
                seed[row] = 1 << col;
                let corner = self.window(start);
                let spot = [corner.x + col as i32, corner.z + row as i32]
                    .map(|v| v as f32 * TERRAIN_CELL_SIZE);

                let (mut body, mut cells, mut is_open) = (Vec::new(), 0u64, false);
                let mut front = vec![(start, seed)];
                while let Some((tile, seed)) = front.pop() {
                    if slots[tile] == NONE {
                        continue;
                    }
                    let seen = &mut seen[slots[tile] as usize];
                    let open = combine(&self.low(tile), seen, |a, b| a & !b);
                    let wet = spread(&seed, &open);
                    if wet == EMPTY {
                        continue;
                    }
                    *seen = combine(seen, &wet, |a, b| a | b);
                    cells += wet.iter().map(|bits| bits.count_ones() as u64).sum::<u64>();
                    for side in 0..4 {
                        let seed = across(&wet, side);
                        if seed != EMPTY {
                            match self.beside(tile, side) {
                                Some(next) => front.push((next, seed)),
                                None => is_open = true,
                            }
                        }
                    }
                    // Tiles of open water are one piece and need no bits.
                    let is_mixed = matches!(self.tiles[tile], Natural::Mixed(_));
                    body.push((tile, is_mixed.then(|| Box::new(wet))));
                }
                let area = cells as f32 * TERRAIN_CELL_SIZE.powi(2);
                // The bed of a deep lake is low ground too.
                let is_sea = is_open
                    || area >= INLAND_SEA_M2 && ground.lake_at(spot[0], spot[1]).is_none();
                for (tile, bits) in body {
                    match (&mut self.tiles[tile], bits) {
                        (Natural::Mixed(mixed), Some(bits)) if is_sea => {
                            mixed.wet = combine(&mixed.wet, &bits, |a, b| a | b);
                        }
                        (natural @ Natural::Sea, _) if !is_sea => {
                            *natural = Natural::Mixed(Box::new(Mixed { low: FULL, wet: EMPTY }));
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn beside(&self, tile: usize, side: usize) -> Option<usize> {
        let (col, row) = (tile % self.cols, tile / self.cols);
        match side {
            0 => (col > 0).then(|| tile - 1),
            1 => (col + 1 < self.cols).then_some(tile + 1),
            2 => (row > 0).then(|| tile - self.cols),
            _ => (row + 1 < self.rows).then_some(tile + self.cols),
        }
    }

    fn low(&self, tile: usize) -> Bits {
        match &self.tiles[tile] {
            Natural::Dry => EMPTY,
            Natural::Sea => FULL,
            Natural::Mixed(mixed) => mixed.low,
        }
    }

    fn wet(&self, tile: usize) -> Bits {
        match &self.tiles[tile] {
            Natural::Dry => EMPTY,
            Natural::Sea => FULL,
            Natural::Mixed(mixed) => mixed.wet,
        }
    }

    /// Tile and cell of a lattice point.
    fn place(&self, x: i32, z: i32) -> Option<(usize, usize)> {
        let (x, z) = (x - self.corner[0], z - self.corner[1]);
        let (cols, rows) = ((self.cols * TILE) as i32, (self.rows * TILE) as i32);
        ((0..cols).contains(&x) && (0..rows).contains(&z)).then(|| {
            let (x, z) = (x as usize, z as usize);
            (z / TILE * self.cols + x / TILE, z % TILE * TILE + x % TILE)
        })
    }
}

/// A tile where edits changed the water.
#[derive(PartialEq)]
struct Changed {
    wet: Bits,
    /// Metres along the water from the map's sea, for water that is new.
    travel: Option<Box<[u16; CELLS]>>,
}

/// Where the sea is, for one state of the ground. Shared between threads.
pub struct SeaMask {
    ground: Arc<Ground>,
    origin: [i32; 2],
    natural: Arc<NaturalSea>,
    changed: HashMap<u32, Changed>,
}

impl std::fmt::Debug for SeaMask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SeaMask({} changed tiles)", self.changed.len())
    }
}

/// A tile being flooded.
struct Work {
    tile: usize,
    low: Bits,
    /// The map's own sea that is still below sea level.
    sea: Bits,
    /// 0.1 m from the map's sea; `NONE` where the water has not come.
    travel: Option<Box<[u32; CELLS]>>,
}

fn has(bits: &Bits, cell: usize) -> bool {
    bits[cell / TILE] >> (cell % TILE) & 1 != 0
}

impl SeaMask {
    /// `None` without a sea, or when the grid is not the map's own 2 m lattice.
    /// The first mask of a map takes a while; later ones reuse its sea.
    fn of(terrain: &Terrain) -> Option<Self> {
        let ground = terrain.ground()?;
        let level = ground.map().sea_level?;
        let origin = terrain.lattice_origin()?;
        let natural = match &terrain.sea {
            Some(old) if Arc::ptr_eq(&old.ground, ground) && old.origin == origin => {
                Arc::clone(&old.natural)
            }
            _ => Arc::new(NaturalSea::new(ground, origin, level)),
        };

        let mut slots = vec![NONE; natural.tiles.len()];
        let mut work: Vec<Work> = Vec::new();
        let open = |tile: usize, slots: &mut Vec<u32>, work: &mut Vec<Work>| {
            if slots[tile] == NONE {
                slots[tile] = work.len() as u32;
                let (low, sea) = (natural.low(tile), natural.wet(tile));
                work.push(Work { tile, low, sea, travel: None });
            }
            slots[tile] as usize
        };
        for (x, z, height) in terrain.edited_vertices() {
            if let Some((tile, cell)) = natural.place(origin[0] + x as i32, origin[1] + z as i32) {
                let slot = open(tile, &mut slots, &mut work);
                let (bits, bit) = (&mut work[slot].low[cell / TILE], 1 << (cell % TILE));
                *bits = if height < level { *bits | bit } else { *bits & !bit };
            }
        }
        for work in &mut work {
            work.sea = combine(&work.sea, &work.low, |a, b| a & b);
        }

        // Dug ground beside the sea is where new water comes in.
        let mut front = BinaryHeap::new();
        for entry in &work {
            let dug = combine(&entry.low, &entry.sea, |a, b| a & !b);
            if dug == EMPTY {
                continue;
            }
            let sea = &entry.sea;
            let mut near: Bits = std::array::from_fn(|row| {
                let above = if row > 0 { sea[row - 1] } else { 0 };
                let below = sea.get(row + 1).copied().unwrap_or(0);
                sea[row] << 1 | sea[row] >> 1 | above | below
            });
            for side in 0..4 {
                let Some(next) = natural.beside(entry.tile, side) else {
                    continue;
                };
                let sea = match slots[next] {
                    NONE => natural.wet(next),
                    slot => work[slot as usize].sea,
                };
                near = combine(&near, &across(&sea, side ^ 1), |a, b| a | b);
            }
            for (row, mut bits) in combine(&near, &dug, |a, b| a & b).into_iter().enumerate() {
                while bits != 0 {
                    let cell = row * TILE + bits.trailing_zeros() as usize;
                    front.push(Reverse((STRAIGHT, entry.tile as u32, cell as u32)));
                    bits &= bits - 1;
                }
            }
        }

        while let Some(Reverse((far, tile, cell))) = front.pop() {
            let (tile, cell) = (tile as usize, cell as usize);
            let slot = open(tile, &mut slots, &mut work);
            let travel = work[slot].travel.get_or_insert_with(|| Box::new([NONE; CELLS]));
            if travel[cell] <= far {
                continue;
            }
            travel[cell] = far;
            let corner = natural.window(tile);
            let (x, z) = (corner.x + (cell % TILE) as i32, corner.z + (cell / TILE) as i32);
            // Low ground beside it, and how far the water there has come.
            let mut low_at = |dx: i32, dz: i32| {
                let (tile, cell) = natural.place(x + dx, z + dz)?;
                let slot = open(tile, &mut slots, &mut work);
                let beside = &work[slot];
                has(&beside.low, cell).then(|| {
                    let old = beside.travel.as_ref().map_or(NONE, |travel| travel[cell]);
                    let old = if has(&beside.sea, cell) { 0 } else { old };
                    (tile as u32, cell as u32, old)
                })
            };
            let mut reach = |next: Option<(u32, u32, u32)>, step: u32| {
                if let Some((tile, cell, old)) = next {
                    if far + step < old {
                        front.push(Reverse((far + step, tile, cell)));
                    }
                }
            };
            let sides = [low_at(-1, 0), low_at(1, 0), low_at(0, -1), low_at(0, 1)];
            for side in sides {
                reach(side, STRAIGHT);
            }
            // Water does not squeeze between two dry corners.
            for (a, b, dx, dz) in [(0, 2, -1, -1), (1, 2, 1, -1), (0, 3, -1, 1), (1, 3, 1, 1)] {
                if sides[a].is_some() && sides[b].is_some() {
                    reach(low_at(dx, dz), DIAGONAL);
                }
            }
        }

        let mut changed = HashMap::new();
        for entry in work {
            let mut wet = entry.sea;
            let travel = entry.travel.map(|far| {
                let mut metres = Box::new([0u16; CELLS]);
                for (cell, &far) in far.iter().enumerate().filter(|(_, far)| **far != NONE) {
                    wet[cell / TILE] |= 1 << (cell % TILE);
                    metres[cell] = (far / 10).min(u16::MAX as u32) as u16;
                }
                metres
            });
            if travel.is_some() || wet != natural.wet(entry.tile) {
                changed.insert(entry.tile as u32, Changed { wet, travel });
            }
        }
        Some(SeaMask {
            ground: Arc::clone(ground),
            origin,
            natural,
            changed,
        })
    }

    /// Whether the sea covers a cell. Low ground outside the drawn world is open sea.
    fn is_wet(&self, x: i32, z: i32) -> bool {
        self.natural.place(x, z).is_none_or(|(tile, cell)| {
            match (self.changed.get(&(tile as u32)), &self.natural.tiles[tile]) {
                (Some(changed), _) => has(&changed.wet, cell),
                (None, Natural::Mixed(mixed)) => has(&mixed.wet, cell),
                (None, natural) => matches!(natural, Natural::Sea),
            }
        })
    }

    /// Marks the texels of a window where low ground is dry: 255 there, 0
    /// elsewhere. Ground above the sea takes the mark over from the low ground
    /// beside it, so that blending between texels leaves no water on the rim of
    /// a pit; between water and a dry pit it is 128. `heights` holds the ground
    /// of the window grown by one texel.
    pub fn fill_dry(&self, window: &Window, heights: &[f32], out: &mut [u8]) {
        let level = self.natural.level;
        let wide = window.grown(1);
        assert!(heights.len() == wide.len() && out.len() == window.len());
        out.fill(0);
        let step = 1i32 << window.level;
        let is_dry = |i: usize| {
            let x = (wide.x + (i % wide.cols) as i32) * step;
            let z = (wide.z + (i / wide.cols) as i32) * step;
            if self.is_wet(x, z) {
                return false;
            }
            // A coarse texel stands for the ground around it: any water there counts.
            let around = [0, -step, step, -step / 2, step / 2];
            let is_coarse = window.level > 0;
            !(is_coarse && around.iter().any(|dz| around.iter().any(|dx| self.is_wet(x + dx, z + dz))))
        };
        let mut dry = vec![false; wide.len()];
        let mut any = false;
        for (i, _) in heights.iter().enumerate().filter(|(_, y)| **y < level) {
            dry[i] = is_dry(i);
            any |= dry[i];
        }
        if !any {
            return;
        }
        for (i, out) in out.iter_mut().enumerate() {
            let at = (i / window.cols + 1) * wide.cols + i % window.cols + 1;
            if heights[at] < level {
                *out = if dry[at] { 255 } else { 0 };
                continue;
            }
            let (mut beside_dry, mut beside_wet) = (false, false);
            for row in [at - wide.cols, at, at + wide.cols] {
                for near in row - 1..=row + 1 {
                    beside_dry |= dry[near];
                    beside_wet |= heights[near] < level && !dry[near];
                }
            }
            *out = match (beside_dry, beside_wet) {
                (true, true) => 128,
                (true, false) => 255,
                _ => 0,
            };
        }
    }

    /// World areas with ground below sea level that the sea does not reach.
    fn dry_areas(&self) -> Vec<[f32; 4]> {
        let natural = &self.natural;
        let is_dry = |tile: &usize| {
            let wet = match self.changed.get(&(*tile as u32)) {
                Some(changed) => changed.wet,
                None => natural.wet(*tile),
            };
            // Edited tiles count even when only the edits are low.
            self.changed.contains_key(&(*tile as u32)) || natural.low(*tile) != wet
        };
        let tiles = (0..natural.tiles.len()).filter(is_dry);
        tiles.map(|tile| natural.window(tile).grown(1).bounds()).collect()
    }

    /// Metres along the water from the map's sea to a spot that edits flooded;
    /// 0 in the map's sea, `None` on dry ground.
    pub fn travel(&self, x: f32, z: f32) -> Option<f32> {
        let [x, z] = [x, z].map(|v| (v / TERRAIN_CELL_SIZE).round() as i32);
        if !self.is_wet(x, z) {
            return None;
        }
        let (tile, cell) = self.natural.place(x, z)?;
        let changed = self.changed.get(&(tile as u32));
        let travel = changed.and_then(|changed| changed.travel.as_ref());
        Some(travel.map_or(0.0, |travel| travel[cell] as f32))
    }

    /// World areas whose water differs from another mask of the same map;
    /// `None` when the masks belong to different maps.
    fn differences(&self, old: &SeaMask) -> Option<Vec<[f32; 4]>> {
        if !Arc::ptr_eq(&self.natural, &old.natural) {
            return None;
        }
        let gone = old.changed.keys().filter(|tile| !self.changed.contains_key(tile));
        let tiles = self.changed.keys().chain(gone);
        let differing = tiles.filter(|tile| self.changed.get(tile) != old.changed.get(tile));
        let area = |tile: &u32| self.natural.window(*tile as usize).grown(1).bounds();
        Some(differing.map(area).collect())
    }
}

impl Terrain {
    /// Whether the sea covers a spot, given the ground's height there. Until
    /// the first mask is ready all low ground counts as sea.
    pub(crate) fn sea_covers(&self, x: f32, z: f32, ground_y: f32) -> bool {
        let sea = self.map().and_then(|map| map.sea_level);
        if !sea.is_some_and(|sea| ground_y < sea) {
            return false;
        }
        let Some(mask) = &self.sea else {
            return true;
        };
        // A slope between a wet vertex and a dry one is wet up to sea level.
        let [x, z] = [x, z].map(|v| v / TERRAIN_CELL_SIZE);
        let xs = x.floor() as i32..=x.ceil() as i32;
        let mut zs = z.floor() as i32..=z.ceil() as i32;
        zs.any(|z| xs.clone().any(|x| mask.is_wet(x, z)))
    }

    pub fn sea_mask(&self) -> Option<&Arc<SeaMask>> {
        self.sea.as_ref()
    }

    /// The sea's surface over a spot, if the sea covers it.
    pub fn sea_surface(&self, x: f32, z: f32) -> Option<f32> {
        let sea = self.map()?.sea_level?;
        self.sea_covers(x, z, self.height_at_world(x, z)).then_some(sea)
    }

    /// Takes a new mask over, and has the lakes near changed water poured
    /// again. Returns the world areas that now look different.
    fn set_sea(&mut self, mask: Option<SeaMask>) -> Vec<[f32; 4]> {
        let areas = match (&mask, &self.sea) {
            (Some(new), Some(old)) => new.differences(old),
            (None, None) => Some(Vec::new()),
            _ => None,
        };
        // Without a mask all low ground is drawn as sea.
        let drawn = areas.clone().unwrap_or_else(|| {
            let masks = mask.iter().chain(self.sea.as_deref());
            masks.flat_map(SeaMask::dry_areas).collect()
        });
        self.sea = mask.map(Arc::new);
        if areas.as_ref().is_none_or(|areas| !areas.is_empty()) {
            self.sea_revision += 1;
            self.recheck_lakes(areas.as_deref());
        }
        drawn
    }

    /// Works the mask out now, on this thread. `SeaWatch` does it on another.
    pub fn refresh_sea(&mut self) {
        let mask = SeaMask::of(self);
        self.set_sea(mask);
    }
}

/// Keeps a terrain's mask up to date from a thread of its own.
#[derive(Default)]
pub struct SeaWatch {
    /// The terrain and revision last asked for.
    asked: Option<(u64, u32)>,
    answer: Option<Receiver<Option<SeaMask>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl SeaWatch {
    /// Takes a finished mask over and starts on the next one when the ground
    /// changed. Cheap; call it every frame while no stroke is going on.
    /// Returns the world areas to draw again when it handed the terrain a mask.
    pub fn poll(&mut self, terrain: &mut Terrain) -> Option<Vec<[f32; 4]>> {
        let mut changed = None;
        if let Some(answer) = &self.answer {
            match answer.try_recv() {
                Err(TryRecvError::Empty) => return None,
                Ok(mask) if self.asked.is_some_and(|(id, _)| id == terrain.instance_id()) => {
                    changed = Some(terrain.set_sea(mask));
                }
                // Another city was loaded meanwhile, or the thread failed.
                _ => {}
            }
            self.answer = None;
        }
        let now = (terrain.instance_id(), terrain.revision);
        if self.asked != Some(now) && terrain.map().is_some_and(|map| map.sea_level.is_some()) {
            self.asked = Some(now);
            let (send, answer) = channel();
            let ground = terrain.snapshot();
            let work = move || drop(send.send(SeaMask::of(&ground)));
            let thread = std::thread::Builder::new().name("sea mask".into());
            self.thread = thread.spawn(work).ok();
            self.answer = self.thread.is_some().then_some(answer);
        }
        changed
    }

    pub fn is_busy(&self) -> bool {
        self.answer.is_some()
    }
}

impl Drop for SeaWatch {
    /// The game unloads this library when it quits, which would crash a thread
    /// that is still in it.
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests;
