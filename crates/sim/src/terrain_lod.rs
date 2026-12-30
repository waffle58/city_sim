//! Distance-based quadtree of render tiles over the playable grid and the
//! scenery around it. Level `L` tiles have 16×16 cells of `cell_size << L`;
//! level 0 tiles inside the playable area are the terrain chunks.

use std::collections::HashSet;

use crate::mapimport::WORLD_SIZE_M;
use crate::terrain::{ChunkMesh, Terrain};
use crate::{HEIGHT_UNIT, TERRAIN_CHUNK_CELLS};

/// A tile splits while the camera is closer than this many times its width.
const SPLIT_FACTOR: f32 = 2.5;
const MAX_LEVEL: u32 = 15;
/// Road ground stays at these levels within these distances, so coarse
/// triangles do not rise through cuttings.
const ROAD_DETAIL: [(u32, f32); 2] = [(0, 800.0), (1, 2_500.0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileId {
    pub level: u32,
    pub x: i32,
    pub z: i32,
}

fn gap(rect: [f32; 4], x: f32, z: f32) -> f32 {
    let dx = (rect[0] - x).max(x - rect[2]).max(0.0);
    let dz = (rect[1] - z).max(z - rect[3]).max(0.0);
    dx.hypot(dz)
}

fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

impl Terrain {
    /// [min_x, min_z, max_x, max_z] of everything that gets drawn.
    pub fn world_extent(&self) -> [f32; 4] {
        match self.map() {
            Some(map) => map.extent(),
            // A flat world has no map, so it is given the same size.
            None => {
                let e = self.extent();
                let (x, z) = ((e[0] + e[2]) * 0.5, (e[1] + e[3]) * 0.5);
                let half = WORLD_SIZE_M * 0.5;
                [x - half, z - half, x + half, z + half]
            }
        }
    }

    fn tile_rect(&self, id: TileId) -> [f32; 4] {
        let size = self.cell_size * (TERRAIN_CHUNK_CELLS << id.level) as f32;
        let x = self.origin[0] + id.x as f32 * size;
        let z = self.origin[1] + id.z as f32 * size;
        [x, z, x + size, z + size]
    }

    /// Ground height anywhere in the drawn world.
    fn scenery_height(&self, wx: f32, wz: f32) -> f32 {
        let extent = self.extent();
        if wx >= extent[0] && wx <= extent[2] && wz >= extent[1] && wz <= extent[3] {
            return self.height_at(wx, wz);
        }
        match self.map() {
            Some(map) => map.sample(wx, wz) * HEIGHT_UNIT,
            None => self.height_at(wx, wz),
        }
    }

    /// The tiles to draw for a camera position, covering the world once.
    pub fn select_tiles(&self, camera: [f32; 3]) -> Vec<TileId> {
        let mut graded = HashSet::new();
        let chunks_x = self.chunks_x().max(1) as usize;
        for chunk in self.graded_chunks() {
            let (x, z) = ((chunk % chunks_x) as i32, (chunk / chunks_x) as i32);
            for level in 0..=MAX_LEVEL {
                graded.insert(TileId {
                    level,
                    x: x >> level,
                    z: z >> level,
                });
            }
        }

        let world = self.world_extent();
        let chunk_m = self.cell_size * TERRAIN_CHUNK_CELLS as f32;
        let span = (world[2] - world[0]).max(world[3] - world[1]);
        let level = ((span / chunk_m).log2().ceil().max(0.0) as u32).min(MAX_LEVEL);
        let size = chunk_m * (1u32 << level) as f32;
        let index = |v: f32, axis: usize| ((v - self.origin[axis]) / size).floor() as i32;
        let mut out = Vec::new();
        for z in index(world[1], 1)..=index(world[3], 1) {
            for x in index(world[0], 0)..=index(world[2], 0) {
                self.select_into(TileId { level, x, z }, camera, &graded, &mut out);
            }
        }
        out
    }

    fn select_into(
        &self,
        id: TileId,
        camera: [f32; 3],
        graded: &HashSet<TileId>,
        out: &mut Vec<TileId>,
    ) {
        let rect = self.tile_rect(id);
        if !overlaps(rect, self.world_extent()) {
            return;
        }
        if id.level > 0 && self.should_split(id, rect, camera, graded) {
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let child = TileId {
                    level: id.level - 1,
                    x: id.x * 2 + dx,
                    z: id.z * 2 + dz,
                };
                self.select_into(child, camera, graded, out);
            }
        } else {
            out.push(id);
        }
    }

    fn should_split(
        &self,
        id: TileId,
        rect: [f32; 4],
        camera: [f32; 3],
        graded: &HashSet<TileId>,
    ) -> bool {
        let size = rect[2] - rect[0];
        let playable = self.extent();
        // Scenery never needs the detail of buildable ground.
        let near = |margin: f32| {
            overlaps(
                rect,
                [
                    playable[0] - margin,
                    playable[1] - margin,
                    playable[2] + margin,
                    playable[3] + margin,
                ],
            )
        };
        let min_level = if near(3_000.0) {
            0
        } else if near(12_000.0) {
            5
        } else {
            6
        };
        if id.level <= min_level {
            return false;
        }
        let ground = self.scenery_height((rect[0] + rect[2]) * 0.5, (rect[1] + rect[3]) * 0.5);
        let flat = gap(rect, camera[0], camera[2]);
        let distance = flat.hypot((camera[1] - ground).max(0.0));
        distance < size * SPLIT_FACTOR
            || (graded.contains(&id)
                && ROAD_DETAIL
                    .iter()
                    .any(|&(level, range)| id.level > level && distance < range))
    }

    /// Mesh of one tile, with a skirt hiding the seams between detail levels.
    pub fn tile_mesh(&self, id: TileId) -> ChunkMesh {
        let chunk = |v: i32, count: u32| (v >= 0 && (v as u32) < count).then_some(v as u32);
        let inside = (id.level == 0)
            .then(|| chunk(id.x, self.chunks_x()).zip(chunk(id.z, self.chunks_y())))
            .flatten();
        let mut mesh = match inside {
            Some((cx, cz)) => self.chunk_mesh(cx, cz),
            None => self.coarse_mesh(id),
        };
        let size = self.tile_rect(id)[2] - self.tile_rect(id)[0];
        add_skirt(&mut mesh, 2.0 + size * 0.04);
        mesh
    }

    fn coarse_mesh(&self, id: TileId) -> ChunkMesh {
        const CELLS: usize = TERRAIN_CHUNK_CELLS as usize;
        const SIDE: usize = CELLS + 1;
        let rect = self.tile_rect(id);
        let step = (rect[2] - rect[0]) / CELLS as f32;
        let world = self.world_extent();
        // One extra ring of heights for the edge normals.
        let at = |i: usize, axis: usize| rect[axis] + (i as f32 - 1.0) * step;
        let heights: Vec<f32> = (0..SIDE + 2)
            .flat_map(|j| (0..SIDE + 2).map(move |i| (i, j)))
            .map(|(i, j)| {
                self.scenery_height(
                    at(i, 0).clamp(world[0], world[2]),
                    at(j, 1).clamp(world[1], world[3]),
                )
            })
            .collect();
        let h = |i: usize, j: usize| heights[(j + 1) * (SIDE + 2) + i + 1];

        let mut positions = Vec::with_capacity(SIDE * SIDE);
        let mut normals = Vec::with_capacity(SIDE * SIDE);
        let mut uvs = Vec::with_capacity(SIDE * SIDE);
        for j in 0..SIDE {
            for i in 0..SIDE {
                let x = (rect[0] + i as f32 * step).clamp(world[0], world[2]);
                let z = (rect[1] + j as f32 * step).clamp(world[1], world[3]);
                positions.push([x, h(i, j), z]);
                let dx = (heights[(j + 1) * (SIDE + 2) + i + 2]
                    - heights[(j + 1) * (SIDE + 2) + i])
                    / (2.0 * step);
                let dz = (heights[(j + 2) * (SIDE + 2) + i + 1] - heights[j * (SIDE + 2) + i + 1])
                    / (2.0 * step);
                let length = (dx * dx + 1.0 + dz * dz).sqrt();
                normals.push([-dx / length, 1.0 / length, -dz / length]);
                uvs.push([x, z]);
            }
        }
        let mut indices = Vec::with_capacity(CELLS * CELLS * 6);
        for j in 0..CELLS {
            for i in 0..CELLS {
                let a = (j * SIDE + i) as i32;
                let (b, c) = (a + 1, a + SIDE as i32);
                indices.extend_from_slice(&[a, b, c, b, c + 1, c]);
            }
        }
        ChunkMesh {
            positions,
            normals,
            uvs,
            indices,
            lod2_indices: Vec::new(),
            lod4_indices: Vec::new(),
            lod2_error: 0.0,
            lod4_error: 0.0,
        }
    }
}

/// Hang a vertical strip from the tile's rim, visible from either side.
fn add_skirt(mesh: &mut ChunkMesh, depth: f32) {
    let count = mesh.positions.len();
    let Some(width) = mesh
        .positions
        .iter()
        .position(|p| p[2] != mesh.positions[0][2])
    else {
        return;
    };
    let rows = count / width;
    if width < 2 || rows < 2 {
        return;
    }
    let rim: Vec<usize> = (0..width)
        .chain((1..rows).map(|j| j * width + width - 1))
        .chain((0..width - 1).rev().map(|i| (rows - 1) * width + i))
        .chain((0..rows - 1).rev().map(|j| j * width))
        .collect();
    let first = count as i32;
    for &v in &rim {
        let [x, y, z] = mesh.positions[v];
        mesh.positions.push([x, y - depth, z]);
        mesh.normals.push(mesh.normals[v]);
        mesh.uvs.push(mesh.uvs[v]);
    }
    let mut skirt = Vec::with_capacity(rim.len() * 12);
    for (k, pair) in rim.windows(2).enumerate() {
        let (a, b) = (pair[0] as i32, pair[1] as i32);
        let (c, d) = (first + k as i32, first + k as i32 + 1);
        skirt.extend_from_slice(&[a, b, c, b, d, c, a, c, b, b, c, d]);
    }
    for indices in [
        &mut mesh.indices,
        &mut mesh.lod2_indices,
        &mut mesh.lod4_indices,
    ] {
        if !indices.is_empty() {
            indices.extend_from_slice(&skirt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapdata::{MapData, MapLayer};

    fn big_world() -> Terrain {
        let map = MapData {
            id: 1,
            layers: vec![MapLayer {
                origin: [-40_000.0, -40_000.0],
                spacing: 40_000.0,
                cols: 3,
                rows: 3,
                data: vec![10_000; 9],
            }],
            water_level_m: None,
            water_surface: Vec::new(),
        };
        Terrain::from_map(20_000, 2.0, std::sync::Arc::new(map))
    }

    #[test]
    fn tiles_cover_the_world_once_with_few_tiles() {
        let terrain = big_world();
        for camera in [[0.0, 530.0, 0.0], [19_000.0, 5_000.0, -15_000.0]] {
            let tiles = terrain.select_tiles(camera);
            assert!(tiles.len() < 3_000, "{} tiles", tiles.len());
            let world = terrain.world_extent();
            for point in [[0.0, 0.0], [12_345.0, -6_789.0], [-39_000.0, 30_000.0]] {
                assert!(point[0] > world[0] && point[0] < world[2]);
                let covering = tiles
                    .iter()
                    .filter(|&&id| {
                        let r = terrain.tile_rect(id);
                        point[0] >= r[0] && point[0] < r[2] && point[1] >= r[1] && point[1] < r[3]
                    })
                    .count();
                assert_eq!(covering, 1);
            }
        }
    }

    #[test]
    fn nearby_ground_is_drawn_at_full_detail() {
        let terrain = big_world();
        let tiles = terrain.select_tiles([10.0, 510.0, 10.0]);
        let under_camera = tiles.iter().find(|&&id| {
            let r = terrain.tile_rect(id);
            id.level == 0 && gap(r, 10.0, 10.0) == 0.0
        });
        assert!(under_camera.is_some());
    }

    #[test]
    fn tile_meshes_have_a_skirt_below_their_rim() {
        let terrain = big_world();
        for id in [
            TileId {
                level: 0,
                x: 5,
                z: 5,
            },
            TileId {
                level: 6,
                x: -1,
                z: 0,
            },
        ] {
            let mesh = terrain.tile_mesh(id);
            assert_eq!(mesh.positions.len(), 17 * 17 + 16 * 4 + 1);
            assert!(mesh
                .indices
                .iter()
                .all(|&i| (i as usize) < mesh.positions.len()));
            assert!(mesh.positions[289][1] < mesh.positions[0][1] - 1.0);
        }
    }
}
