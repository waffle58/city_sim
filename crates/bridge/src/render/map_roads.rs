//! Meshes of the paved roads that come with the map, and their bridges.
//!
//! The ground function lays a bed just under every road, so a ribbon at the
//! road's own height sits on the ground everywhere.

use std::collections::BTreeMap;

use sim::Terrain;
use sim::corridors::ROAD_CLEARANCE_M;
use sim::highways;
use sim::mapdata::MapRoad;

use super::mesh::MeshData;

const CHUNK_M: f32 = 1_000.0;
/// Rise of the crown over the edge, per metre of half width.
const CROWN: f32 = 0.02;
/// Gravel beside the asphalt, ending below the ground.
const SHOULDER_M: f32 = 1.1;
const SHOULDER_DROP_M: f32 = 0.3;
const PARAPET_HEIGHT_M: f32 = 0.9;
const PARAPET_WIDTH_M: f32 = 0.35;
const DECK_DEPTH_M: f32 = 1.1;
const PIER_SPACING_M: f32 = 28.0;
/// Lower spans stand on their abutments alone.
const MIN_PIER_HEIGHT_M: f32 = 3.0;

#[derive(Default)]
pub struct RoadChunk {
    pub mesh: MeshData,
    /// The city's highways where they go on past its edge.
    pub highways: MeshData,
    pub bridges: MeshData,
}

struct Section {
    center: [f32; 3],
    /// Horizontal unit vector to the right of travel.
    right: [f32; 2],
    forward: [f32; 3],
    along: f32,
}

fn sections(points: &[[f32; 3]]) -> Vec<Section> {
    let last = points.len() - 1;
    let mut along = 0.0;
    (0..points.len())
        .map(|i| {
            if i > 0 {
                let (a, b) = (points[i - 1], points[i]);
                along += (b[0] - a[0]).hypot(b[2] - a[2]);
            }
            let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(last)]);
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let run = d[0].hypot(d[2]).max(1e-4);
            let length = run.hypot(d[1]);
            Section {
                center: points[i],
                right: [-d[2] / run, d[0] / run],
                forward: d.map(|v| v / length),
                along,
            }
        })
        .collect()
}

impl Section {
    fn at(&self, across: f32, up: f32) -> [f32; 3] {
        [
            self.center[0] + self.right[0] * across,
            self.center[1] + up,
            self.center[2] + self.right[1] * across,
        ]
    }

    /// Normal of a surface that rises by `slope` per metre to the right.
    fn normal(&self, slope: f32) -> [f32; 3] {
        let f = self.forward;
        let r = [self.right[0], slope, self.right[1]];
        // right x forward points up.
        let n = [
            r[1] * f[2] - r[2] * f[1],
            r[2] * f[0] - r[0] * f[2],
            r[0] * f[1] - r[1] * f[0],
        ];
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        n.map(|v| v / length)
    }
}

/// Adds a flat-shaded quad; `corners` run clockwise seen from its front.
fn face(mesh: &mut MeshData, corners: [[f32; 3]; 4], uv: [[f32; 2]; 4]) {
    let [a, b, c, _] = corners;
    let (u, v) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let n = [
        v[1] * u[2] - v[2] * u[1],
        v[2] * u[0] - v[0] * u[2],
        v[0] * u[1] - v[1] * u[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    let indices: Vec<i32> = corners
        .iter()
        .zip(uv)
        .map(|(&corner, uv)| {
            mesh.normals.push(n.map(|v| v / length));
            mesh.uvs.push(uv);
            mesh.push_position(corner)
        })
        .collect();
    mesh.quad([indices[0], indices[1], indices[3], indices[2]]);
}

/// A road-aligned box strip between two sections, as (across, up) ranges.
fn beam(mesh: &mut MeshData, a: &Section, b: &Section, across: [f32; 2], up: [f32; 2]) {
    let [l, r] = across;
    let [low, high] = up;
    let (from, to) = (a.along, b.along);
    // Top, bottom, right side, left side.
    for (p, q, width) in [
        ([l, high], [r, high], r - l),
        ([r, low], [l, low], r - l),
        ([r, high], [r, low], high - low),
        ([l, low], [l, high], high - low),
    ] {
        face(
            mesh,
            [
                a.at(p[0], p[1]),
                b.at(p[0], p[1]),
                b.at(q[0], q[1]),
                a.at(q[0], q[1]),
            ],
            [[0.0, from], [0.0, to], [width, to], [width, from]],
        );
    }
}

fn pier(mesh: &mut MeshData, s: &Section, half_width: f32, ground: f32) {
    let top = s.center[1] - DECK_DEPTH_M + 0.1;
    let thick = 0.6;
    let forward = [s.right[1], -s.right[0]];
    let corner = |across: f32, ahead: f32, y: f32| {
        [
            s.center[0] + s.right[0] * across + forward[0] * ahead,
            y,
            s.center[2] + s.right[1] * across + forward[1] * ahead,
        ]
    };
    let ring = [
        [-half_width, thick],
        [half_width, thick],
        [half_width, -thick],
        [-half_width, -thick],
    ];
    for i in 0..4 {
        let (p, q) = (ring[i], ring[(i + 1) % 4]);
        let width = (q[0] - p[0]).hypot(q[1] - p[1]);
        let height = top - ground;
        face(
            mesh,
            [
                corner(q[0], q[1], top),
                corner(p[0], p[1], top),
                corner(p[0], p[1], ground),
                corner(q[0], q[1], ground),
            ],
            [[width, 0.0], [0.0, 0.0], [0.0, height], [width, height]],
        );
    }
}

fn push_row(mesh: &mut MeshData, road: &MapRoad, s: &Section) {
    let half = road.width * 0.5;
    // Main roads lie a little higher, so crossings never flicker.
    let lift = 0.008 * (6 - (road.class as i32).min(6)) as f32;
    let shoulder = half + SHOULDER_M;
    let columns = [
        (-shoulder, -SHOULDER_DROP_M, 0.25, 1.0),
        (-half, 0.0, CROWN, 0.0),
        (0.0, half * CROWN, 0.0, 0.0),
        (half, 0.0, -CROWN, 0.0),
        (shoulder, -SHOULDER_DROP_M, -0.25, 1.0),
    ];
    for (across, up, slope, gravel) in columns {
        mesh.push_position(s.at(across, up + lift));
        mesh.normals.push(s.normal(slope));
        mesh.tangents.push([s.right[0], 0.0, s.right[1], 1.0]);
        mesh.uvs.push([across, s.along]);
        mesh.colors
            .push([road.class as u8 as f32 / 8.0, half / 16.0, gravel, 1.0]);
    }
}

pub fn chunks(terrain: &Terrain) -> Vec<RoadChunk> {
    // Highways the city owns are drawn as its roads, bridges excepted.
    let half = [terrain.cols, terrain.rows]
        .map(|n| n.saturating_sub(1) as f32 * terrain.cell_size * 0.5);
    let Some(map) = terrain.map() else {
        return Vec::new();
    };
    let mut out: BTreeMap<(i32, i32), RoadChunk> = BTreeMap::new();
    for road in &map.roads {
        if !road.class.is_paved() || road.points.len() < 2 {
            continue;
        }
        let city = terrain.highways_built && road.is_highway();
        let sections = if city {
            sections(&highways::with_crossings(half, &road.points))
        } else {
            sections(&road.points)
        };
        let cell = |s: &Section| s.center.map(|v| (v / CHUNK_M).floor() as i32);
        let mut start = 0;
        while start + 1 < sections.len() {
            let here = cell(&sections[start]);
            let mut end = start + 1;
            while end + 1 < sections.len()
                && [0, 2].iter().all(|&i| cell(&sections[end])[i] == here[i])
            {
                end += 1;
            }
            let chunk = out.entry((here[0], here[2])).or_insert_with(|| {
                let origin = sections[start].center;
                RoadChunk {
                    mesh: MeshData::at(origin),
                    highways: MeshData::at(origin),
                    bridges: MeshData::at(origin),
                }
            });
            let mut joined = false;
            let mesh = if city {
                &mut chunk.highways
            } else {
                &mut chunk.mesh
            };
            for span in sections[start..=end].windows(2) {
                if city && highways::owns(half, span[0].center, span[1].center) {
                    joined = false;
                    continue;
                }
                if !joined {
                    push_row(mesh, road, &span[0]);
                    joined = true;
                }
                push_row(mesh, road, &span[1]);
                mesh.join_rows(5);
            }
            if road.is_bridge {
                add_bridge(&mut chunk.bridges, terrain, road, &sections[start..=end]);
            }
            start = end;
        }
    }
    out.into_values().collect()
}

fn add_bridge(mesh: &mut MeshData, terrain: &Terrain, road: &MapRoad, sections: &[Section]) {
    let edge = road.width * 0.5;
    for pair in sections.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let outer = edge + PARAPET_WIDTH_M;
        beam(
            mesh,
            a,
            b,
            [-outer, outer],
            [-DECK_DEPTH_M, -ROAD_CLEARANCE_M],
        );
        for [l, r] in [[-outer, -edge], [edge, outer]] {
            beam(mesh, a, b, [l, r], [-ROAD_CLEARANCE_M, PARAPET_HEIGHT_M]);
        }
    }
    let mut next = sections[0].along + PIER_SPACING_M * 0.5;
    for s in &sections[1..sections.len() - 1] {
        let ground = terrain.height_at(s.center[0], s.center[2]);
        if s.along >= next && s.center[1] - ground > MIN_PIER_HEIGHT_M {
            pier(mesh, s, edge * 0.7, ground - 1.5);
            next = s.along + PIER_SPACING_M;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::test_world;

    fn facing(mesh: &MeshData) {
        for t in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            // Clockwise fronts: the cross product points away from the normal.
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let n = mesh.normals[t[0] as usize];
            let dot = cross[0] * n[0] + cross[1] * n[1] + cross[2] * n[2];
            assert!(dot < 0.0, "triangle {t:?} faces away from its normal");
        }
    }

    #[test]
    fn roads_sit_just_above_the_ground_with_outward_faces() {
        let terrain = test_world::terrain();
        let chunks = chunks(&terrain);
        assert!(chunks.iter().any(|c| !c.bridges.is_empty()));
        for chunk in &chunks {
            facing(&chunk.mesh);
            facing(&chunk.bridges);
            if !chunk.bridges.is_empty() {
                continue;
            }
            for (p, uv) in chunk.mesh.positions.iter().zip(&chunk.mesh.uvs) {
                let o = chunk.mesh.origin;
                let gap = p[1] + o[1] - terrain.height_at(p[0] + o[0], p[2] + o[2]);
                if uv[0].abs() < 4.0 {
                    assert!((0.03..0.35).contains(&gap), "gap {gap} at {uv:?}");
                } else {
                    assert!(gap < 0.0, "shoulder floats {gap}");
                }
            }
        }
    }
}
