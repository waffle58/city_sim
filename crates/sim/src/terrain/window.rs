//! Height and paint windows for rendering.

use super::*;

impl Terrain {
    /// Row-major flags over a vertex range; empty when no road is near or the
    /// grid is not the map's own 2 m lattice.
    pub(super) fn paved_map_roads(&self, min_x: u32, min_y: u32, max_x: u32, max_y: u32) -> Vec<bool> {
        let (Some(ground), Some([x, z])) = (&self.ground, self.lattice_origin()) else {
            return Vec::new();
        };
        ground.corridors().paved(&Window {
            level: 0,
            x: x + min_x as i32,
            z: z + min_y as i32,
            cols: (max_x - min_x + 1) as usize,
            rows: (max_y - min_y + 1) as usize,
        })
    }

    /// Whether a paved map road lies within `radius` of a spot, where no brush
    /// moves the ground.
    pub fn paved_map_road_near(&self, [x, z]: [f32; 2], radius: f32) -> bool {
        let vertex = |v: f32, axis: usize, last: u32| {
            (((v - self.origin[axis]) / self.cell_size).round().max(0.0) as u32).min(last)
        };
        let (min_x, max_x) = (vertex(x - radius, 0, self.cols - 1), vertex(x + radius, 0, self.cols - 1));
        let (min_y, max_y) = (vertex(z - radius, 1, self.rows - 1), vertex(z + radius, 1, self.rows - 1));
        let cols = (max_x - min_x + 1) as usize;
        self.paved_map_roads(min_x, min_y, max_x, max_y).iter().enumerate().any(|(i, on_road)| {
            let dx = self.origin[0] + (min_x as usize + i % cols) as f32 * self.cell_size - x;
            let dz = self.origin[1] + (min_y as usize + i / cols) as f32 * self.cell_size - z;
            *on_road && dx.hypot(dz) <= radius.max(self.cell_size)
        })
    }

    /// Lattice position of vertex (0, 0), when the grid lies on the 2 m lattice.
    pub(crate) fn lattice_origin(&self) -> Option<[i32; 2]> {
        let steps = self.origin.map(|v| v / TERRAIN_CELL_SIZE);
        (self.cell_size == TERRAIN_CELL_SIZE && steps.iter().all(|v| v.fract() == 0.0))
            .then(|| steps.map(|v| v as i32))
    }

    /// Heights in metres over a window of any level, edits and roads included.
    /// Ground outside the playable square is the map's own.
    pub fn fill_heights(&self, window: &Window, out: &mut [f32]) {
        match (&self.source, &self.ground) {
            (TerrainSource::Map, Some(ground)) => ground.fill(window, out),
            (TerrainSource::Flat { level }, _) => out.fill(*level as f32 * HEIGHT_UNIT),
            (TerrainSource::Map, None) => out.fill(0.0),
        }
        if let Some(origin) = self.lattice_origin() {
            self.add_edits(window, origin, out);
        }
    }

    /// Adds what edits and road grading changed, averaged over the vertices
    /// closest to each texel.
    fn add_edits(&self, window: &Window, origin: [i32; 2], out: &mut [f32]) {
        let step = 1i32 << window.level;
        let scale = HEIGHT_UNIT / (step * step) as f32;
        let low = [window.x * step - step / 2, window.z * step - step / 2];
        let size = [window.cols as i32 * step, window.rows as i32 * step];
        let tiles_along = |axis: usize| {
            let first = low[axis] - origin[axis];
            let last = (first + size[axis] - 1).div_euclid(TILE as i32);
            first.max(0) / TILE as i32..=last
        };
        let (xs, zs) = (tiles_along(0), tiles_along(1));
        if self.tiles.is_empty() || xs.is_empty() || zs.is_empty() {
            return;
        }
        let mut add = |key: u64, tile: &Tile| {
            let x0 = origin[0] + (key as u32 * TILE) as i32 - low[0];
            let z0 = origin[1] + ((key >> 32) as u32 * TILE) as i32 - low[1];
            for (local, (height, base)) in tile.heights.iter().zip(&tile.base).enumerate() {
                let x = (x0 + (local as u32 % TILE) as i32).div_euclid(step);
                let z = (z0 + (local as u32 / TILE) as i32).div_euclid(step);
                if height != base
                    && (0..window.cols as i32).contains(&x)
                    && (0..window.rows as i32).contains(&z)
                {
                    out[z as usize * window.cols + x as usize] += (height - base) * scale;
                }
            }
        };
        if xs.clone().count() * zs.clone().count() > self.tiles.len() {
            for (&key, tile) in self.tiles.iter() {
                let (x, z) = (key as u32 as i32, (key >> 32) as i32);
                if xs.contains(&x) && zs.contains(&z) {
                    add(key, tile);
                }
            }
            return;
        }
        for z in zs {
            for x in xs.clone() {
                let key = (z as u64) << 32 | x as u64;
                if let Some(tile) = self.tiles.get(&key) {
                    add(key, tile);
                }
            }
        }
    }

    /// Surface control of a window from the map and the player's lakes: see
    /// `Ground::paint`. Roads the player built are painted separately.
    pub fn paint(&self, window: &Window, control: &mut [[u8; 4]]) {
        if let Some(ground) = &self.ground {
            ground.paint(window, control);
        }
        for shape in self.lakes.iter().filter_map(|lake| lake.shape.as_ref()) {
            paint_lake(&shape.lake, &shape.bounds, window, control);
        }
        self.rivers.paint(window, control);
    }

    pub fn has_edits(&self) -> bool {
        !self.edits.is_empty()
    }

    /// Recompute heights from source and drop all edits.
    pub fn reset_to_source(&mut self) {
        // Only chunks with overrides can differ from the source.
        let mut changed = std::collections::BTreeSet::new();
        for &key in self.tiles.keys() {
            let (x, y) = (key as u32 * TILE, (key >> 32) as u32 * TILE);
            for (dx, dy) in [(0, 0), (TILE - 1, 0), (0, TILE - 1), (TILE - 1, TILE - 1)] {
                let (x, y) = ((x + dx).min(self.cols - 1), (y + dy).min(self.rows - 1));
                changed.extend(self.chunk_indices_for_vertex(x, y));
            }
        }
        self.tiles = Arc::default();
        self.edits.clear();
        self.natural_revision = self.natural_revision.wrapping_add(1);
        for &chunk in &changed {
            let revision = self.natural_chunk_revisions.entry(chunk).or_insert(0);
            *revision = revision.wrapping_add(1);
        }
        self.revision += 1;
        self.touch_chunks(changed);
    }
}
