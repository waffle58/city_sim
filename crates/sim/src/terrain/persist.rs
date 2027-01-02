//! Conversion to and from the saved form.

use super::*;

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

impl Terrain {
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
}
