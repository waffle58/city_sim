use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{
    ground::{Ground, Window, paint_lake},
    lakes::PlayerLake,
    mapdata::MapData,
    rivers::{PlayerRiver, PlayerRivers},
    sea::SeaMask,
    HEIGHT_UNIT, TERRAIN_CELLS, TERRAIN_CELL_SIZE, TERRAIN_CHUNK_CELLS, TERRAIN_GROUND_LEVEL,
};

mod edits;
mod persist;
mod query;
mod tiles;
mod window;
pub use edits::*;
pub use persist::*;
use tiles::*;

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
    /// Where the sea is; `None` until first worked out. See `sea.rs`.
    pub(crate) sea: Option<Arc<SeaMask>>,
    /// Bumped when `sea` changes.
    pub sea_revision: u32,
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
            sea: self.sea.clone(),
            sea_revision: self.sea_revision,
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
            sea: None,
            sea_revision: 0,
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
            sea: self.sea.clone(),
            sea_revision: self.sea_revision,
            revision: self.revision,
            chunk_revisions: self.chunk_revisions.clone(),
            dirty_chunks: Default::default(),
            natural_revision: self.natural_revision,
            natural_chunk_revisions: self.natural_chunk_revisions.clone(),
            instance_id: next_instance_id(),
        }
    }

    pub fn default_world() -> Self {
        Self::flat(
            TERRAIN_CELLS,
            TERRAIN_CELLS,
            TERRAIN_CELL_SIZE,
            TERRAIN_GROUND_LEVEL,
        )
    }
}

#[cfg(test)]
mod tests;
