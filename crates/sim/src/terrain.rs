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
    pub lod2_indices: Vec<i32>,
    pub lod4_indices: Vec<i32>,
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

    /// [min_x, min_z, max_x, max_z] of the terrain in world metres.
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

    /// Return every chunk that contains this grid vertex. Vertices on an
    /// internal chunk boundary are shared by both adjacent chunks (four at a
    /// corner), so every owner must be invalidated when the vertex changes.
    fn chunk_indices_for_vertex(&self, x: u32, y: u32) -> Vec<usize> {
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
        for ci in self.chunk_indices_for_vertex(x, y) {
            self.chunk_revision[ci] = self.chunk_revision[ci].wrapping_add(1);
        }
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
            touched.extend(self.chunk_indices_for_vertex(c.x, c.y));
        }
        for ci in touched {
            self.chunk_revision[ci] = self.chunk_revision[ci].wrapping_add(1);
        }
        self.revision += 1;
        let count = changed.len();
        self.edits.push(TerrainEditBatch {
            source,
            cells: changed,
        });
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
                    touched.extend(self.chunk_indices_for_vertex(cell.x, cell.y));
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

    /// Bilinear-interpolated world height in metres at a world position in metres.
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

    /// Height on the exact base-LOD triangle surface emitted by `chunk_mesh`.
    ///
    /// Each terrain cell is triangulated as [a,b,c] and [b,d,c], where
    /// a=(0,0), b=(1,0), c=(0,1), d=(1,1). This deliberately differs from
    /// `height_at`, which returns a bilinear patch and is retained for callers
    /// that need smooth bilinear interpolation rather than rendered-mesh height.
    pub fn height_at_mesh_surface(&self, wx: f32, wz: f32) -> f32 {
        if self.cols < 2 || self.rows < 2 {
            return 0.0;
        }
        let fx = ((wx - self.origin[0]) / self.cell_size).clamp(0.0, (self.cols - 1) as f32);
        let fz = ((wz - self.origin[1]) / self.cell_size).clamp(0.0, (self.rows - 1) as f32);
        let x0 = (fx.floor() as i32).min(self.cols as i32 - 2);
        let z0 = (fz.floor() as i32).min(self.rows as i32 - 2);
        let tx = fx - x0 as f32;
        let tz = fz - z0 as f32;
        let a = self.raw_at(x0, z0) as f32 * HEIGHT_UNIT;
        let b = self.raw_at(x0 + 1, z0) as f32 * HEIGHT_UNIT;
        let c = self.raw_at(x0, z0 + 1) as f32 * HEIGHT_UNIT;
        let d = self.raw_at(x0 + 1, z0 + 1) as f32 * HEIGHT_UNIT;

        if tx + tz <= 1.0 {
            a + tx * (b - a) + tz * (c - a)
        } else {
            (1.0 - tz) * b + (tx + tz - 1.0) * d + (1.0 - tx) * c
        }
    }

    /// Raw slope gradient (raw height units per cell) at a vertex.
    pub fn raw_slope_at(&self, x: i32, y: i32) -> (i32, i32) {
        let x = x.clamp(1, self.cols as i32 - 2);
        let y = y.clamp(1, self.rows as i32 - 2);
        let dx = self.raw_at(x + 1, y) as i32 - self.raw_at(x - 1, y) as i32;
        let dy = self.raw_at(x, y + 1) as i32 - self.raw_at(x, y - 1) as i32;
        (dx, dy)
    }

    /// Cast a ray against the exact triangle surface exported by `chunk_mesh`.
    ///
    /// The direction is normalized internally, so `max_distance` is measured
    /// in metres. The returned point uses [x, height, z] Godot world coordinates.
    pub fn raycast_surface(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
    ) -> Option<[f32; 3]> {
        if self.cols < 2
            || self.rows < 2
            || !self.cell_size.is_finite()
            || self.cell_size <= 0.0
            || !max_distance.is_finite()
            || max_distance < 0.0
            || origin.iter().any(|v| !v.is_finite())
            || direction.iter().any(|v| !v.is_finite())
        {
            return None;
        }

        let dir_len = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt();
        if dir_len < 1.0e-8 {
            return None;
        }
        let dir = [
            direction[0] / dir_len,
            direction[1] / dir_len,
            direction[2] / dir_len,
        ];

        let bounds = self.extent();
        let mut t_enter = 0.0f32;
        let mut t_exit = max_distance;
        for (o, d, min, max) in [
            (origin[0], dir[0], bounds[0], bounds[2]),
            (origin[2], dir[2], bounds[1], bounds[3]),
        ] {
            if d.abs() < 1.0e-8 {
                if o < min || o > max {
                    return None;
                }
            } else {
                let a = (min - o) / d;
                let b = (max - o) / d;
                t_enter = t_enter.max(a.min(b));
                t_exit = t_exit.min(a.max(b));
                if t_enter > t_exit {
                    return None;
                }
            }
        }
        if t_exit < 0.0 || t_enter > max_distance {
            return None;
        }
        t_enter = t_enter.max(0.0);

        // Start just inside the first cell to make boundary traversal
        // unambiguous for rays travelling in the negative grid direction.
        let start_t = (t_enter + 1.0e-5).min(t_exit);
        let start_x = origin[0] + dir[0] * start_t;
        let start_z = origin[2] + dir[2] * start_t;
        let cells_x = self.cols - 1;
        let cells_y = self.rows - 1;
        let grid_x = (start_x - self.origin[0]) / self.cell_size;
        let grid_y = (start_z - self.origin[1]) / self.cell_size;
        let mut cell_x = (grid_x.floor() as i32).clamp(0, cells_x as i32 - 1);
        let mut cell_y = (grid_y.floor() as i32).clamp(0, cells_y as i32 - 1);

        let step_x = if dir[0] > 1.0e-8 {
            1
        } else if dir[0] < -1.0e-8 {
            -1
        } else {
            0
        };
        let step_y = if dir[2] > 1.0e-8 {
            1
        } else if dir[2] < -1.0e-8 {
            -1
        } else {
            0
        };
        let delta_x = if step_x == 0 {
            f32::INFINITY
        } else {
            self.cell_size / dir[0].abs()
        };
        let delta_y = if step_y == 0 {
            f32::INFINITY
        } else {
            self.cell_size / dir[2].abs()
        };
        let next_x = if step_x > 0 {
            self.origin[0] + (cell_x + 1) as f32 * self.cell_size
        } else {
            self.origin[0] + cell_x as f32 * self.cell_size
        };
        let next_z = if step_y > 0 {
            self.origin[1] + (cell_y + 1) as f32 * self.cell_size
        } else {
            self.origin[1] + cell_y as f32 * self.cell_size
        };
        let mut max_x = if step_x == 0 {
            f32::INFINITY
        } else {
            (next_x - origin[0]) / dir[0]
        };
        let mut max_y = if step_y == 0 {
            f32::INFINITY
        } else {
            (next_z - origin[2]) / dir[2]
        };
        let mut cell_t = t_enter;

        loop {
            if cell_x < 0
                || cell_y < 0
                || cell_x >= cells_x as i32
                || cell_y >= cells_y as i32
                || cell_t > t_exit + 1.0e-4
            {
                break;
            }

            let cell_end = max_x.min(max_y).min(t_exit);
            let x = cell_x as u32;
            let y = cell_y as u32;
            let vertex = |vx: u32, vy: u32| -> [f32; 3] {
                [
                    self.origin[0] + vx as f32 * self.cell_size,
                    self.raw_at(vx as i32, vy as i32) as f32 * HEIGHT_UNIT,
                    self.origin[1] + vy as f32 * self.cell_size,
                ]
            };
            let a = vertex(x, y);
            let b = vertex(x + 1, y);
            let c = vertex(x, y + 1);
            let d = vertex(x + 1, y + 1);

            let mut nearest: Option<f32> = None;
            for tri in [[a, c, b], [b, c, d]] {
                if let Some(distance) = ray_triangle(origin, dir, tri[0], tri[1], tri[2]) {
                    if distance + 1.0e-4 >= cell_t
                        && distance <= cell_end + 1.0e-4
                        && distance <= max_distance
                        && nearest.map_or(true, |old| distance < old)
                    {
                        nearest = Some(distance);
                    }
                }
            }
            if let Some(distance) = nearest {
                return Some([
                    origin[0] + dir[0] * distance,
                    origin[1] + dir[1] * distance,
                    origin[2] + dir[2] * distance,
                ]);
            }

            if max_x < max_y {
                cell_x += step_x;
                cell_t = max_x;
                max_x += delta_x;
            } else if max_y < max_x {
                cell_y += step_y;
                cell_t = max_y;
                max_y += delta_y;
            } else {
                cell_x += step_x;
                cell_y += step_y;
                cell_t = max_x;
                max_x += delta_x;
                max_y += delta_y;
            }
            if step_x == 0 && step_y == 0 {
                break;
            }
        }
        None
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
        crate::profile_scope!("Rust/terrain.chunk_mesh");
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

        let build_indices = |step: u32| -> Vec<i32> {
            let mut out = Vec::new();
            let mut j = 0;
            while j < cells_y {
                let next_j = (j + step).min(cells_y);
                let mut i = 0;
                while i < cells_x {
                    let next_i = (i + step).min(cells_x);
                    let a = (j * vx + i) as i32;
                    let b = (j * vx + next_i) as i32;
                    let c = (next_j * vx + i) as i32;
                    let d = (next_j * vx + next_i) as i32;
                    out.extend_from_slice(&[a, b, c, b, d, c]);
                    i = next_i;
                }
                j = next_j;
            }
            out
        };
        let indices = build_indices(1);
        let lod2_indices = build_indices(2);
        let lod4_indices = build_indices(4);

        ChunkMesh {
            positions,
            normals,
            uvs,
            indices,
            lod2_indices,
            lod4_indices,
        }
    }
}

/// Möller–Trumbore ray/triangle intersection. Returns distance along a
/// normalized ray, rejecting back-facing triangles only when parallel (not by
/// winding), so either side of the terrain mesh can be picked.
fn ray_triangle(
    origin: [f32; 3],
    direction: [f32; 3],
    a: [f32; 3],
    b: [f32; 3],
    c: [f32; 3],
) -> Option<f32> {
    let sub = |u: [f32; 3], v: [f32; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
    let cross = |u: [f32; 3], v: [f32; 3]| {
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    let dot = |u: [f32; 3], v: [f32; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let edge1 = sub(b, a);
    let edge2 = sub(c, a);
    let p = cross(direction, edge2);
    let det = dot(edge1, p);
    if det.abs() < 1.0e-8 {
        return None;
    }
    let inv_det = 1.0 / det;
    let offset = sub(origin, a);
    let u = dot(offset, p) * inv_det;
    if u < -1.0e-5 || u > 1.0 + 1.0e-5 {
        return None;
    }
    let q = cross(offset, edge1);
    let v = dot(direction, q) * inv_det;
    if v < -1.0e-5 || u + v > 1.0 + 1.0e-5 {
        return None;
    }
    let distance = dot(edge2, q) * inv_det;
    (distance >= 0.0 && distance.is_finite()).then_some(distance)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn flat_chunk_mesh_has_upward_vertex_normals() {
        let terrain = Terrain::flat(2, 2, 1.0, 0);
        let mesh = terrain.chunk_mesh(0, 0);
        assert!(!mesh.normals.is_empty());
        for normal in &mesh.normals {
            assert!(
                normal[1] > 0.99,
                "flat terrain normals must point upward: {:?}",
                normal
            );
        }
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
    fn mesh_surface_height_matches_chunk_triangle_interpolation_not_bilinear_patch() {
        let mut terrain = Terrain::flat(1, 1, 1.0, 0);
        terrain.set_raw(1, 0, 100);
        terrain.set_raw(0, 1, 200);
        terrain.set_raw(1, 1, 0);

        // The rendered mesh uses triangle [b,d,c] for this point.
        let expected = 0.25 * 5.0 + 0.5 * 0.0 + 0.25 * 10.0;
        let world_x = terrain.origin[0] + 0.75 * terrain.cell_size;
        let world_z = terrain.origin[1] + 0.75 * terrain.cell_size;
        assert!(close(
            terrain.height_at_mesh_surface(world_x, world_z),
            expected
        ));
        assert!(!close(terrain.height_at(world_x, world_z), expected));
    }

    #[test]
    fn mesh_surface_height_matches_rendered_triangle_on_both_halves() {
        let mut terrain = Terrain::flat(1, 1, 2.0, 0);
        terrain.set_raw(1, 0, 100);
        terrain.set_raw(0, 1, 200);
        terrain.set_raw(1, 1, 300);
        let a = terrain.height_at_mesh_surface(
            terrain.origin[0] + 0.25 * terrain.cell_size,
            terrain.origin[1] + 0.25 * terrain.cell_size,
        );
        let b = terrain.height_at_mesh_surface(
            terrain.origin[0] + 0.75 * terrain.cell_size,
            terrain.origin[1] + 0.75 * terrain.cell_size,
        );
        assert!(close(a, 3.75));
        assert!(close(b, 11.25));
    }

    #[test]
    fn raycast_hits_flat_surface_from_above() {
        let terrain = Terrain::flat(4, 4, 1.0, 0);
        let hit = terrain
            .raycast_surface([0.0, 10.0, 0.0], [0.0, -1.0, 0.0], 20.0)
            .unwrap();
        assert!(close(hit[0], 0.0));
        assert!(close(hit[1], 0.0));
        assert!(close(hit[2], 0.0));
    }

    #[test]
    fn raycast_follows_rendered_triangles_on_uneven_terrain() {
        let mut terrain = Terrain::flat(2, 2, 1.0, 0);
        terrain.set_raw(1, 0, 100);
        // The point lies on the first mesh triangle's diagonal edge.
        let hit = terrain
            .raycast_surface([0.0, 20.0, 0.0], [0.0, -1.0, 0.0], 30.0)
            .unwrap();
        assert!(close(hit[1], 0.0));
        let sloped = terrain
            .raycast_surface([-0.5, 20.0, -0.5], [0.0, -1.0, 0.0], 30.0)
            .unwrap();
        assert!(close(sloped[1], 2.5));
    }

    #[test]
    fn raycast_handles_angled_rays_and_returns_nearest_surface_hit() {
        let terrain = Terrain::flat(8, 8, 1.0, 0);
        let direction = [1.0, -1.0, 0.0];
        let hit = terrain
            .raycast_surface([-3.0, 3.0, 0.0], direction, 20.0)
            .unwrap();
        assert!(close(hit[0], 0.0));
        assert!(close(hit[1], 0.0));
    }

    #[test]
    fn raycast_rejects_misses_behind_rays_and_out_of_range_hits() {
        let terrain = Terrain::flat(4, 4, 1.0, 0);
        assert!(terrain
            .raycast_surface([10.0, 5.0, 0.0], [0.0, -1.0, 0.0], 20.0)
            .is_none());
        assert!(terrain
            .raycast_surface([0.0, 5.0, 0.0], [0.0, 1.0, 0.0], 20.0)
            .is_none());
        assert!(terrain
            .raycast_surface([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], 4.0)
            .is_none());
        assert!(terrain
            .raycast_surface([0.0, 5.0, 0.0], [0.0, 0.0, 0.0], 20.0)
            .is_none());
    }

    #[test]
    fn raycast_includes_terrain_edges() {
        let terrain = Terrain::flat(4, 4, 1.0, 0);
        let hit = terrain
            .raycast_surface([-2.0, 5.0, -2.0], [0.0, -1.0, 0.0], 10.0)
            .unwrap();
        assert!(close(hit[0], -2.0));
        assert!(close(hit[2], -2.0));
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
    fn chunk_revision_invalidates_all_chunks_sharing_boundary_vertices() {
        let mut terrain = Terrain::flat(32, 32, 1.0, 0);
        let before = terrain.chunk_revision.clone();
        terrain.set_raw(16, 16, 25);
        let chunks_x = terrain.chunks_x();
        for cy in 0..terrain.chunks_y() {
            for cx in 0..chunks_x {
                let index = (cy * chunks_x + cx) as usize;
                let should_change = cx <= 1 && cy <= 1;
                assert_eq!(terrain.chunk_revision[index] > before[index], should_change);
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
        assert!(m.lod2_indices.len() < m.indices.len());
        assert!(m.lod4_indices.len() <= m.lod2_indices.len());
        assert!(m
            .indices
            .iter()
            .all(|&i| i >= 0 && (i as usize) < m.positions.len()));
        assert!(m
            .lod2_indices
            .iter()
            .all(|&i| i >= 0 && (i as usize) < m.positions.len()));
        assert!(m
            .lod4_indices
            .iter()
            .all(|&i| i >= 0 && (i as usize) < m.positions.len()));
    }

    #[test]
    fn chunk_mesh_lods_reduce_triangle_count_at_expected_steps() {
        let terrain = Terrain::flat(16, 16, 1.0, 0);
        let mesh = terrain.chunk_mesh(0, 0);
        assert_eq!(mesh.indices.len() / 3, 16 * 16 * 2);
        assert_eq!(mesh.lod2_indices.len() / 3, 8 * 8 * 2);
        assert_eq!(mesh.lod4_indices.len() / 3, 4 * 4 * 2);
    }

    #[test]
    fn chunk_mesh_front_faces_are_clockwise_from_above_and_normals_point_up() {
        let terrain = Terrain::flat(5, 5, 1.0, 0);
        let mesh = terrain.chunk_mesh(0, 0);
        assert!(mesh.indices.len() > mesh.lod2_indices.len());
        assert!(mesh.lod2_indices.len() > mesh.lod4_indices.len());
        for indices in [&mesh.indices, &mesh.lod2_indices, &mesh.lod4_indices] {
            for tri in indices.chunks_exact(3) {
                let a = mesh.positions[tri[0] as usize];
                let b = mesh.positions[tri[1] as usize];
                let c = mesh.positions[tri[2] as usize];
                let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let cross_y = ab[2] * ac[0] - ab[0] * ac[2];
                assert!(
                    cross_y < 0.0,
                    "Godot front faces must be clockwise when viewed from above"
                );
            }
        }
        assert!(mesh.normals.iter().all(|n| n[1] > 0.0));
    }
}
