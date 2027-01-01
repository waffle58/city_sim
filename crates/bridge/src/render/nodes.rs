//! Which pieces of the terrain grid to draw: a quadtree around the camera,
//! culled against the view. The distances must match `terrain_clipmap.gdshaderinc`.

use super::clipmap::{LEVELS, TileBounds};

/// Quads along one side of the grid mesh.
pub const NODE_QUADS: i32 = 32;
/// Side of the finest node in metres; each level doubles it.
const NODE_SIZE: f32 = NODE_QUADS as f32 * sim::TERRAIN_CELL_SIZE;
/// The finest level is drawn up to this distance; each level doubles it.
const RANGE: f32 = 256.0;
/// Root nodes reach this far from the origin, a little past the drawn world.
const ROOTS: i32 = 3;

pub struct View {
    /// Camera x and z.
    pub camera: [f32; 2],
    /// Camera height above the ground; coarsens everything when high up.
    pub above: f32,
    /// Outward planes as normal and distance: outside when `n.p > d`.
    pub planes: Vec<[f32; 4]>,
    /// Nodes farther away than this are left out.
    pub reach: f32,
}

/// MultiMesh transforms (12 floats each) of the nodes in view, near ones first.
pub fn select(view: &View, bounds: &[Option<TileBounds>; LEVELS as usize]) -> Vec<f32> {
    let mut found = Vec::with_capacity(512);
    let top = LEVELS as i32 - 1;
    for z in -ROOTS..ROOTS {
        for x in -ROOTS..ROOTS {
            visit(view, bounds, top, [x, z], &mut found);
        }
    }
    // Front to back saves shading hidden hills.
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::with_capacity(found.len() * 12);
    for (_, level, at) in found {
        let size = NODE_SIZE * (1 << level) as f32;
        let quad = size / NODE_QUADS as f32;
        out.extend([quad, 0.0, 0.0, at[0] as f32 * size]);
        out.extend([0.0, 1.0, 0.0, 0.0]);
        out.extend([0.0, 0.0, quad, at[1] as f32 * size]);
    }
    out
}

fn visit(
    view: &View,
    bounds: &[Option<TileBounds>; LEVELS as usize],
    level: i32,
    at: [i32; 2],
    found: &mut Vec<(f32, i32, [i32; 2])>,
) {
    let size = NODE_SIZE * (1 << level) as f32;
    let low = at.map(|v| v as f32 * size);
    let gap = (0..2)
        .map(|i| (low[i] - view.camera[i]).max(view.camera[i] - low[i] - size))
        .fold(0.0f32, f32::max);
    if gap > view.reach {
        return;
    }
    let distance = gap.max(view.above);
    // While its window is on the way a node is drawn from a coarser one.
    let heights = bounds[level as usize]
        .as_ref()
        .and_then(|tiles| tiles.at(at))
        .unwrap_or([0.0, 3000.0]);
    // Coarse windows are smoothed, so only a node's own level bounds it; a
    // parent is culled with a wide allowance and its children decide.
    let splits = level > 0 && distance < RANGE * 0.5 * (1 << level) as f32;
    let slack = if splits {
        200.0
    } else {
        2.0 * size / NODE_QUADS as f32 + 2.0
    };
    let y = [heights[0] - slack, heights[1] + slack];
    let outside = view.planes.iter().any(|plane| {
        let nearest = |axis: usize, low: f32, high: f32| {
            plane[axis] * if plane[axis] > 0.0 { low } else { high }
        };
        nearest(0, low[0], low[0] + size)
            + nearest(1, y[0], y[1])
            + nearest(2, low[1], low[1] + size)
            > plane[3]
    });
    if outside {
        return;
    }
    if !splits {
        found.push((distance.max(gap), level, at));
        return;
    }
    for child in 0..4 {
        let at = [at[0] * 2 + (child & 1), at[1] * 2 + (child >> 1)];
        visit(view, bounds, level - 1, at, found);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes(camera: [f32; 2], above: f32) -> Vec<[f32; 3]> {
        let view = View {
            camera,
            above,
            planes: Vec::new(),
            reach: f32::MAX,
        };
        let buffer = select(&view, &Default::default());
        buffer
            .chunks_exact(12)
            .map(|t| [t[3], t[11], t[0] * NODE_QUADS as f32])
            .collect()
    }

    #[test]
    fn nodes_tile_the_world_and_neighbours_differ_by_one_level_at_most() {
        for (camera, above) in [
            ([0.0, 0.0], 2.0),
            ([-7950.0, -15150.0], 70.0),
            ([13_601.0, -2_400.0], 1_500.0),
        ] {
            let nodes = nodes(camera, above);
            let area: f64 = nodes.iter().map(|n| (n[2] as f64).powi(2)).sum();
            let side = (2 * ROOTS) as f64 * 16_384.0;
            assert_eq!(area, side * side);
            for a in &nodes {
                let level = (a[2] / NODE_SIZE).log2() as i32;
                // Nothing of a node may lie where its level has run out and
                // the next one already morphs; that would open cracks.
                let far = (0..2)
                    .map(|i| {
                        (camera[i] - a[i])
                            .abs()
                            .max((camera[i] - a[i] - a[2]).abs())
                    })
                    .fold(0.0, f32::max);
                let near = (0..2)
                    .map(|i| (a[i] - camera[i]).max(camera[i] - a[i] - a[2]))
                    .fold(above, f32::max);
                let range = RANGE * (1 << level) as f32;
                assert!(level == 0 || near >= range * 0.5);
                assert!(level == LEVELS as i32 - 1 || far.max(above) <= range * 1.5);
            }
        }
    }

    #[test]
    fn planes_and_reach_leave_nodes_out() {
        let mut view = View {
            camera: [0.0, 0.0],
            above: 2.0,
            planes: vec![[1.0, 0.0, 0.0, 0.0]],
            reach: f32::MAX,
        };
        let half = select(&view, &Default::default());
        assert!(half.chunks_exact(12).all(|t| t[3] <= 0.0));
        view.planes.clear();
        view.reach = 500.0;
        let near = select(&view, &Default::default());
        assert!(near.len() < half.len() && !near.is_empty());
    }
}
