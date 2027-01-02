//! Windows of the nested terrain clipmap: heights, normals and surface control.

use half::f16;
use half::slice::HalfFloatSliceExt;
use sim::Terrain;
use sim::corridors::Corridors;
use sim::forest::TreeEdits;
use sim::ground::Window;

pub const LEVELS: u32 = 9;
pub const SIDE: usize = 512;
/// A window is recentred once the camera is this many texels off its middle.
const SLACK: i32 = 64;

pub struct Level {
    pub level: u32,
    /// Lattice position of texel (0, 0).
    pub corner: [i32; 2],
    pub height: Vec<f32>,
    /// World-space normal x and z.
    pub normal: Vec<f16>,
    pub control: Vec<[u8; 4]>,
    /// 255 where ground below sea level is dry, see `SeaMask::fill_dry`.
    pub dry: Vec<u8>,
    pub bounds: TileBounds,
}

/// Texels along one side of a tile of `TileBounds`, the span of one grid node.
const TILE: usize = super::nodes::NODE_QUADS as usize;
const TILES: usize = SIDE / TILE;

/// Lowest and highest ground in each tile of a window, addressed like the
/// wrapped texels.
pub struct TileBounds {
    corner: [i32; 2],
    tiles: Vec<[f32; 2]>,
}

impl TileBounds {
    fn new(window: &Window, height: &[f32]) -> Self {
        let mut tiles = vec![[f32::MAX, f32::MIN]; TILES * TILES];
        let tile = |lattice: i32| lattice.rem_euclid(SIDE as i32) as usize / TILE;
        for (z, row) in height.chunks_exact(SIDE).enumerate() {
            let z = window.z + z as i32;
            for (x, &y) in row.iter().enumerate() {
                let x = window.x + x as i32;
                // A tile's last row and column of vertices belong to the next one.
                for z in [tile(z), tile(z - 1)] {
                    for x in [tile(x), tile(x - 1)] {
                        let bounds = &mut tiles[z * TILES + x];
                        *bounds = [bounds[0].min(y), bounds[1].max(y)];
                    }
                }
            }
        }
        TileBounds {
            corner: [window.x, window.z],
            tiles,
        }
    }

    /// Bounds of the grid node at `node * NODE_QUADS` texels, if the window holds it.
    pub fn at(&self, node: [i32; 2]) -> Option<[f32; 2]> {
        let held = (0..2).all(|axis| {
            let from = node[axis] * TILE as i32 - self.corner[axis];
            from >= 0 && from + (TILE as i32) < SIDE as i32
        });
        if !held {
            return None;
        }
        let [x, z] = node.map(|v| v.rem_euclid(TILES as i32) as usize);
        Some(self.tiles[z * TILES + x])
    }
}

impl Level {
    /// Moves every texel to its lattice position modulo the side, so shaders
    /// find it by world position alone and a texel never moves when the window does.
    pub fn wrapped(mut self) -> Self {
        let [x, z] = self.corner.map(|c| c.rem_euclid(SIDE as i32) as usize);
        fn wrap<T>(data: &mut [T], row: usize, x: usize, z: usize) {
            data.rotate_right(z * row);
            for line in data.chunks_exact_mut(row) {
                line.rotate_right(x);
            }
        }
        wrap(&mut self.height, SIDE, x, z);
        wrap(&mut self.normal, SIDE * 2, x * 2, z);
        wrap(&mut self.control, SIDE, x, z);
        wrap(&mut self.dry, SIDE, x, z);
        self
    }
}

pub fn window(level: u32, corner: [i32; 2]) -> Window {
    Window {
        level,
        x: corner[0],
        z: corner[1],
        cols: SIDE,
        rows: SIDE,
    }
}

/// The window corner for a camera, or `None` while the current one still
/// surrounds it well. Corners stay even so the next level's texels line up.
pub fn recentred(level: u32, camera: [f32; 2], current: Option<[i32; 2]>) -> Option<[i32; 2]> {
    let texel = window(level, [0, 0]).texel();
    let ideal = camera.map(|v| ((v / (texel * 2.0)).round() as i32) * 2 - SIDE as i32 / 2);
    let keep =
        current.is_some_and(|corner| (0..2).all(|axis| (corner[axis] - ideal[axis]).abs() < SLACK));
    (!keep).then_some(ideal)
}

/// Felled forest counts as cleared from this level on: the distant forest is
/// drawn from it. Nearer by the trees themselves are gone.
pub const FELLED_LEVEL: u32 = 2;

pub fn build(
    terrain: &Terrain,
    built_roads: &Corridors,
    trees: &TreeEdits,
    level: u32,
    corner: [i32; 2],
) -> Level {
    sim::profile_scope!("RustWorker/clipmap_level");
    let window = window(level, corner);
    let wide = window.grown(1);
    let mut heights = vec![0.0; wide.len()];
    terrain.fill_heights(&wide, &mut heights);

    let stride = wide.cols;
    let scale = 0.5 / window.texel();
    let mut height = Vec::with_capacity(window.len());
    let mut slopes = vec![0.0f32; window.len() * 2];
    for (z, line) in slopes.chunks_exact_mut(SIDE * 2).enumerate() {
        let above = &heights[z * stride + 1..][..SIDE];
        let middle = &heights[(z + 1) * stride..][..stride];
        let below = &heights[(z + 2) * stride + 1..][..SIDE];
        height.extend_from_slice(&middle[1..=SIDE]);
        for (x, normal) in line.chunks_exact_mut(2).enumerate() {
            let dx = (middle[x] - middle[x + 2]) * scale;
            let dz = (above[x] - below[x]) * scale;
            let length = 1.0 / (dx * dx + dz * dz + 1.0).sqrt();
            normal[0] = dx * length;
            normal[1] = dz * length;
        }
    }
    let mut normal = vec![f16::ZERO; slopes.len()];
    normal.convert_from_f32_slice(&slopes);

    let mut control = vec![[0; 4]; window.len()];
    terrain.paint(&window, &mut control);
    built_roads.paint(&window, &mut control);
    if level >= FELLED_LEVEL {
        trees.paint_cleared(&window, &mut control);
    }
    let mut dry = vec![0; window.len()];
    if let Some(sea) = terrain.sea_mask() {
        sea.fill_dry(&window, &heights, &mut dry);
    }
    Level {
        level,
        corner,
        bounds: TileBounds::new(&window, &height),
        height,
        normal,
        control,
        dry,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_keep_the_camera_well_inside_and_stay_aligned() {
        let mut corner = None;
        for step in 0..200 {
            let camera = [step as f32 * 37.0 - 900.0, step as f32 * -11.0];
            if let Some(next) = recentred(1, camera, corner) {
                corner = Some(next);
            }
            let [x, z] = corner.unwrap();
            assert!(x % 2 == 0 && z % 2 == 0);
            for (c, camera) in [(x, camera[0]), (z, camera[1])] {
                let inside = camera / 4.0 - c as f32;
                assert!((191.0..=321.0).contains(&inside), "{inside}");
            }
        }
    }

    #[test]
    fn normals_point_away_from_rising_ground() {
        let mut terrain = Terrain::flat(1024, 1024, 2.0, 10_000);
        let cells: Vec<_> = (500..530)
            .flat_map(|y| (500..530).map(move |x| (x, y, 10_000.0 + (x - 500) as f32 * 40.0)))
            .collect();
        terrain.apply_edit(sim::EditSource::PlayerBrush(1), &cells);
        let level = build(&terrain, &Corridors::default(), &TreeEdits::default(), 0, [-256, -256]);
        // Vertex (512, 512) is the world origin, 2 m up per 2 m east.
        let at = 256 * SIDE + 256;
        assert!((level.height[at] - 524.0).abs() < 1e-3);
        let nx = level.normal[at * 2].to_f32();
        assert!((nx + std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3, "{nx}");
        assert_eq!(level.normal[at * 2 + 1].to_f32(), 0.0);
    }

    #[test]
    fn wrapped_texels_sit_at_their_lattice_position() {
        let terrain = crate::render::test_world::terrain();
        let corner = [-130, 46];
        let plain = build(&terrain, &Corridors::default(), &TreeEdits::default(), 1, corner);
        let wrapped = build(&terrain, &Corridors::default(), &TreeEdits::default(), 1, corner).wrapped();
        for (i, j) in [(0, 0), (511, 511), (129, 500), (300, 3)] {
            let side = SIDE as i32;
            let x = (corner[0] + i).rem_euclid(side) as usize;
            let z = (corner[1] + j).rem_euclid(side) as usize;
            let (from, to) = ((j * side + i) as usize, z * SIDE + x);
            assert_eq!(plain.height[from], wrapped.height[to]);
            assert_eq!(plain.normal[from * 2 + 1], wrapped.normal[to * 2 + 1]);
            assert_eq!(plain.control[from], wrapped.control[to]);
            let node = [corner[0] + i, corner[1] + j].map(|v| v.div_euclid(32));
            if let Some([low, high]) = wrapped.bounds.at(node) {
                assert!(low <= wrapped.height[to] && wrapped.height[to] <= high);
            } else {
                assert!(i < 32 || j < 32 || i >= side - 32 || j >= side - 32);
            }
        }
    }
}
