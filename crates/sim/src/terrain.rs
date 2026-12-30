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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainBrushMode {
    Raise,
    Lower,
    Smooth,
    Flatten,
    Level,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerrainSaveData {
    pub cols: u32,
    pub rows: u32,
    pub cell_size: f32,
    pub origin: [f32; 2],
    pub source: TerrainSource,
    pub edits: Vec<TerrainEditBatch>,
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
    #[serde(skip)]
    pub revision: u32,
    /// Per-chunk edit counter, index = cy * chunks_x + cx.
    #[serde(skip)]
    pub chunk_revision: Vec<u32>,
    /// Chunks awaiting Godot mesh upload, stored as cy * chunks_x + cx.
    #[serde(skip)]
    dirty_chunk_indices: std::collections::BTreeSet<usize>,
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

fn push_oriented_grid_triangle(
    indices: &mut Vec<i32>,
    vertices_x: u32,
    a: (u32, u32),
    b: (u32, u32),
    c: (u32, u32),
) {
    let cross = (b.0 as i64 - a.0 as i64) * (c.1 as i64 - a.1 as i64)
        - (b.1 as i64 - a.1 as i64) * (c.0 as i64 - a.0 as i64);
    if cross > 0 {
        indices.extend_from_slice(&[
            (a.1 * vertices_x + a.0) as i32,
            (b.1 * vertices_x + b.0) as i32,
            (c.1 * vertices_x + c.0) as i32,
        ]);
    } else if cross < 0 {
        indices.extend_from_slice(&[
            (a.1 * vertices_x + a.0) as i32,
            (c.1 * vertices_x + c.0) as i32,
            (b.1 * vertices_x + b.0) as i32,
        ]);
    }
}

fn append_fan_polygon(
    indices: &mut Vec<i32>,
    vertices_x: u32,
    anchor: (u32, u32),
    boundary: &[(u32, u32)],
) {
    for pair in boundary.windows(2) {
        push_oriented_grid_triangle(indices, vertices_x, anchor, pair[0], pair[1]);
    }
}

fn build_stitched_lod_indices(cells_x: u32, cells_y: u32, step: u32) -> Vec<i32> {
    let mut step = step.min(cells_x / 2).min(cells_y / 2).max(1);
    while step > 1 && (cells_x % step != 0 || cells_y % step != 0) {
        step -= 1;
    }
    let vertices_x = cells_x + 1;
    let mut indices = Vec::new();
    if step <= 1 {
        let mut y = 0;
        while y < cells_y {
            let next_y = (y + step).min(cells_y);
            let mut x = 0;
            while x < cells_x {
                let next_x = (x + step).min(cells_x);
                let a = (x, y);
                let b = (next_x, y);
                let c = (x, next_y);
                let d = (next_x, next_y);
                push_oriented_grid_triangle(&mut indices, vertices_x, a, b, c);
                push_oriented_grid_triangle(&mut indices, vertices_x, b, d, c);
                x = next_x;
            }
            y = next_y;
        }
        return indices;
    }

    let mut y = step;
    while y + step <= cells_y - step {
        let mut x = step;
        while x + step <= cells_x - step {
            let a = (x, y);
            let b = (x + step, y);
            let c = (x, y + step);
            let d = (x + step, y + step);
            push_oriented_grid_triangle(&mut indices, vertices_x, a, b, c);
            push_oriented_grid_triangle(&mut indices, vertices_x, b, d, c);
            x += step;
        }
        y += step;
    }

    let mut x = step;
    while x + step <= cells_x - step {
        let next_x = x + step;
        let mut north = Vec::with_capacity(step as usize + 2);
        north.push((x, 0));
        north.extend((x + 1..=next_x).map(|px| (px, 0)));
        north.push((next_x, step));
        append_fan_polygon(&mut indices, vertices_x, (x, step), &north);

        let mut south = Vec::with_capacity(step as usize + 2);
        south.push((x, cells_y));
        south.extend((x + 1..=next_x).map(|px| (px, cells_y)));
        south.push((next_x, cells_y - step));
        append_fan_polygon(&mut indices, vertices_x, (x, cells_y - step), &south);
        x = next_x;
    }

    let mut y = step;
    while y + step <= cells_y - step {
        let next_y = y + step;
        let mut west = Vec::with_capacity(step as usize + 2);
        west.push((0, y));
        west.extend((y + 1..=next_y).map(|py| (0, py)));
        west.push((step, next_y));
        append_fan_polygon(&mut indices, vertices_x, (step, y), &west);

        let mut east = Vec::with_capacity(step as usize + 2);
        east.push((cells_x, y));
        east.extend((y + 1..=next_y).map(|py| (cells_x, py)));
        east.push((cells_x - step, next_y));
        append_fan_polygon(&mut indices, vertices_x, (cells_x - step, y), &east);
        y = next_y;
    }

    let mut top_left = vec![(0, step)];
    top_left.extend((0..step).rev().map(|py| (0, py)));
    top_left.extend((1..=step).map(|px| (px, 0)));
    append_fan_polygon(&mut indices, vertices_x, (step, step), &top_left);

    let mut top_right = vec![(cells_x, step)];
    top_right.extend((0..step).rev().map(|py| (cells_x, py)));
    top_right.extend((cells_x - step..cells_x).rev().map(|px| (px, 0)));
    append_fan_polygon(&mut indices, vertices_x, (cells_x - step, step), &top_right);

    let mut bottom_left = vec![(step, cells_y)];
    bottom_left.extend((0..step).rev().map(|px| (px, cells_y)));
    bottom_left.extend((cells_y - step..cells_y).rev().map(|py| (0, py)));
    append_fan_polygon(
        &mut indices,
        vertices_x,
        (step, cells_y - step),
        &bottom_left,
    );

    let mut bottom_right = vec![(cells_x - step, cells_y)];
    bottom_right.extend((cells_x - step + 1..=cells_x).map(|px| (px, cells_y)));
    bottom_right.extend((cells_y - step..cells_y).rev().map(|py| (cells_x, py)));
    append_fan_polygon(
        &mut indices,
        vertices_x,
        (cells_x - step, cells_y - step),
        &bottom_right,
    );
    indices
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
        let chunk_count = (cx * cy) as usize;
        Terrain {
            cols,
            rows,
            cell_size,
            origin: [-half_x, -half_y],
            source,
            heights,
            edits: Vec::new(),
            revision: 0,
            chunk_revision: vec![0; chunk_count],
            dirty_chunk_indices: (0..chunk_count).collect(),
        }
    }

    pub fn default_world() -> Self {
        Self::flat(TERRAIN_CELLS, TERRAIN_CELLS, TERRAIN_CELL_SIZE, 0)
    }

    pub fn save_data(&self) -> TerrainSaveData {
        TerrainSaveData {
            cols: self.cols,
            rows: self.rows,
            cell_size: self.cell_size,
            origin: self.origin,
            source: self.source.clone(),
            edits: self.edits.clone(),
        }
    }

    pub fn from_save_data(data: TerrainSaveData) -> Result<Self, String> {
        let Some(vertex_count) = data.cols.checked_mul(data.rows) else {
            return Err("terrain dimensions overflow".to_string());
        };
        if data.cols < 2
            || data.rows < 2
            || vertex_count > 16_777_216
            || !data.cell_size.is_finite()
            || data.cell_size <= 0.0
            || data.origin.iter().any(|value| !value.is_finite())
        {
            return Err("invalid terrain dimensions or scale".to_string());
        }

        let heights = data.source.base_heights(data.cols, data.rows);
        if heights.len() != vertex_count as usize {
            return Err("terrain source dimensions do not match".to_string());
        }
        let mut terrain = Self {
            cols: data.cols,
            rows: data.rows,
            cell_size: data.cell_size,
            origin: data.origin,
            source: data.source,
            heights,
            edits: data.edits,
            revision: 1,
            chunk_revision: Vec::new(),
            dirty_chunk_indices: std::collections::BTreeSet::new(),
        };
        let edit_batches = terrain.edits.clone();
        for batch in &edit_batches {
            for cell in &batch.cells {
                if cell.x >= terrain.cols || cell.y >= terrain.rows {
                    return Err("terrain edit is outside saved dimensions".to_string());
                }
                let index = terrain.index(cell.x, cell.y);
                if terrain.heights[index] != cell.old {
                    return Err("terrain edit history is inconsistent".to_string());
                }
                terrain.heights[index] = cell.new;
            }
        }
        let chunk_count = (terrain.chunks_x() * terrain.chunks_y()) as usize;
        terrain.chunk_revision = vec![1; chunk_count];
        terrain.dirty_chunk_indices = (0..chunk_count).collect();
        Ok(terrain)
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

    pub fn dirty_chunk_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.dirty_chunk_indices.iter().copied()
    }

    pub fn acknowledge_chunk_upload(&mut self, chunk_index: usize, revision: u32) {
        if self.chunk_revision.get(chunk_index) == Some(&revision) {
            self.dirty_chunk_indices.remove(&chunk_index);
        }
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
            self.dirty_chunk_indices.insert(ci);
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
            self.dirty_chunk_indices.insert(ci);
        }
        self.revision += 1;
        let count = changed.len();
        if self
            .edits
            .last()
            .is_some_and(|batch| batch.source == source)
        {
            let mut previous = self.edits.pop().expect("last edit batch was checked");
            previous
                .cells
                .sort_by_key(|cell| self.index(cell.x, cell.y));
            changed.sort_by_key(|cell| self.index(cell.x, cell.y));
            let mut merged = Vec::with_capacity(previous.cells.len() + changed.len());
            let (mut old_idx, mut new_idx) = (0, 0);
            while old_idx < previous.cells.len() || new_idx < changed.len() {
                match (previous.cells.get(old_idx), changed.get(new_idx)) {
                    (Some(old), Some(new)) => {
                        let old_key = self.index(old.x, old.y);
                        let new_key = self.index(new.x, new.y);
                        if old_key == new_key {
                            if old.old != new.new {
                                merged.push(CellEdit {
                                    x: old.x,
                                    y: old.y,
                                    old: old.old,
                                    new: new.new,
                                });
                            }
                            old_idx += 1;
                            new_idx += 1;
                        } else if old_key < new_key {
                            merged.push(*old);
                            old_idx += 1;
                        } else {
                            merged.push(*new);
                            new_idx += 1;
                        }
                    }
                    (Some(old), None) => {
                        merged.push(*old);
                        old_idx += 1;
                    }
                    (None, Some(new)) => {
                        merged.push(*new);
                        new_idx += 1;
                    }
                    (None, None) => break,
                }
            }
            previous.cells = merged;
            if !previous.cells.is_empty() {
                self.edits.push(previous);
            }
        } else {
            changed.sort_by_key(|cell| self.index(cell.x, cell.y));
            self.edits.push(TerrainEditBatch {
                source,
                cells: changed,
            });
        }
        count
    }

    /// Undo every edit from a source while preserving later edits from others.
    pub fn revert_source(&mut self, source: EditSource) {
        if !self.edits.iter().any(|batch| batch.source == source) {
            return;
        }

        let previous_heights = std::mem::replace(
            &mut self.heights,
            self.source.base_heights(self.cols, self.rows),
        );
        self.edits.retain(|batch| batch.source != source);
        let cols = self.cols;
        let rows = self.rows;
        for batch in &mut self.edits {
            for cell in &mut batch.cells {
                if cell.x < cols && cell.y < rows {
                    let index = (cell.y * cols + cell.x) as usize;
                    cell.old = self.heights[index];
                    self.heights[index] = cell.new;
                }
            }
        }

        let mut touched = std::collections::HashSet::new();
        for y in 0..self.rows {
            for x in 0..self.cols {
                let index = self.index(x, y);
                if self.heights[index] != previous_heights[index] {
                    touched.extend(self.chunk_indices_for_vertex(x, y));
                }
            }
        }
        if !touched.is_empty() {
            for ci in touched {
                self.chunk_revision[ci] = self.chunk_revision[ci].wrapping_add(1);
                self.dirty_chunk_indices.insert(ci);
            }
            self.revision += 1;
        }
    }

    /// Apply one localized brush dab. Strength is metres for raise/lower and a
    /// blend fraction for smooth/flatten/level.
    pub fn apply_brush(
        &mut self,
        source: EditSource,
        center: [f32; 2],
        radius_m: f32,
        strength: f32,
        mode: TerrainBrushMode,
        target_height_m: f32,
    ) -> usize {
        self.apply_brush_sweep(
            source,
            center,
            center,
            radius_m,
            strength,
            mode,
            target_height_m,
        )
    }

    /// Apply a single brush operation over the capsule swept between two
    /// cursor positions, evaluating each terrain vertex only once.
    pub fn apply_brush_sweep(
        &mut self,
        source: EditSource,
        start: [f32; 2],
        end: [f32; 2],
        radius_m: f32,
        strength: f32,
        mode: TerrainBrushMode,
        target_height_m: f32,
    ) -> usize {
        if start
            .iter()
            .chain(end.iter())
            .any(|value| !value.is_finite())
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !strength.is_finite()
            || strength <= 0.0
            || !target_height_m.is_finite()
            || !self.cell_size.is_finite()
            || self.cell_size <= 0.0
        {
            return 0;
        }

        let bounds = self.extent();
        if start[0].max(end[0]) + radius_m < bounds[0]
            || start[0].min(end[0]) - radius_m > bounds[2]
            || start[1].max(end[1]) + radius_m < bounds[1]
            || start[1].min(end[1]) - radius_m > bounds[3]
        {
            return 0;
        }
        let min_x = (((start[0].min(end[0]) - radius_m - self.origin[0]) / self.cell_size).floor()
            as i32)
            .clamp(0, self.cols as i32 - 1) as u32;
        let max_x = (((start[0].max(end[0]) + radius_m - self.origin[0]) / self.cell_size).ceil()
            as i32)
            .clamp(0, self.cols as i32 - 1) as u32;
        let min_y = (((start[1].min(end[1]) - radius_m - self.origin[1]) / self.cell_size).floor()
            as i32)
            .clamp(0, self.rows as i32 - 1) as u32;
        let max_y = (((start[1].max(end[1]) + radius_m - self.origin[1]) / self.cell_size).ceil()
            as i32)
            .clamp(0, self.rows as i32 - 1) as u32;

        let strength = if matches!(
            mode,
            TerrainBrushMode::Smooth | TerrainBrushMode::Flatten | TerrainBrushMode::Level
        ) {
            strength.min(1.0)
        } else {
            strength
        };
        let sweep = [end[0] - start[0], end[1] - start[1]];
        let sweep_length_squared = sweep[0] * sweep[0] + sweep[1] * sweep[1];
        let target_units = (target_height_m / HEIGHT_UNIT)
            .round()
            .clamp(0.0, u16::MAX as f32);
        let mut cells = Vec::new();
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let world_x = self.origin[0] + x as f32 * self.cell_size;
                let world_y = self.origin[1] + y as f32 * self.cell_size;
                let along = if sweep_length_squared > 1e-8 {
                    (((world_x - start[0]) * sweep[0] + (world_y - start[1]) * sweep[1])
                        / sweep_length_squared)
                        .clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let nearest_x = start[0] + sweep[0] * along;
                let nearest_y = start[1] + sweep[1] * along;
                let distance = (world_x - nearest_x).hypot(world_y - nearest_y);
                if distance > radius_m {
                    continue;
                }
                let t = (distance / radius_m).clamp(0.0, 1.0);
                let falloff = match mode {
                    TerrainBrushMode::Level if t <= 0.8 => 1.0,
                    TerrainBrushMode::Level => {
                        let edge = ((t - 0.8) / 0.2).clamp(0.0, 1.0);
                        1.0 - edge * edge * (3.0 - 2.0 * edge)
                    }
                    _ => 1.0 - t * t * (3.0 - 2.0 * t),
                };
                let old = self.heights[self.index(x, y)] as f32;
                let next = match mode {
                    TerrainBrushMode::Raise => old + strength * falloff / HEIGHT_UNIT,
                    TerrainBrushMode::Lower => old - strength * falloff / HEIGHT_UNIT,
                    TerrainBrushMode::Smooth => {
                        let kernel_step =
                            ((radius_m / self.cell_size) * 0.25).ceil().clamp(1.0, 32.0) as i32;
                        let weights = [1.0, 4.0, 6.0, 4.0, 1.0];
                        let mut weighted_sum = 0.0;
                        let mut total_weight = 0.0;
                        for offset_y in -2..=2 {
                            for offset_x in -2..=2 {
                                let weight = weights[(offset_x + 2) as usize]
                                    * weights[(offset_y + 2) as usize];
                                let sample = self.raw_at(
                                    x as i32 + offset_x * kernel_step,
                                    y as i32 + offset_y * kernel_step,
                                ) as f32;
                                weighted_sum += sample * weight;
                                total_weight += weight;
                            }
                        }
                        let average = weighted_sum / total_weight;
                        old + (average - old) * strength * falloff
                    }
                    TerrainBrushMode::Flatten => old + (target_units - old) * strength * falloff,
                    TerrainBrushMode::Level => old + (target_units - old) * strength * falloff,
                }
                .round()
                .clamp(0.0, u16::MAX as f32) as u16;
                if next != old as u16 {
                    cells.push((x, y, next));
                }
            }
        }
        self.apply_edit(source, &cells)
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
        self.dirty_chunk_indices = (0..self.chunk_revision.len()).collect();
    }

    /// Return marching-squares contour segments in world coordinates. The
    /// level count is bounded so debug overlays remain usable on tall maps.
    pub fn contour_segments(&self, spacing_m: f32, max_levels: usize) -> Vec<[f32; 3]> {
        if self.cols < 2
            || self.rows < 2
            || !spacing_m.is_finite()
            || spacing_m <= 0.0
            || max_levels == 0
        {
            return Vec::new();
        }
        let min_height = *self.heights.iter().min().unwrap_or(&0) as f32 * HEIGHT_UNIT;
        let max_height = *self.heights.iter().max().unwrap_or(&0) as f32 * HEIGHT_UNIT;
        if max_height - min_height < spacing_m {
            return Vec::new();
        }
        let spacing = spacing_m.max((max_height - min_height) / max_levels as f32);
        let mut lines = Vec::new();
        for y in 0..self.rows - 1 {
            for x in 0..self.cols - 1 {
                let wx = self.origin[0] + x as f32 * self.cell_size;
                let wz = self.origin[1] + y as f32 * self.cell_size;
                let corners = [
                    [wx, wz, self.raw_at(x as i32, y as i32) as f32 * HEIGHT_UNIT],
                    [
                        wx + self.cell_size,
                        wz,
                        self.raw_at(x as i32 + 1, y as i32) as f32 * HEIGHT_UNIT,
                    ],
                    [
                        wx + self.cell_size,
                        wz + self.cell_size,
                        self.raw_at(x as i32 + 1, y as i32 + 1) as f32 * HEIGHT_UNIT,
                    ],
                    [
                        wx,
                        wz + self.cell_size,
                        self.raw_at(x as i32, y as i32 + 1) as f32 * HEIGHT_UNIT,
                    ],
                ];
                let cell_min = corners
                    .iter()
                    .map(|corner| corner[2])
                    .fold(f32::INFINITY, f32::min);
                let cell_max = corners
                    .iter()
                    .map(|corner| corner[2])
                    .fold(f32::NEG_INFINITY, f32::max);
                if cell_max - cell_min < 1e-5 {
                    continue;
                }
                let first_level = (cell_min / spacing).ceil() as i32;
                let last_level = (cell_max / spacing).floor() as i32;
                for level_index in first_level..=last_level {
                    let level = level_index as f32 * spacing;
                    let mut crossings = Vec::with_capacity(4);
                    for edge in 0..4 {
                        let a = corners[edge];
                        let b = corners[(edge + 1) % 4];
                        if (a[2] < level && b[2] >= level) || (a[2] >= level && b[2] < level) {
                            let t = (level - a[2]) / (b[2] - a[2]);
                            crossings.push([
                                a[0] + (b[0] - a[0]) * t,
                                level + 0.02,
                                a[1] + (b[1] - a[1]) * t,
                            ]);
                        }
                    }
                    for pair in crossings.chunks_exact(2) {
                        lines.push(pair[0]);
                        lines.push(pair[1]);
                    }
                }
            }
        }
        lines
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

    pub fn slope_degrees_at(&self, wx: f32, wz: f32) -> Option<f32> {
        if !wx.is_finite() || !wz.is_finite() || self.cell_size <= 0.0 {
            return None;
        }
        let dh_dx = (self.height_at_mesh_surface(wx + self.cell_size, wz)
            - self.height_at_mesh_surface(wx - self.cell_size, wz))
            / (2.0 * self.cell_size);
        let dh_dz = (self.height_at_mesh_surface(wx, wz + self.cell_size)
            - self.height_at_mesh_surface(wx, wz - self.cell_size))
            / (2.0 * self.cell_size);
        Some(dh_dx.hypot(dh_dz).atan().to_degrees())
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
                uvs.push([wx, wz]);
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
        let lod2_indices = build_stitched_lod_indices(cells_x, cells_y, 2);
        let lod4_indices = build_stitched_lod_indices(cells_x, cells_y, 4);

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
    fn slope_readout_uses_metres_and_reports_degrees() {
        let mut terrain = Terrain::flat(4, 4, 2.0, 0);
        for y in 0..=4 {
            for x in 0..=4 {
                terrain.set_raw(x, y, (x * 20) as u16);
            }
        }
        let slope = terrain.slope_degrees_at(0.0, 0.0).unwrap();
        assert!((slope - 26.56505).abs() < 0.01);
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
    fn adjacent_brush_dabs_coalesce_into_one_undoable_stroke() {
        let mut terrain = Terrain::flat(4, 4, 1.0, 0);
        let source = EditSource::PlayerBrush(4);
        terrain.apply_edit(source, &[(1, 1, 10)]);
        terrain.apply_edit(source, &[(1, 1, 20), (2, 2, 30)]);

        assert_eq!(terrain.edits.len(), 1);
        assert_eq!(terrain.edits[0].cells.len(), 2);
        let first = terrain.edits[0]
            .cells
            .iter()
            .find(|cell| cell.x == 1 && cell.y == 1)
            .unwrap();
        assert_eq!((first.old, first.new), (0, 20));
        terrain.revert_source(source);
        assert_eq!(terrain.raw_at(1, 1), 0);
        assert_eq!(terrain.raw_at(2, 2), 0);
    }

    #[test]
    fn reverting_a_road_edit_preserves_later_brush_edits() {
        let mut t = Terrain::flat(4, 4, 1.0, 0);
        t.apply_edit(EditSource::PlayerBrush(1), &[(1, 1, 50)]);
        t.apply_edit(EditSource::RoadCarve(7), &[(1, 1, 40)]);
        t.apply_edit(EditSource::PlayerBrush(2), &[(1, 1, 60)]);
        t.revert_source(EditSource::RoadCarve(7));
        assert_eq!(t.raw_at(1, 1), 60);
        assert_eq!(t.edits[1].cells[0].old, 50);
    }

    #[test]
    fn raise_and_lower_brushes_use_metres_with_soft_edge_falloff() {
        let mut terrain = Terrain::flat(8, 8, 1.0, 0);
        let center = [
            terrain.origin[0] + 4.0 * terrain.cell_size,
            terrain.origin[1] + 4.0 * terrain.cell_size,
        ];
        let source = EditSource::PlayerBrush(1);
        assert!(terrain.apply_brush(source, center, 2.0, 0.1, TerrainBrushMode::Raise, 0.0) > 0);
        assert_eq!(terrain.raw_at(4, 4), 2);
        assert_eq!(terrain.raw_at(6, 4), 0);
        terrain.apply_brush(source, center, 2.0, 0.1, TerrainBrushMode::Lower, 0.0);
        assert_eq!(terrain.raw_at(4, 4), 0);
    }

    #[test]
    fn smooth_brush_reduces_a_peak_and_flatten_uses_target_elevation() {
        let mut terrain = Terrain::flat(8, 8, 1.0, 0);
        let center = [
            terrain.origin[0] + 4.0 * terrain.cell_size,
            terrain.origin[1] + 4.0 * terrain.cell_size,
        ];
        terrain.set_raw(4, 4, 200);
        let source = EditSource::PlayerBrush(2);
        terrain.apply_brush(source, center, 2.0, 1.0, TerrainBrushMode::Smooth, 0.0);
        assert!(terrain.raw_at(4, 4) < 200);
        assert!(terrain.raw_at(4, 3) > 0);

        terrain.apply_brush(source, center, 2.0, 1.0, TerrainBrushMode::Flatten, 1.0);
        assert_eq!(terrain.raw_at(4, 4), 20);
        assert_eq!(terrain.raw_at(6, 4), 0);
    }

    #[test]
    fn smooth_brush_uses_a_broader_kernel_for_large_radii() {
        let mut local = Terrain::flat(24, 24, 1.0, 0);
        let mut broad = local.clone();
        let center = [
            local.origin[0] + 12.0 * local.cell_size,
            local.origin[1] + 12.0 * local.cell_size,
        ];
        for y in 11..=13 {
            for x in 11..=13 {
                local.set_raw(x, y, 200);
                broad.set_raw(x, y, 200);
            }
        }

        local.apply_brush(
            EditSource::PlayerBrush(4),
            center,
            2.0,
            1.0,
            TerrainBrushMode::Smooth,
            0.0,
        );
        broad.apply_brush(
            EditSource::PlayerBrush(5),
            center,
            8.0,
            1.0,
            TerrainBrushMode::Smooth,
            0.0,
        );

        assert!(
            broad.raw_at(12, 12) < local.raw_at(12, 12),
            "a broad smoothing brush should use a wider neighborhood"
        );
    }

    #[test]
    fn swept_raise_brush_shapes_a_continuous_ridge_in_one_dab() {
        let mut terrain = Terrain::flat(32, 32, 1.0, 0);
        let start = [terrain.origin[0] + 8.0, terrain.origin[1] + 16.0];
        let end = [terrain.origin[0] + 24.0, terrain.origin[1] + 16.0];
        let changed = terrain.apply_brush_sweep(
            EditSource::PlayerBrush(3),
            start,
            end,
            3.0,
            1.0,
            TerrainBrushMode::Raise,
            0.0,
        );

        assert!(changed > 0);
        assert_eq!(terrain.raw_at(16, 16), 20);
        assert_eq!(terrain.raw_at(8, 16), 20);
        assert_eq!(terrain.raw_at(16, 18), 5);
        assert_eq!(terrain.raw_at(16, 20), 0);
    }

    #[test]
    fn level_brush_keeps_a_broad_flat_interior_and_softens_the_edge() {
        let mut terrain = Terrain::flat(32, 32, 1.0, 0);
        let center = [terrain.origin[0] + 16.0, terrain.origin[1] + 16.0];
        for y in 4..=28 {
            for x in 4..=28 {
                terrain.set_raw(x, y, (x * 2 + y) as u16);
            }
        }

        terrain.apply_brush(
            EditSource::PlayerBrush(4),
            center,
            10.0,
            1.0,
            TerrainBrushMode::Level,
            5.0,
        );

        assert_eq!(terrain.raw_at(16, 16), 100);
        assert_eq!(terrain.raw_at(17, 16), 100);
        assert_ne!(terrain.raw_at(25, 16), 100);
        assert_eq!(terrain.raw_at(26, 16), 68);
    }

    #[test]
    fn contour_lines_trace_height_transitions_in_world_space() {
        let mut terrain = Terrain::flat(8, 8, 2.0, 0);
        terrain.set_raw(4, 4, 100);

        let lines = terrain.contour_segments(1.0, 128);

        assert!(!lines.is_empty());
        assert_eq!(lines.len() % 2, 0);
        assert!(lines.iter().all(|point| {
            point[0] >= terrain.origin[0]
                && point[0] <= terrain.extent()[2]
                && point[2] >= terrain.origin[1]
                && point[2] <= terrain.extent()[3]
        }));
        assert!(lines.iter().any(|point| (point[1] - 1.02).abs() < 1e-4));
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
    fn dirty_chunk_queue_is_sparse_and_revision_safe() {
        let mut terrain = Terrain::flat(40, 40, 1.0, 0);
        for index in 0..terrain.chunk_revision.len() {
            let revision = terrain.chunk_revision[index];
            terrain.acknowledge_chunk_upload(index, revision);
        }
        assert_eq!(terrain.dirty_chunk_indices().count(), 0);

        terrain.apply_edit(EditSource::PlayerBrush(1), &[(16, 16, 10)]);
        let dirty: std::collections::BTreeSet<_> = terrain.dirty_chunk_indices().collect();
        assert_eq!(dirty, [0, 1, 3, 4].into_iter().collect());
        terrain.acknowledge_chunk_upload(0, 0);
        assert!(terrain.dirty_chunk_indices().any(|index| index == 0));
        let current_revision = terrain.chunk_revision[0];
        terrain.acknowledge_chunk_upload(0, current_revision);
        assert!(!terrain.dirty_chunk_indices().any(|index| index == 0));
    }

    #[test]
    fn chunk_revision_invalidates_all_chunks_sharing_boundary_vertices() {
        let mut terrain = Terrain::flat(64, 64, 1.0, 0);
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
        assert!(!m.lod2_indices.is_empty());
        assert!(!m.lod4_indices.is_empty());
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
    fn terrain_uvs_are_world_metre_scaled_and_match_across_chunk_edges() {
        let terrain = Terrain::flat(64, 64, 2.0, 0);
        let left = terrain.chunk_mesh(0, 0);
        let right = terrain.chunk_mesh(1, 0);
        assert_eq!(left.uvs[1][0] - left.uvs[0][0], 2.0);
        let left_edge = left.uvs[16];
        let right_edge = right.uvs[0];
        assert_eq!(left_edge, right_edge);
    }

    #[test]
    fn chunk_mesh_lods_reduce_triangle_count_at_expected_steps() {
        let terrain = Terrain::flat(16, 16, 1.0, 0);
        let mesh = terrain.chunk_mesh(0, 0);
        assert_eq!(mesh.indices.len() / 3, 16 * 16 * 2);
        assert!(mesh.lod2_indices.len() / 3 < mesh.indices.len() / 3);
        assert!(mesh.lod4_indices.len() / 3 < mesh.lod2_indices.len() / 3);
    }

    #[test]
    fn terrain_lods_preserve_chunk_edges_and_cover_the_surface() {
        let terrain = Terrain::flat(16, 16, 1.0, 0);
        let mesh = terrain.chunk_mesh(0, 0);
        let edge_vertices = [
            (0..=16).map(|x| (x, 0)).collect::<Vec<_>>(),
            (0..=16).map(|x| (x, 16)).collect::<Vec<_>>(),
            (0..=16).map(|y| (0, y)).collect::<Vec<_>>(),
            (0..=16).map(|y| (16, y)).collect::<Vec<_>>(),
        ];
        for indices in [&mesh.lod2_indices, &mesh.lod4_indices] {
            let used: std::collections::HashSet<_> = indices.iter().copied().collect();
            for edge in &edge_vertices {
                for &(x, y) in edge {
                    let vertex_index = (y * 17 + x) as i32;
                    assert!(
                        used.contains(&vertex_index),
                        "coarse LOD must keep shared-edge vertex ({x}, {y})"
                    );
                }
            }
            let area: f32 = indices
                .chunks_exact(3)
                .map(|triangle| {
                    let a = mesh.positions[triangle[0] as usize];
                    let b = mesh.positions[triangle[1] as usize];
                    let c = mesh.positions[triangle[2] as usize];
                    ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs() * 0.5
                })
                .sum();
            assert!((area - 256.0).abs() < 1e-4);
        }
    }

    #[test]
    fn partial_edge_chunk_lods_preserve_edges_and_cover_the_surface() {
        let terrain = Terrain::flat(26, 34, 1.0, 0);
        let mesh = terrain.chunk_mesh(1, 1);
        assert_eq!(mesh.positions.len(), 11 * 17);

        for indices in [&mesh.lod2_indices, &mesh.lod4_indices] {
            let used: std::collections::HashSet<_> = indices.iter().copied().collect();
            for (x, y) in (0..=10)
                .map(|x| (x, 0))
                .chain((0..=10).map(|x| (x, 16)))
                .chain((0..=16).map(|y| (0, y)))
                .chain((0..=16).map(|y| (10, y)))
            {
                let vertex_index = (y * 11 + x) as i32;
                assert!(used.contains(&vertex_index));
            }

            let area: f32 = indices
                .chunks_exact(3)
                .map(|triangle| {
                    let a = mesh.positions[triangle[0] as usize];
                    let b = mesh.positions[triangle[1] as usize];
                    let c = mesh.positions[triangle[2] as usize];
                    ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs() * 0.5
                })
                .sum();
            assert!((area - 160.0).abs() < 1e-4);
        }
    }

    #[test]
    fn chunk_mesh_front_faces_are_clockwise_from_above_and_normals_point_up() {
        let terrain = Terrain::flat(16, 16, 1.0, 0);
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
