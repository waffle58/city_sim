//! Override tiles, vertex access and chunk bookkeeping.

use super::*;

/// Vertices that differ (or once differed) from the base terrain, in raw units.
#[derive(Clone, Debug)]
pub(super) struct Tile {
    pub(super) heights: [f32; TILE_VERTICES],
    /// Height without road grading; differs from `heights` only under roads.
    pub(super) natural: [f32; TILE_VERTICES],
    pub(super) base: [f32; TILE_VERTICES],
    graded: u16,
}

impl Tile {
    fn set(&mut self, local: usize, height: f32, natural: f32) {
        let was = self.heights[local] != self.natural[local];
        let is = height != natural;
        self.graded = self.graded + is as u16 - was as u16;
        self.heights[local] = height;
        self.natural[local] = natural;
    }
}

fn tile_key(x: u32, y: u32) -> u64 {
    ((y / TILE) as u64) << 32 | (x / TILE) as u64
}

fn tile_local(x: u32, y: u32) -> usize {
    ((y % TILE) * TILE + x % TILE) as usize
}

impl Terrain {
    /// Height of the unedited source at a grid vertex, in raw units.
    pub(super) fn base_raw(&self, x: u32, y: u32) -> f32 {
        match (&self.source, &self.ground) {
            (TerrainSource::Flat { level }, _) => *level as f32,
            (TerrainSource::Map, Some(ground)) => {
                ground.sample(
                    self.origin[0] + x as f32 * self.cell_size,
                    self.origin[1] + y as f32 * self.cell_size,
                ) / HEIGHT_UNIT
            }
            (TerrainSource::Map, None) => 0.0,
        }
    }

    fn tile(&self, x: u32, y: u32) -> Option<&Tile> {
        if self.tiles.is_empty() {
            return None;
        }
        self.tiles.get(&tile_key(x, y)).map(Arc::as_ref)
    }

    /// (height, natural height) of an in-range vertex.
    pub(super) fn vertex(&self, x: u32, y: u32) -> (f32, f32) {
        match self.tile(x, y) {
            Some(tile) => {
                let local = tile_local(x, y);
                (tile.heights[local], tile.natural[local])
            }
            None => {
                let base = self.base_raw(x, y);
                (base, base)
            }
        }
    }

    pub(super) fn set_vertex(&mut self, x: u32, y: u32, height: f32, natural: f32) {
        let key = tile_key(x, y);
        if !self.tiles.contains_key(&key) {
            let (first_x, first_y) = (x - x % TILE, y - y % TILE);
            let mut heights = [0.0; TILE_VERTICES];
            for (local, value) in heights.iter_mut().enumerate() {
                *value = self.base_raw(
                    (first_x + local as u32 % TILE).min(self.cols - 1),
                    (first_y + local as u32 / TILE).min(self.rows - 1),
                );
            }
            let tile = Tile {
                heights,
                natural: heights,
                base: heights,
                graded: 0,
            };
            Arc::make_mut(&mut self.tiles).insert(key, Arc::new(tile));
        }
        let tile = Arc::make_mut(&mut self.tiles)
            .get_mut(&key)
            .expect("tile was just inserted");
        Arc::make_mut(tile).set(tile_local(x, y), height, natural);
    }

    /// Grid position and height in metres of every vertex off the base terrain.
    pub(crate) fn edited_vertices(&self) -> impl Iterator<Item = (u32, u32, f32)> + '_ {
        self.tiles.iter().flat_map(move |(&key, tile)| {
            let (x, y) = (key as u32 * TILE, (key >> 32) as u32 * TILE);
            (tile.heights.iter().zip(&tile.base).enumerate())
                .filter(|(_, (height, base))| height != base)
                .map(move |(local, (height, _))| {
                    let local = local as u32;
                    (x + local % TILE, y + local / TILE, height * HEIGHT_UNIT)
                })
                .filter(|&(x, y, _)| x < self.cols && y < self.rows)
        })
    }

    pub fn chunk_revision(&self, chunk_index: usize) -> u32 {
        self.chunk_revisions.get(&chunk_index).copied().unwrap_or(0)
    }

    pub(crate) fn touch_chunks(&mut self, chunks: impl IntoIterator<Item = usize>) {
        for index in chunks {
            let revision = self.chunk_revisions.entry(index).or_insert(0);
            *revision = revision.wrapping_add(1);
            self.dirty_chunks.insert(index);
        }
    }

    #[cfg(test)]
    pub(crate) fn heights_vec(&self) -> Vec<f32> {
        (0..self.rows)
            .flat_map(|y| (0..self.cols).map(move |x| (x, y)))
            .map(|(x, y)| self.vertex(x, y).0)
            .collect()
    }

    fn chunk_counts(cols: u32, rows: u32) -> (u32, u32) {
        let cx = ((cols - 1) + TERRAIN_CHUNK_CELLS - 1) / TERRAIN_CHUNK_CELLS;
        let cy = ((rows - 1) + TERRAIN_CHUNK_CELLS - 1) / TERRAIN_CHUNK_CELLS;
        (cx.max(1), cy.max(1))
    }

    pub fn chunks_x(&self) -> u32 {
        Self::chunk_counts(self.cols, self.rows).0
    }

    pub fn chunks_y(&self) -> u32 {
        Self::chunk_counts(self.cols, self.rows).1
    }

    /// World rectangles [min_x, min_z, max_x, max_z] of the chunks changed since
    /// the previous call.
    pub fn take_dirty_regions(&mut self) -> Vec<[f32; 4]> {
        let chunks_x = self.chunks_x() as usize;
        let chunk_m = TERRAIN_CHUNK_CELLS as f32 * self.cell_size;
        std::mem::take(&mut self.dirty_chunks)
            .into_iter()
            .map(|index| {
                let x = self.origin[0] + (index % chunks_x) as f32 * chunk_m;
                let z = self.origin[1] + (index / chunks_x) as f32 * chunk_m;
                [x, z, x + chunk_m, z + chunk_m]
            })
            .collect()
    }

    pub(super) fn index(&self, x: u32, y: u32) -> usize {
        (y * self.cols + x) as usize
    }

    /// Return every chunk that contains this grid vertex. Vertices on an
    /// internal chunk boundary are shared by both adjacent chunks (four at a
    /// corner), so every owner must be invalidated when the vertex changes.
    pub(super) fn chunk_indices_for_vertex(&self, x: u32, y: u32) -> Vec<usize> {
        let chunks_x = self.chunks_x();
        let chunks_y = self.chunks_y();
        let primary_x = (x / TERRAIN_CHUNK_CELLS).min(chunks_x - 1);
        let primary_y = (y / TERRAIN_CHUNK_CELLS).min(chunks_y - 1);
        let mut xs = vec![primary_x];
        let mut ys = vec![primary_y];
        if x > 0 && x % TERRAIN_CHUNK_CELLS == 0 {
            let previous = x / TERRAIN_CHUNK_CELLS - 1;
            if previous != primary_x {
                xs.push(previous);
            }
        }
        if y > 0 && y % TERRAIN_CHUNK_CELLS == 0 {
            let previous = y / TERRAIN_CHUNK_CELLS - 1;
            if previous != primary_y {
                ys.push(previous);
            }
        }
        let mut indices = Vec::with_capacity(xs.len() * ys.len());
        for cy in ys {
            for &cx in &xs {
                indices.push((cy * chunks_x + cx) as usize);
            }
        }
        indices
    }

    /// The chunk that grades a vertex; shared border vertices get one owner.
    pub(crate) fn owning_chunk(&self, x: u32, y: u32) -> usize {
        let cx = (x / TERRAIN_CHUNK_CELLS).min(self.chunks_x() - 1);
        let cy = (y / TERRAIN_CHUNK_CELLS).min(self.chunks_y() - 1);
        (cy * self.chunks_x() + cx) as usize
    }

    /// Chunks holding any road-graded vertex.
    pub(crate) fn graded_chunks(&self) -> std::collections::BTreeSet<usize> {
        self.tiles
            .iter()
            .filter(|(_, tile)| tile.graded > 0)
            .map(|(&key, _)| self.owning_chunk(key as u32 * TILE, (key >> 32) as u32 * TILE))
            .collect()
    }

    /// Move the vertices a chunk owns to their graded heights, given each
    /// vertex's natural height. Grading is derived state, not an edit.
    pub(crate) fn grade_chunk(&mut self, chunk: usize, graded: impl Fn(u32, u32, f32) -> f32) {
        let (chunks_x, chunks_y) = (self.chunks_x(), self.chunks_y());
        let (cx, cy) = (chunk as u32 % chunks_x, chunk as u32 / chunks_x);
        let range = |c: u32, count: u32, vertices: u32| {
            let end = if c + 1 == count {
                vertices
            } else {
                (c + 1) * TERRAIN_CHUNK_CELLS
            };
            c * TERRAIN_CHUNK_CELLS..end
        };
        let mut touched = std::collections::BTreeSet::new();
        for y in range(cy, chunks_y, self.rows) {
            for x in range(cx, chunks_x, self.cols) {
                let (height, natural) = self.vertex(x, y);
                let target = graded(x, y, natural);
                if height != target {
                    self.set_vertex(x, y, target, natural);
                    touched.extend(self.chunk_indices_for_vertex(x, y));
                }
            }
        }
        if !touched.is_empty() {
            self.touch_chunks(touched);
            self.revision += 1;
        }
    }

    pub(super) fn mark_natural_change(&mut self, x: u32, y: u32) {
        let chunk = self.owning_chunk(x, y);
        let revision = self.natural_chunk_revisions.entry(chunk).or_insert(0);
        *revision = revision.wrapping_add(1);
    }
}
