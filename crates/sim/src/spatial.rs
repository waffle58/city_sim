/// Uniform grid for "what's near this point" queries (cursor snapping, nearest node).
/// Rebuild or update it when the things inside it change.
#[derive(Clone, Debug)]
pub struct SpatialGrid {
    origin: [f32; 2],
    cell_size: f32,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
}

impl SpatialGrid {
    pub fn new(origin: [f32; 2], size: [f32; 2], cell_size: f32) -> Self {
        let cols = ((size[0] / cell_size).ceil() as usize).max(1);
        let rows = ((size[1] / cell_size).ceil() as usize).max(1);
        SpatialGrid {
            origin,
            cell_size,
            cols,
            rows,
            cells: vec![Vec::new(); cols * rows],
        }
    }

    fn cell_coords(&self, x: f32, y: f32) -> (usize, usize) {
        let cx = ((x - self.origin[0]) / self.cell_size).floor() as isize;
        let cy = ((y - self.origin[1]) / self.cell_size).floor() as isize;
        (
            cx.clamp(0, self.cols as isize - 1) as usize,
            cy.clamp(0, self.rows as isize - 1) as usize,
        )
    }

    pub fn clear(&mut self) {
        for c in &mut self.cells {
            c.clear();
        }
    }

    pub fn insert(&mut self, id: u32, pos: [f32; 2]) {
        let (cx, cy) = self.cell_coords(pos[0], pos[1]);
        self.cells[cy * self.cols + cx].push(id);
    }

    /// Ids in every cell the circle overlaps. These are candidates only:
    /// the caller filters by exact distance.
    pub fn candidates(&self, pos: [f32; 2], radius: f32) -> Vec<u32> {
        let (x0, y0) = self.cell_coords(pos[0] - radius, pos[1] - radius);
        let (x1, y1) = self.cell_coords(pos[0] + radius, pos[1] + radius);
        let mut out = Vec::new();
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                out.extend_from_slice(&self.cells[cy * self.cols + cx]);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_are_local() {
        let mut g = SpatialGrid::new([-100.0, -100.0], [200.0, 200.0], 10.0);
        g.insert(1, [0.0, 0.0]);
        g.insert(2, [90.0, 90.0]);

        let near = g.candidates([0.0, 0.0], 5.0);
        assert!(near.contains(&1));
        assert!(!near.contains(&2));

        let mut all = g.candidates([0.0, 0.0], 500.0);
        all.sort();
        assert_eq!(all, vec![1, 2]);
    }
}
