use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{
    ground::{Ground, Window, paint_lake},
    lakes::PlayerLake,
    mapdata::MapData,
    rivers::{PlayerRiver, PlayerRivers},
    HEIGHT_UNIT, TERRAIN_CELLS, TERRAIN_CELL_SIZE, TERRAIN_CHUNK_CELLS, TERRAIN_GROUND_LEVEL,
};

// ---------- Source ----------

/// What the terrain *would* be without edits.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum TerrainSource {
    Flat {
        level: u16,
    },
    /// An imported heightmap; its layers are stored beside the save.
    Map,
}

/// Largest grid accepted from a save: 131 km of playable area at 2 m.
const MAX_GRID_VERTICES_PER_AXIS: u32 = 65_537;
/// Override tiles are `TILE`×`TILE` vertices and line up with chunks.
const TILE: u32 = TERRAIN_CHUNK_CELLS;
const TILE_VERTICES: usize = (TILE * TILE) as usize;

/// Vertices that differ (or once differed) from the base terrain, in raw units.
#[derive(Clone, Debug)]
struct Tile {
    heights: [f32; TILE_VERTICES],
    /// Height without road grading; differs from `heights` only under roads.
    natural: [f32; TILE_VERTICES],
    base: [f32; TILE_VERTICES],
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

// ---------- Edits ----------

/// Who caused an edit. A player stroke reverts under one `PlayerBrush(id)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EditSource {
    PlayerBrush(u64),
    /// The bed of one of the player's rivers.
    River(u32),
    /// Only found in older saves; road grading is now derived, never recorded.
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
    /// Fractional raw units; older saves hold whole ones.
    pub old: f32,
    pub new: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerrainEditBatch {
    pub source: EditSource,
    pub cells: Vec<CellEdit>,
}

fn next_instance_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerrainSaveData {
    pub cols: u32,
    pub rows: u32,
    pub cell_size: f32,
    pub origin: [f32; 2],
    pub source: TerrainSource,
    pub edits: Vec<TerrainEditBatch>,
    #[serde(default)]
    pub lakes: Vec<PlayerLake>,
    #[serde(default)]
    pub rivers: Vec<PlayerRiver>,
}

// ---------- Terrain ----------

#[derive(Debug)]
pub struct Terrain {
    /// The city has its own copy of the map's highways (`Roads::map_highways`).
    pub highways_built: bool,
    pub cols: u32,
    pub rows: u32,
    pub cell_size: f32,
    pub origin: [f32; 2],
    pub source: TerrainSource,
    ground: Option<Arc<Ground>>,
    /// Sparse overrides of the base terrain, shared cheaply between clones.
    tiles: Arc<HashMap<u64, Arc<Tile>>>,
    pub edits: Vec<TerrainEditBatch>,
    /// Water the player made. See `lakes.rs`.
    pub lakes: Vec<PlayerLake>,
    /// Rivers the player drew. See `rivers.rs`.
    pub rivers: Arc<PlayerRivers>,
    /// Bumped when any of `lakes` appears, changes or goes.
    pub lakes_revision: u32,
    /// `revision` when `lakes` last matched the ground.
    pub(crate) lakes_seen_revision: Option<u32>,
    /// Overall revision. Bumped once per logical change.
    pub revision: u32,
    /// Per-chunk edit counters of the chunks that ever changed.
    chunk_revisions: HashMap<usize, u32>,
    /// Chunks changed since `take_dirty_chunks`, as cy * chunks_x + cx.
    dirty_chunks: std::collections::BTreeSet<usize>,
    /// Bumped when natural ground changes; road grading alone leaves it alone.
    pub(crate) natural_revision: u32,
    /// Like `natural_revision`, per chunk owning the changed vertex.
    pub(crate) natural_chunk_revisions: HashMap<usize, u32>,
    /// Distinguishes terrains so cached earthworks are not reused across them.
    pub(crate) instance_id: u64,
}

/// A clone is an independent terrain, so caches keyed on `instance_id` must
/// not treat it as the original. Override tiles stay shared until written.
impl Clone for Terrain {
    fn clone(&self) -> Self {
        Terrain {
            highways_built: self.highways_built,
            cols: self.cols,
            rows: self.rows,
            cell_size: self.cell_size,
            origin: self.origin,
            source: self.source.clone(),
            ground: self.ground.clone(),
            tiles: self.tiles.clone(),
            edits: self.edits.clone(),
            lakes: self.lakes.clone(),
            rivers: Arc::clone(&self.rivers),
            lakes_revision: self.lakes_revision,
            lakes_seen_revision: self.lakes_seen_revision,
            revision: self.revision,
            chunk_revisions: self.chunk_revisions.clone(),
            dirty_chunks: self.dirty_chunks.clone(),
            natural_revision: self.natural_revision,
            natural_chunk_revisions: self.natural_chunk_revisions.clone(),
            instance_id: next_instance_id(),
        }
    }
}

impl Terrain {
    fn empty(
        cols: u32,
        rows: u32,
        cell_size: f32,
        origin: [f32; 2],
        source: TerrainSource,
    ) -> Self {
        Terrain {
            highways_built: false,
            cols,
            rows,
            cell_size,
            origin,
            source,
            ground: None,
            tiles: Arc::default(),
            edits: Vec::new(),
            lakes: Vec::new(),
            rivers: Arc::default(),
            lakes_revision: 0,
            lakes_seen_revision: None,
            revision: 0,
            chunk_revisions: HashMap::new(),
            dirty_chunks: Default::default(),
            natural_revision: 0,
            natural_chunk_revisions: HashMap::new(),
            instance_id: next_instance_id(),
        }
    }

    pub fn flat(cells_x: u32, cells_y: u32, cell_size: f32, level: u16) -> Self {
        let half_x = cells_x as f32 * cell_size * 0.5;
        let half_y = cells_y as f32 * cell_size * 0.5;
        Self::empty(
            cells_x + 1,
            cells_y + 1,
            cell_size,
            [-half_x, -half_y],
            TerrainSource::Flat { level },
        )
    }

    /// A playable square of `cells`×`cells` centred on the origin of a map.
    pub fn from_map(cells: u32, cell_size: f32, map: Arc<MapData>) -> Self {
        let half = cells as f32 * cell_size * 0.5;
        let mut terrain = Self::empty(
            cells + 1,
            cells + 1,
            cell_size,
            [-half, -half],
            TerrainSource::Map,
        );
        terrain.ground = Some(Arc::new(Ground::new(map)));
        terrain
    }

    /// Differs between any two terrains, clones and reloads included.
    pub fn instance_id(&self) -> u64 {
        self.instance_id
    }

    pub fn ground(&self) -> Option<&Arc<Ground>> {
        self.ground.as_ref()
    }

    pub fn map(&self) -> Option<&Arc<MapData>> {
        self.ground.as_ref().map(|ground| ground.map())
    }

    /// A copy for other threads: the same ground without the edit history.
    /// Costs a few pointer copies, however much has been edited.
    pub fn snapshot(&self) -> Self {
        Terrain {
            highways_built: self.highways_built,
            cols: self.cols,
            rows: self.rows,
            cell_size: self.cell_size,
            origin: self.origin,
            source: self.source.clone(),
            ground: self.ground.clone(),
            tiles: Arc::clone(&self.tiles),
            edits: Vec::new(),
            lakes: self.lakes.clone(),
            rivers: Arc::clone(&self.rivers),
            lakes_revision: self.lakes_revision,
            lakes_seen_revision: self.lakes_seen_revision,
            revision: self.revision,
            chunk_revisions: self.chunk_revisions.clone(),
            dirty_chunks: Default::default(),
            natural_revision: self.natural_revision,
            natural_chunk_revisions: self.natural_chunk_revisions.clone(),
            instance_id: next_instance_id(),
        }
    }

    /// Height of the unedited source at a grid vertex, in raw units.
    fn base_raw(&self, x: u32, y: u32) -> f32 {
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
    fn vertex(&self, x: u32, y: u32) -> (f32, f32) {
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

    fn set_vertex(&mut self, x: u32, y: u32, height: f32, natural: f32) {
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

    pub fn default_world() -> Self {
        Self::flat(
            TERRAIN_CELLS,
            TERRAIN_CELLS,
            TERRAIN_CELL_SIZE,
            TERRAIN_GROUND_LEVEL,
        )
    }

    pub fn save_data(&self) -> TerrainSaveData {
        TerrainSaveData {
            cols: self.cols,
            rows: self.rows,
            cell_size: self.cell_size,
            origin: self.origin,
            source: self.source.clone(),
            edits: self.edits.clone(),
            lakes: self.lakes.clone(),
            rivers: self.rivers.list.clone(),
        }
    }

    pub fn from_save_data(
        data: TerrainSaveData,
        map: Option<Arc<MapData>>,
    ) -> Result<Self, String> {
        if data.cols < 2
            || data.rows < 2
            || data.cols > MAX_GRID_VERTICES_PER_AXIS
            || data.rows > MAX_GRID_VERTICES_PER_AXIS
            || !data.cell_size.is_finite()
            || data.cell_size <= 0.0
            || data.origin.iter().any(|value| !value.is_finite())
        {
            return Err("invalid terrain dimensions or scale".to_string());
        }
        if matches!(data.source, TerrainSource::Map) && map.is_none() {
            return Err("terrain map data is missing".to_string());
        }

        let mut terrain = Self::empty(
            data.cols,
            data.rows,
            data.cell_size,
            data.origin,
            data.source,
        );
        terrain.ground = map.map(|map| Arc::new(Ground::new(map)));
        terrain.revision = 1;
        terrain.natural_revision = 1;
        let mut edits = data.edits;
        for batch in &mut edits {
            for cell in &mut batch.cells {
                if cell.x >= terrain.cols || cell.y >= terrain.rows {
                    return Err("terrain edit is outside saved dimensions".to_string());
                }
                if !cell.old.is_finite() || !cell.new.is_finite() {
                    return Err("terrain edit is not a number".to_string());
                }
                // The ground under an edit may have gained detail since it was
                // saved, so the edit keeps its shape rather than its level.
                let ground = terrain.vertex(cell.x, cell.y).0;
                if (ground - cell.old).abs() > 1e-2 {
                    cell.new = (ground + cell.new - cell.old).clamp(0.0, u16::MAX as f32);
                }
                cell.old = ground;
                terrain.set_vertex(cell.x, cell.y, cell.new, cell.new);
                let chunk = terrain.owning_chunk(cell.x, cell.y);
                terrain.natural_chunk_revisions.insert(chunk, 1);
                for index in terrain.chunk_indices_for_vertex(cell.x, cell.y) {
                    terrain.chunk_revisions.insert(index, 1);
                    terrain.dirty_chunks.insert(index);
                }
            }
        }
        terrain.edits = edits;
        terrain.remove_batches(|batch| matches!(batch.source, EditSource::RoadCarve(_)));
        terrain.lakes = data.lakes;
        let is_whole = |river: &PlayerRiver| {
            river.points.len() > 1
                && river.open[0] <= river.open[1]
                && (river.open[1] as usize) < river.points.len()
        };
        if !data.rivers.iter().all(is_whole) {
            return Err("a saved river is damaged".to_string());
        }
        let revision = !data.rivers.is_empty() as u32;
        terrain.rivers = Arc::new(PlayerRivers::new(data.rivers, revision));
        terrain.refresh_lakes();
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

    /// Like `extent`, for everything drawn around the playable square too.
    pub fn world_extent(&self) -> [f32; 4] {
        match self.map() {
            Some(map) => map.extent(),
            // A flat world has no map, so it is given the same size.
            None => {
                let half = crate::mapimport::WORLD_SIZE_M * 0.5;
                [-half, -half, half, half]
            }
        }
    }

    /// Ground height anywhere in the drawn world.
    pub fn height_at_world(&self, x: f32, z: f32) -> f32 {
        let [x0, z0, x1, z1] = self.extent();
        match &self.ground {
            Some(ground) if x < x0 || x > x1 || z < z0 || z > z1 => ground.sample(x, z),
            _ => self.height_at_mesh_surface(x, z),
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

    /// Height at a vertex in raw units. Out-of-range coordinates clamp to the edge.
    pub fn raw_at(&self, x: i32, y: i32) -> f32 {
        let x = x.clamp(0, self.cols as i32 - 1) as u32;
        let y = y.clamp(0, self.rows as i32 - 1) as u32;
        self.vertex(x, y).0
    }

    /// Height at a vertex with road grading ignored.
    pub fn natural_raw_at(&self, x: i32, y: i32) -> f32 {
        let x = x.clamp(0, self.cols as i32 - 1) as u32;
        let y = y.clamp(0, self.rows as i32 - 1) as u32;
        self.vertex(x, y).1
    }

    /// Bilinear natural ground height in metres; road design samples this so
    /// grading the terrain never feeds back into the road profile.
    pub fn natural_height_at(&self, wx: f32, wz: f32) -> f32 {
        let fx = ((wx - self.origin[0]) / self.cell_size).clamp(0.0, (self.cols - 1) as f32);
        let fz = ((wz - self.origin[1]) / self.cell_size).clamp(0.0, (self.rows - 1) as f32);
        let (x, z) = (fx.floor() as i32, fz.floor() as i32);
        let (tx, tz) = (fx - x as f32, fz - z as f32);
        let h = |x, z| self.natural_raw_at(x, z);
        let near = h(x, z) + (h(x + 1, z) - h(x, z)) * tx;
        let far = h(x, z + 1) + (h(x + 1, z + 1) - h(x, z + 1)) * tx;
        (near + (far - near) * tz) * HEIGHT_UNIT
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

    fn mark_natural_change(&mut self, x: u32, y: u32) {
        let chunk = self.owning_chunk(x, y);
        let revision = self.natural_chunk_revisions.entry(chunk).or_insert(0);
        *revision = revision.wrapping_add(1);
    }

    /// Drop the matching edit batches and recompute only the vertices they
    /// touched, keeping road grading applied.
    fn remove_batches(&mut self, remove: impl Fn(&TerrainEditBatch) -> bool) {
        let affected: std::collections::BTreeMap<(u32, u32), (f32, f32)> = self
            .edits
            .iter()
            .filter(|batch| remove(batch))
            .flat_map(|batch| &batch.cells)
            .map(|cell| ((cell.y, cell.x), self.vertex(cell.x, cell.y)))
            .collect();
        if affected.is_empty() {
            self.edits.retain(|batch| !remove(batch));
            return;
        }
        self.edits.retain(|batch| !remove(batch));

        let mut natural: HashMap<(u32, u32), f32> = affected
            .keys()
            .map(|&(y, x)| ((y, x), self.base_raw(x, y)))
            .collect();
        for cell in self.edits.iter_mut().flat_map(|batch| &mut batch.cells) {
            if let Some(value) = natural.get_mut(&(cell.y, cell.x)) {
                cell.old = *value;
                *value = cell.new;
            }
        }

        let mut touched = std::collections::BTreeSet::new();
        for (&(y, x), &(height, before)) in &affected {
            let after = natural[&(y, x)];
            let graded = height != before;
            let next = if graded { height } else { after };
            self.set_vertex(x, y, next, after);
            if after != before {
                self.mark_natural_change(x, y);
            }
            if next != height {
                touched.extend(self.chunk_indices_for_vertex(x, y));
            }
        }
        self.natural_revision = self.natural_revision.wrapping_add(1);
        if !touched.is_empty() {
            self.touch_chunks(touched);
            self.revision += 1;
        }
    }

    /// Direct cell write; does NOT record an edit. Returns false if out of range.
    /// Prefer `apply_edit` for anything revertable.
    pub fn set_raw(&mut self, x: u32, y: u32, value: u16) -> bool {
        let value = value as f32;
        if x >= self.cols || y >= self.rows {
            return false;
        }
        if self.vertex(x, y).0 == value {
            return true;
        }
        self.set_vertex(x, y, value, value);
        self.natural_revision = self.natural_revision.wrapping_add(1);
        self.mark_natural_change(x, y);
        self.revision += 1;
        self.touch_chunks(self.chunk_indices_for_vertex(x, y));
        true
    }

    /// Apply a batch of new heights under one source. Records old values for
    /// revert. Returns the number of cells actually changed.
    pub fn apply_edit(&mut self, source: EditSource, cells: &[(u32, u32, f32)]) -> usize {
        let mut changed: Vec<CellEdit> = Vec::with_capacity(cells.len());
        for &(x, y, new) in cells {
            if x >= self.cols || y >= self.rows {
                continue;
            }
            // History records natural ground, never a road's temporary grading.
            let (height, old) = self.vertex(x, y);
            if height == new {
                continue;
            }
            self.set_vertex(x, y, new, new);
            changed.push(CellEdit { x, y, old, new });
        }
        if changed.is_empty() {
            return 0;
        }
        self.natural_revision = self.natural_revision.wrapping_add(1);
        for c in &changed {
            self.mark_natural_change(c.x, c.y);
        }
        let mut touched = std::collections::HashSet::new();
        for c in &changed {
            touched.extend(self.chunk_indices_for_vertex(c.x, c.y));
        }
        self.touch_chunks(touched);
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
        self.remove_batches(|batch| batch.source == source);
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
        let target_units = (target_height_m / HEIGHT_UNIT).clamp(0.0, u16::MAX as f32);
        // Map road meshes cannot move, so neither does the ground under them.
        let on_road = self.paved_map_roads(min_x, min_y, max_x, max_y);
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
                let local = ((y - min_y) * (max_x - min_x + 1) + x - min_x) as usize;
                if distance > radius_m || on_road.get(local) == Some(&true) {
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
                let old = self.vertex(x, y).0;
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
                                );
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
                .clamp(0.0, u16::MAX as f32);
                if (next - old).abs() > 1e-3 {
                    cells.push((x, y, next));
                }
            }
        }
        self.apply_edit(source, &cells)
    }

    /// Row-major flags over a vertex range; empty when no road is near or the
    /// grid is not the map's own 2 m lattice.
    fn paved_map_roads(&self, min_x: u32, min_y: u32, max_x: u32, max_y: u32) -> Vec<bool> {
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

    /// Lattice position of vertex (0, 0), when the grid lies on the 2 m lattice.
    fn lattice_origin(&self) -> Option<[i32; 2]> {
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

    /// Return marching-squares contour segments in world coordinates, for at
    /// most 1024×1024 cells around `center`. The level count is bounded so
    /// debug overlays remain usable on tall maps.
    pub fn contour_segments(
        &self,
        spacing_m: f32,
        max_levels: usize,
        center: [f32; 2],
    ) -> Vec<[f32; 3]> {
        const WINDOW: u32 = 1024;
        if self.cols < 2
            || self.rows < 2
            || !spacing_m.is_finite()
            || spacing_m <= 0.0
            || max_levels == 0
        {
            return Vec::new();
        }
        let window = |world: f32, origin: f32, vertices: u32| {
            let cells = vertices - 1;
            let middle = ((world - origin) / self.cell_size).clamp(0.0, cells as f32) as u32;
            let first = middle
                .saturating_sub(WINDOW / 2)
                .min(cells.saturating_sub(WINDOW));
            first..(first + WINDOW).min(cells)
        };
        let xs = window(center[0], self.origin[0], self.cols);
        let ys = window(center[1], self.origin[1], self.rows);
        let width = xs.len() + 1;
        let heights: Vec<f32> = match self.lattice_origin() {
            Some(origin) => {
                let window = Window {
                    level: 0,
                    x: origin[0] + xs.start as i32,
                    z: origin[1] + ys.start as i32,
                    cols: width,
                    rows: ys.len() + 1,
                };
                let mut heights = vec![0.0; window.len()];
                self.fill_heights(&window, &mut heights);
                heights
            }
            None => (ys.start..=ys.end)
                .flat_map(|y| (xs.start..=xs.end).map(move |x| (x, y)))
                .map(|(x, y)| self.vertex(x, y).0 * HEIGHT_UNIT)
                .collect(),
        };
        let min_height = heights.iter().copied().fold(f32::INFINITY, f32::min);
        let max_height = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if max_height - min_height < spacing_m {
            return Vec::new();
        }
        let spacing = spacing_m.max((max_height - min_height) / max_levels as f32);
        let mut lines = Vec::new();
        for y in ys.clone() {
            for x in xs.clone() {
                let wx = self.origin[0] + x as f32 * self.cell_size;
                let wz = self.origin[1] + y as f32 * self.cell_size;
                let at = (y - ys.start) as usize * width + (x - xs.start) as usize;
                let corners = [
                    [wx, wz, heights[at]],
                    [wx + self.cell_size, wz, heights[at + 1]],
                    [
                        wx + self.cell_size,
                        wz + self.cell_size,
                        heights[at + width + 1],
                    ],
                    [wx, wz + self.cell_size, heights[at + width]],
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
        let h00 = self.raw_at(x0, y0);
        let h10 = self.raw_at(x0 + 1, y0);
        let h01 = self.raw_at(x0, y0 + 1);
        let h11 = self.raw_at(x0 + 1, y0 + 1);
        let top = h00 + (h10 - h00) * tx;
        let bottom = h01 + (h11 - h01) * tx;
        (top + (bottom - top) * ty) * HEIGHT_UNIT
    }

    /// Height on the triangles between grid vertices, as rendered at full detail.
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
        let a = self.raw_at(x0, z0) * HEIGHT_UNIT;
        let b = self.raw_at(x0 + 1, z0) * HEIGHT_UNIT;
        let c = self.raw_at(x0, z0 + 1) * HEIGHT_UNIT;
        let d = self.raw_at(x0 + 1, z0 + 1) * HEIGHT_UNIT;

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

    /// Cast a ray against the triangles between grid vertices.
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
        // Skip the empty air of long rays instead of walking it cell by cell;
        // the step stays safe for slopes well beyond anything buildable.
        loop {
            let at = |axis: usize| origin[axis] + dir[axis] * t_enter;
            let clearance = at(1) - self.height_at(at(0), at(2));
            if clearance < 40.0 || t_enter >= t_exit {
                break;
            }
            t_enter = (t_enter + clearance * 0.3).min(t_exit);
        }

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
                    self.raw_at(vx as i32, vy as i32) * HEIGHT_UNIT,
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
}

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
        let n = t.apply_edit(EditSource::PlayerBrush(1), &[(1, 1, 100.0), (2, 2, 200.0)]);
        assert_eq!(n, 2);
        assert!(t.has_edits());
        assert_eq!(t.raw_at(1, 1), 100.0);
        assert_eq!(t.raw_at(2, 2), 200.0);
        t.revert_source(EditSource::PlayerBrush(1));
        assert!(!t.has_edits());
        assert_eq!(t.raw_at(1, 1), 0.0);
        assert_eq!(t.raw_at(2, 2), 0.0);
    }

    #[test]
    fn adjacent_brush_dabs_coalesce_into_one_undoable_stroke() {
        let mut terrain = Terrain::flat(4, 4, 1.0, 0);
        let source = EditSource::PlayerBrush(4);
        terrain.apply_edit(source, &[(1, 1, 10.0)]);
        terrain.apply_edit(source, &[(1, 1, 20.0), (2, 2, 30.0)]);

        assert_eq!(terrain.edits.len(), 1);
        assert_eq!(terrain.edits[0].cells.len(), 2);
        let first = terrain.edits[0]
            .cells
            .iter()
            .find(|cell| cell.x == 1 && cell.y == 1)
            .unwrap();
        assert_eq!((first.old, first.new), (0.0, 20.0));
        terrain.revert_source(source);
        assert_eq!(terrain.raw_at(1, 1), 0.0);
        assert_eq!(terrain.raw_at(2, 2), 0.0);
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
        assert_eq!(terrain.raw_at(4, 4), 2.0);
        assert_eq!(terrain.raw_at(6, 4), 0.0);
        terrain.apply_brush(source, center, 2.0, 0.1, TerrainBrushMode::Lower, 0.0);
        assert_eq!(terrain.raw_at(4, 4), 0.0);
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
        assert!(terrain.raw_at(4, 4) < 200.0);
        assert!(terrain.raw_at(4, 3) > 0.0);

        terrain.apply_brush(source, center, 2.0, 1.0, TerrainBrushMode::Flatten, 1.0);
        assert_eq!(terrain.raw_at(4, 4), 20.0);
        assert_eq!(terrain.raw_at(6, 4), 0.0);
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
        assert_eq!(terrain.raw_at(16, 16), 20.0);
        assert_eq!(terrain.raw_at(8, 16), 20.0);
        assert!((terrain.raw_at(16, 18) - 5.185).abs() < 0.01);
        assert_eq!(terrain.raw_at(16, 20), 0.0);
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

        assert_eq!(terrain.raw_at(16, 16), 100.0);
        assert_eq!(terrain.raw_at(17, 16), 100.0);
        assert_ne!(terrain.raw_at(25, 16), 100.0);
        assert_eq!(terrain.raw_at(26, 16), 68.0);
    }

    #[test]
    fn contour_lines_trace_height_transitions_in_world_space() {
        let mut terrain = Terrain::flat(8, 8, 2.0, 0);
        terrain.set_raw(4, 4, 100);

        let lines = terrain.contour_segments(1.0, 128, [0.0, 0.0]);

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
        t.apply_edit(EditSource::PlayerBrush(1), &[(1, 1, 50.0)]);
        t.grade_chunk(
            0,
            |x, y, natural| if (x, y) == (2, 2) { 40.0 } else { natural },
        );
        t.reset_to_source();
        assert!(!t.has_edits());
        assert_eq!(t.raw_at(1, 1), 5.0);
        assert_eq!(t.raw_at(2, 2), 5.0);
    }

    #[test]
    fn chunk_revision_tracks_only_touched_chunks() {
        // 40x40 cells with chunk 16 → 3x3 chunks
        let mut t = Terrain::flat(40, 40, 1.0, 0);
        t.apply_edit(EditSource::PlayerBrush(1), &[(0, 0, 10.0)]);
        for i in 0..(t.chunks_x() * t.chunks_y()) as usize {
            assert_eq!(t.chunk_revision(i) > 0, i == 0);
        }
    }

    #[test]
    fn chunk_revision_invalidates_all_chunks_sharing_boundary_vertices() {
        let mut terrain = Terrain::flat(64, 64, 1.0, 0);
        terrain.set_raw(16, 16, 25);
        let chunks_x = terrain.chunks_x();
        for cy in 0..terrain.chunks_y() {
            for cx in 0..chunks_x {
                let index = (cy * chunks_x + cx) as usize;
                let should_change = cx <= 1 && cy <= 1;
                assert_eq!(terrain.chunk_revision(index) > 0, should_change);
            }
        }
    }

    /// A map whose ground rises 1 raw unit every 2 metres eastwards.
    fn ramp_map() -> std::sync::Arc<MapData> {
        std::sync::Arc::new(MapData {
            id: 1,
            layers: vec![crate::mapdata::MapLayer {
                origin: [-40_000.0, -40_000.0],
                spacing: 20_000.0,
                cols: 5,
                rows: 5,
                offset: 0.0,
                scale: HEIGHT_UNIT,
                data: (0..25).map(|i| (i % 5) * 10_000).collect(),
            }],
            ..Default::default()
        })
    }

    #[test]
    fn huge_map_terrain_stores_only_edited_ground() {
        let mut terrain = Terrain::from_map(35_000, 2.0, ramp_map());
        let (x, y) = (17_500, 30_000);
        let natural = terrain.raw_at(x, y);
        assert!((natural - 20_000.0).abs() < 5.0, "{natural}");
        let beside = terrain.raw_at(x + 1, y);
        assert!(terrain.tiles.is_empty());

        let source = EditSource::PlayerBrush(1);
        terrain.apply_edit(source, &[(x as u32, y as u32, 50.0)]);
        assert_eq!(terrain.raw_at(x, y), 50.0);
        assert_eq!(terrain.raw_at(x + 1, y), beside);
        assert_eq!(terrain.tiles.len(), 1);

        let loaded = Terrain::from_save_data(terrain.save_data(), terrain.map().cloned()).unwrap();
        assert_eq!(loaded.raw_at(x, y), 50.0);
        terrain.revert_source(source);
        assert_eq!(terrain.raw_at(x, y), natural);
    }

    #[test]
    fn long_rays_hit_distant_ground() {
        let terrain = Terrain::from_map(35_000, 2.0, ramp_map());
        let hit = terrain
            .raycast_surface([0.0, 6_000.0, 0.0], [0.5, -1.0, 0.25], 40_000.0)
            .unwrap();
        assert!((hit[1] - terrain.height_at(hit[0], hit[2])).abs() < 0.5);
    }

    #[test]
    fn saved_edits_keep_their_shape_when_the_ground_under_them_changed() {
        let mut terrain = Terrain::from_map(1_000, 2.0, ramp_map());
        terrain.apply_edit(EditSource::PlayerBrush(1), &[(500, 500, 21_000.0)]);
        let mut data = terrain.save_data();
        // An older version saw this ground 20 raw units higher.
        data.edits[0].cells[0].old += 20.0;
        let loaded = Terrain::from_save_data(data, terrain.map().cloned()).unwrap();
        assert!((loaded.raw_at(500, 500) - 20_980.0).abs() < 0.1);
    }

    #[test]
    fn windows_show_the_same_ground_as_single_vertices() {
        let mut terrain = Terrain::from_map(1_000, 2.0, ramp_map());
        terrain.apply_brush(
            EditSource::PlayerBrush(1),
            [35.0, 20.0],
            30.0,
            5.0,
            TerrainBrushMode::Raise,
            0.0,
        );
        let window = Window {
            level: 0,
            x: -40,
            z: -30,
            cols: 90,
            rows: 70,
        };
        let mut heights = vec![0.0; window.len()];
        terrain.fill_heights(&window, &mut heights);
        for (i, height) in heights.iter().enumerate() {
            let x = (window.x + (i % window.cols) as i32) as f32 * 2.0;
            let z = (window.z + (i / window.cols) as i32) as f32 * 2.0;
            assert!((terrain.height_at(x, z) - height).abs() < 2e-3, "{x} {z}");
        }
        // A coarse texel holds the mean of the edit around it.
        let coarse = Window {
            level: 5,
            x: 0,
            z: 0,
            cols: 3,
            rows: 3,
        };
        let mut edited = vec![0.0; 9];
        terrain.fill_heights(&coarse, &mut edited);
        let mut natural = vec![0.0; 9];
        terrain.ground().unwrap().fill(&coarse, &mut natural);
        assert!(edited[0] - natural[0] > 0.1 && edited[0] - natural[0] < 5.0);
        assert_eq!(edited[8], natural[8]);
    }
}
