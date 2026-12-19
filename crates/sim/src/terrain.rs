use serde::{Deserialize, Serialize};

use crate::{HEIGHT_UNIT, TERRAIN_CELLS, TERRAIN_CELL_SIZE};

/// Static heightmap on a regular grid of vertices. Heights are integers
/// (deterministic, compact); convert with HEIGHT_UNIT only for rendering.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Terrain {
    pub cols: u32, // vertices along x
    pub rows: u32, // vertices along y (Godot z)
    pub cell_size: f32,
    pub origin: [f32; 2], // world position of vertex (0, 0)
    pub heights: Vec<u16>,
    /// Bumped on every change so the renderer knows when to rebuild.
    #[serde(skip)]
    pub revision: u32,
}

impl Terrain {
    pub fn flat(cells_x: u32, cells_y: u32, cell_size: f32, level: u16) -> Self {
        let cols = cells_x + 1;
        let rows = cells_y + 1;
        let half_x = cells_x as f32 * cell_size * 0.5;
        let half_y = cells_y as f32 * cell_size * 0.5;
        Terrain {
            cols,
            rows,
            cell_size,
            origin: [-half_x, -half_y],
            heights: vec![level; (cols * rows) as usize],
            revision: 0,
        }
    }

    pub fn default_world() -> Self {
        Self::flat(TERRAIN_CELLS, TERRAIN_CELLS, TERRAIN_CELL_SIZE, 0)
    }

    /// [min_x, min_y, max_x, max_y] of the terrain in world units.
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

    /// Raw height at a vertex. Out-of-range coordinates clamp to the edge.
    pub fn raw_at(&self, x: i32, y: i32) -> u16 {
        let x = x.clamp(0, self.cols as i32 - 1) as u32;
        let y = y.clamp(0, self.rows as i32 - 1) as u32;
        self.heights[self.index(x, y)]
    }

    /// Returns false (and changes nothing) if the vertex is out of range.
    pub fn set_raw(&mut self, x: u32, y: u32, value: u16) -> bool {
        if x >= self.cols || y >= self.rows {
            return false;
        }
        let i = self.index(x, y);
        self.heights[i] = value;
        self.revision += 1;
        true
    }

    /// Bilinear-interpolated height in sim units at a world position.
    /// Positions outside the terrain clamp to the nearest edge.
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

    // TODO: slope_at (use raw integer differences for sim logic), water level, buildable flag.
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn height_interpolates_and_clamps() {
        let mut t = Terrain::flat(2, 2, 1.0, 0); // 3x3 vertices, origin (-1, -1)
        assert!(t.set_raw(1, 1, 200)); // centre vertex
        assert!(close(t.height_at(0.0, 0.0), 10.0)); // exactly on the vertex
        assert!(close(t.height_at(-0.5, 0.0), 5.0)); // halfway to its neighbour
        assert!(close(t.height_at(-100.0, -100.0), 0.0)); // clamps to the corner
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
}