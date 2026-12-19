use serde::{Deserialize, Serialize};

use crate::{HEIGHT_UNIT, TERRAIN_CELLS, TERRAIN_CELL_SIZE, TERRAIN_CHUNK_CELLS};

// ---------- Source ----------

/// What the terrain *would* be without edits. Only `Flat` today; heightmap /
/// procedural variants land later without changing how editing works.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum TerrainSource {
    Flat { level: u16 },
}

impl TerrainSource {
    pub fn base_heights(&self, cols: u32, rows: u32) -> Vec<u16> {
        match self {
            TerrainSource::Flat { level } => vec![*level; (cols * rows) as usize],
        }
    }
}

// ---------- Edits ----------

/// Who caused an edit. Deleting a road reverts its `RoadCarve`; a player
/// stroke reverts under one `PlayerBrush(id)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EditSource {
    PlayerBrush(u64),
    RoadCarve(u32),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CellEdit {
    pub x: u32,
    pub y: u32,
    pub old: u16,
    pub new: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerrainEditBatch {
    pub source: EditSource,
    pub cells: Vec<CellEdit>,
}

// ---------- Terrain ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Terrain {
    pub cols: u32,
    pub rows: u32,
    pub cell_size: f32,
    pub origin: [f32; 2],
    pub source: TerrainSource,
    pub heights: Vec<u16>,
    pub edits: Vec<TerrainEditBatch>,
    /// Overall revision. Bumped once per logical change.
    /// NOTE: `#[serde(skip)]` — deserializing a Terrain would leave this at 0
    /// (same for chunk_revision below). Terrain is currently not serialized
    /// via serde (save.rs uses `Terrain::default_world()`). If you add a
    /// terrain save shard, either populate these after load or drop serde on
    /// Terrain and hand-build like the citizen shards do.
    #[serde(skip)]
    pub revision: u32,
    /// Per-chunk edit counter, index = cy * chunks_x + cx.
    #[serde(skip)]
    pub chunk_revision: Vec<u32>,
}

/// Per-chunk render data. Not `Serialize`/`Deserialize` — the bridge turns
/// this into Godot-typed arrays on demand.
pub struct ChunkMesh {
    pub positions: Vec<[f32; 3]>, // (x, height, z) in Godot coords
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<i32>,
}

impl Terrain {
    pub fn flat(cells_x: u32, cells_y: u32, cell_size: f32, level: u16) -> Self {
        let cols = cells_x + 1;
        let rows = cells_y + 1;
        let source = TerrainSource::Flat { level };
        let heights = source.base_heights(cols, rows);
        let half_x = cells_x as f32 * cell_size * 0.5;
        let half_y = cells_y as f32 * cell_size * 0.5;
        let (cx, cy) = Self::chunk_counts(cols, rows);
        Terrain {
            cols,
            rows,
            cell_size,
            origin: [-half_x, -half_y],
            source,
            heights,
            edits: Vec::new(),
            revision: 0,
            chunk_revision: vec![0; (cx * cy) as usize],
        }
    }

    pub fn default_world() -> Self {
        Self::flat(TERRAIN_CELLS, TERRAIN_CELLS, TERRAIN_CELL_SIZE, 0)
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

    /// [min_x, min_y, max_x, max_y] of the terrain in sim units.
    pub fn extent(&self) -> [f32; 4] {
        [
            self.origin[0],
            self.origin[1],
            self.origin[0] + (self.cols - 1) as f32 * self.cell_size,
            self.origin[1] + (self.rows - 1) as f32 * self.cell_size,
        ]
    }

    fn index(&self, x: u32, y: u32) -> usize {
        (y * self.cols + x) as usize
    }

    fn chunk_index_for_cell(&self, x: u32, y: u32) -> usize {
        let cx = x / TERRAIN_CHUNK_CELLS;
        let cy = y / TERRAIN_CHUNK_CELLS;
        (cy * self.chunks_x() + cx) as usize
    }

    /// Raw height at a vertex. Out-of-range coordinates clamp to the edge.
    pub fn raw_at(&self, x: i32, y: i32) -> u16 {
        let x = x.clamp(0, self.cols as i32 - 1) as u32;
        let y = y.clamp(0, self.rows as i32 - 1) as u32;
        self.heights[self.index(x, y)]
    }

    /// Direct cell write; does NOT record an edit. Returns false if out of range.
    /// Prefer `apply_edit` for anything revertable.
    pub fn set_raw(&mut self, x: u32, y: u32, value: u16) -> bool {
        if x >= self.cols || y >= self.rows {
            return false;
        }
        let i = self.index(x, y);
        if self.heights[i] == value {
            return true;
        }
        self.heights[i] = value;
        self.revision += 1;
        let ci = self.chunk_index_for_cell(x, y);
        self.chunk_revision[ci] = self.chunk_revision[ci].wrapping_add(1);
        true
    }

    /// Apply a batch of new heights under one source. Records old values for
    /// revert. Returns the number of cells actually changed.
    pub fn apply_edit(&mut self, source: EditSource, cells: &[(u32, u32, u16)]) -> usize {
        let mut changed: Vec<CellEdit> = Vec::with_capacity(cells.len());
        for &(x, y, new) in cells {
            if x >= self.cols || y >= self.rows {
                continue;
            }
            let i = self.index(x, y);
            let old = self.heights[i];
            if old == new {
                continue;
            }
            self.heights[i] = new;
            changed.push(CellEdit { x, y, old, new });
        }
        if changed.is_empty() {
            return 0;
        }
        let mut touched = std::collections::HashSet::new();
        for c in &changed {
            touched.insert(self.chunk_index_for_cell(c.x, c.y));
        }
        for ci in touched {
            self.chunk_revision[ci] = self.chunk_revision[ci].wrapping_add(1);
        }
        self.revision += 1;
        let count = changed.len();
        self.edits.push(TerrainEditBatch { source, cells: changed });
        count
    }

    /// Undo every edit from a source, in reverse order.
    pub fn revert_source(&mut self, source: EditSource) {
        let mut touched = std::collections::HashSet::new();
        let mut changed_any = false;
        let mut i = self.edits.len();
        while i > 0 {
            i -= 1;
            if self.edits[i].source != source {
                continue;
            }
            for cell in &self.edits[i].cells {
                if cell.x < self.cols && cell.y < self.rows {
                    let idx = self.index(cell.x, cell.y);
                    self.heights[idx] = cell.old;
                    touched.insert(self.chunk_index_for_cell(cell.x, cell.y));
                    changed_any = true;
                }
            }
            self.edits.remove(i);
        }
        if changed_any {
            for ci in touched {
                self.chunk_revision[ci] = self.chunk_revision[ci].wrapping_add(1);
            }
            self.revision += 1;
        }
    }

    pub fn has_edits(&self) -> bool {
        !self.edits.is_empty()
    }

    /// Recompute heights from source and drop all edits.
    pub fn reset_to_source(&mut self) {
        self.heights = self.source.base_heights(self.cols, self.rows);
        self.edits.clear();
        self.revision += 1;
        for r in &mut self.chunk_revision {
            *r = r.wrapping_add(1);
        }
    }

    /// Bilinear-interpolated height in sim units at a world position.
    pub fn height_at(&self, wx: f32, wy: f32) -> f32 {
        let fx = ((wx - self.origin[0]) / self.cell_size).clamp(0.0, (self.cols - 1) as f32);
        let fy = ((wy - self.origin[1]) / self.cell_size).clamp(0.0, (self.rows - 1) as f32);
        let x0 = fx.floor() as i32;
        let y0 = fy.floor() as i32;
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let h00 = self.raw_at(x0, y0) as f32;
        let h10 = self.raw_at(x0 + 1, y0) as f32;
        let h01 = self.raw_at(x0, y0 + 1) as f32;
        let h11 = self.raw_at(x0 + 1, y0 + 1) as f32;
        let top = h00 + (h10 - h00) * tx;
        let bottom = h01 + (h11 - h01) * tx;
        (top + (bottom - top) * ty) * HEIGHT_UNIT
    }

    /// Raw slope gradient (raw height units per cell) at a vertex.
    pub fn raw_slope_at(&self, x: i32, y: i32) -> (i32, i32) {
        let x = x.clamp(1, self.cols as i32 - 2);
        let y = y.clamp(1, self.rows as i32 - 2);
        let dx = self.raw_at(x + 1, y) as i32 - self.raw_at(x - 1, y) as i32;
        let dy = self.raw_at(x, y + 1) as i32 - self.raw_at(x, y - 1) as i32;
        (dx, dy)
    }

    // ---------- Chunk mesh export (used by the bridge; unused until then) ----------

    fn vertex_normal(&self, gx: i32, gy: i32) -> [f32; 3] {
        let h = |x: i32, y: i32| self.raw_at(x, y) as f32 * HEIGHT_UNIT;
        let cs = self.cell_size;
        let dh_dx = if gx > 0 && gx < self.cols as i32 - 1 {
            (h(gx + 1, gy) - h(gx - 1, gy)) / (2.0 * cs)
        } else if gx == 0 {
            (h(gx + 1, gy) - h(gx, gy)) / cs
        } else {
            (h(gx, gy) - h(gx - 1, gy)) / cs
        };
        let dh_dz = if gy > 0 && gy < self.rows as i32 - 1 {
            (h(gx, gy + 1) - h(gx, gy - 1)) / (2.0 * cs)
        } else if gy == 0 {
            (h(gx, gy + 1) - h(gx, gy)) / cs
        } else {
            (h(gx, gy) - h(gx, gy - 1)) / cs
        };
        let len = (dh_dx * dh_dx + 1.0 + dh_dz * dh_dz).sqrt();
        [-dh_dx / len, 1.0 / len, -dh_dz / len]
    }

    pub fn chunk_mesh(&self, cx: u32, cy: u32) -> ChunkMesh {
        let base_x = cx * TERRAIN_CHUNK_CELLS;
        let base_y = cy * TERRAIN_CHUNK_CELLS;
        let cells_x = TERRAIN_CHUNK_CELLS.min((self.cols - 1).saturating_sub(base_x));
        let cells_y = TERRAIN_CHUNK_CELLS.min((self.rows - 1).saturating_sub(base_y));
        let vx = cells_x + 1;
        let vy = cells_y + 1;

        let mut positions = Vec::with_capacity((vx * vy) as usize);
        let mut normals = Vec::with_capacity((vx * vy) as usize);
        let mut uvs = Vec::with_capacity((vx * vy) as usize);

        for j in 0..vy {
            for i in 0..vx {
                let gx = base_x + i;
                let gy = base_y + j;
                let wx = self.origin[0] + gx as f32 * self.cell_size;
                let wz = self.origin[1] + gy as f32 * self.cell_size;
                let h = self.raw_at(gx as i32, gy as i32) as f32 * HEIGHT_UNIT;
                positions.push([wx, h, wz]);
                normals.push(self.vertex_normal(gx as i32, gy as i32));
                let u = gx as f32 / (self.cols - 1) as f32;
                let v = gy as f32 / (self.rows - 1) as f32;
                uvs.push([u, v]);
            }
        }

        let mut indices = Vec::new();
        for j in 0..cells_y {
            for i in 0..cells_x {
                let a = (j * vx + i) as i32;
                let b = a + 1;
                let c = a + vx as i32;
                let d = c + 1;
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }

        ChunkMesh { positions, normals, uvs, indices }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn height_interpolates_and_clamps() {
        let mut t = Terrain::flat(2, 2, 1.0, 0);
        assert!(t.set_raw(1, 1, 200));
        assert!(close(t.height_at(0.0, 0.0), 10.0));
        assert!(close(t.height_at(-0.5, 0.0), 5.0));
        assert!(close(t.height_at(-100.0, -100.0), 0.0));
        assert!(close(t.height_at(100.0, 100.0), 0.0));
    }

    #[test]
    fn set_raw_bumps_revision_only_when_valid() {
        let mut t = Terrain::flat(2, 2, 1.0, 0);
        assert!(!t.set_raw(3, 0, 5));
        assert_eq!(t.revision, 0);
        assert!(t.set_raw(2, 2, 5));
        assert_eq!(t.revision, 1);
    }

    #[test]
    fn apply_and_revert_by_source() {
        let mut t = Terrain::flat(4, 4, 1.0, 0);
        assert!(!t.has_edits());
        let n = t.apply_edit(EditSource::PlayerBrush(1), &[(1, 1, 100), (2, 2, 200)]);
        assert_eq!(n, 2);
        assert!(t.has_edits());
        assert_eq!(t.raw_at(1, 1), 100);
        assert_eq!(t.raw_at(2, 2), 200);
        t.revert_source(EditSource::PlayerBrush(1));
        assert!(!t.has_edits());
        assert_eq!(t.raw_at(1, 1), 0);
        assert_eq!(t.raw_at(2, 2), 0);
    }

    #[test]
    fn revert_only_the_named_source() {
        let mut t = Terrain::flat(4, 4, 1.0, 0);
        t.apply_edit(EditSource::PlayerBrush(1), &[(1, 1, 50)]);
        t.apply_edit(EditSource::RoadCarve(7), &[(2, 2, 40)]);
        t.revert_source(EditSource::RoadCarve(7));
        assert_eq!(t.raw_at(1, 1), 50);
        assert_eq!(t.raw_at(2, 2), 0);
    }

    #[test]
    fn reset_to_source_clears_all() {
        let mut t = Terrain::flat(4, 4, 1.0, 5);
        t.apply_edit(EditSource::PlayerBrush(1), &[(1, 1, 50)]);
        t.apply_edit(EditSource::RoadCarve(7), &[(2, 2, 40)]);
        t.reset_to_source();
        assert!(!t.has_edits());
        assert_eq!(t.raw_at(1, 1), 5);
        assert_eq!(t.raw_at(2, 2), 5);
    }

    #[test]
    fn chunk_revision_tracks_only_touched_chunks() {
        // 40x40 cells with chunk 16 → 3x3 chunks
        let mut t = Terrain::flat(40, 40, 1.0, 0);
        let (cx, cy) = (t.chunks_x(), t.chunks_y());
        let before: Vec<u32> = t.chunk_revision.clone();
        t.apply_edit(EditSource::PlayerBrush(1), &[(0, 0, 10)]);
        for y in 0..cy {
            for x in 0..cx {
                let i = (y * cx + x) as usize;
                let expected = x == 0 && y == 0;
                assert_eq!(t.chunk_revision[i] > before[i], expected);
            }
        }
    }

    #[test]
    fn chunk_mesh_flat_terrain_has_expected_counts() {
        let t = Terrain::flat(2, 2, 1.0, 0); // 2x2 cells = 3x3 vertices
        let m = t.chunk_mesh(0, 0);
        assert_eq!(m.positions.len(), 9);
        assert_eq!(m.normals.len(), 9);
        assert_eq!(m.uvs.len(), 9);
        assert_eq!(m.indices.len(), 24); // 4 cells * 2 tris * 3
    }
}