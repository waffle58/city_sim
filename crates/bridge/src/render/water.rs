//! River ribbons and lake surfaces.

use std::collections::BTreeMap;

use sim::corridors::RIVER_OVERLAP_M;
use sim::ground::Ground;
use sim::mapdata::{MapData, MapLake, MapRiver, RiverPoint};
use sim::rivers::PlayerRivers;

use super::mesh::MeshData;

const CHUNK_M: f32 = 1_000.0;
/// Lakes reach this far under their banks.
const LAKE_OVERLAP_M: f32 = 3.0;
/// Length over which a river sinks into the water it joins, or rises from its
/// source.
const JOIN_M: f32 = 30.0;
/// How far a joining river ends below the surface it joins.
const JOIN_DROP_M: f32 = 0.05;
const LEGACY_CHUNK_M: f32 = 2_000.0;

/// Ribbon columns as fractions of the whole width, closer together at the
/// banks where depth and foam change.
const WIDE: [f32; 7] = [0.0, 0.07, 0.2, 0.5, 0.8, 0.93, 1.0];
const NARROW: [f32; 4] = [0.0, 0.3, 0.7, 1.0];

pub struct RiverChunk {
    pub mesh: MeshData,
    pub is_stream: bool,
    pub max_width: f32,
}

pub struct Lake {
    /// Index of the map lake; `None` for loose water of version 1 maps.
    pub source: Option<usize>,
    pub mesh: MeshData,
    pub surface_y: f32,
}

/// One cross-section of a ribbon.
struct Section {
    center: [f32; 3],
    flow: [f32; 3],
    /// Half widths to the left and right, limited inside tight bends.
    reach: [f32; 2],
    along: f32,
    speed: f32,
    depth: f32,
    width: f32,
    /// 1 in the river proper, 0 where it has merged into other water.
    presence: f32,
}

fn smoothstep(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Drops points that lie almost on the line between their neighbours, which
/// halves the thousands of small streams.
fn simplified(points: &[RiverPoint]) -> Vec<RiverPoint> {
    const MAX_GAP_M: f32 = 60.0;
    let mut out = vec![points[0]];
    let mut from = 0;
    while from + 1 < points.len() {
        let a = &points[from];
        let fits = |to: usize| {
            let b = &points[to];
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let length = dx.hypot(dz).max(1e-3);
            length <= MAX_GAP_M
                && points[from + 1..to].iter().all(|p| {
                    let (x, z) = (p.x - a.x, p.z - a.z);
                    let t = (x * dx + z * dz) / (length * length);
                    let level = a.surface_y + (b.surface_y - a.surface_y) * t;
                    (x * dz - z * dx).abs() / length < 0.02 * p.width + 0.1
                        && (p.surface_y - level).abs() < 0.06
                })
        };
        let mut to = from + 1;
        while to + 1 < points.len() && fits(to + 1) {
            to += 1;
        }
        out.push(points[to]);
        from = to;
    }
    out
}

/// `source` and `mouth` are the surfaces of the water at the ends, if any.
fn sections(points: &[RiverPoint], source: Option<f32>, mouth: Option<f32>) -> Vec<Section> {
    let points = simplified(points);
    let last = points.len() - 1;
    let mut along = vec![0.0f32; points.len()];
    for i in 1..points.len() {
        let (a, b) = (&points[i - 1], &points[i]);
        along[i] = along[i - 1] + (b.x - a.x).hypot(b.z - a.z);
    }
    let length = along[last];
    let join = JOIN_M.min(length * 0.4).max(0.1);

    let tangent = |i: usize| {
        let (a, b) = (&points[i.saturating_sub(1)], &points[(i + 1).min(last)]);
        let (dx, dz) = (b.x - a.x, b.z - a.z);
        let run = dx.hypot(dz).max(1e-4);
        [dx / run, (b.surface_y - a.surface_y) / run, dz / run]
    };
    (0..points.len())
        .map(|i| {
            let p = &points[i];
            let flow = tangent(i);
            let (before, after) = (tangent(i.saturating_sub(1)), tangent((i + 1).min(last)));
            let run = along[(i + 1).min(last)] - along[i.saturating_sub(1)];
            // Positive when the river turns towards +side, the right bank.
            let turn = (before[0] * after[2] - before[2] * after[0]) / run.max(0.1);
            let half = p.width * 0.5 + RIVER_OVERLAP_M;
            let inner = if turn.abs() > 1e-5 {
                half.min(0.9 / turn.abs())
            } else {
                half
            };
            let from_source = smoothstep(0.0, join, along[i]);
            let to_mouth = smoothstep(0.0, join, length - along[i]);
            let mut y = p.surface_y;
            for (water, apart) in [(source, from_source), (mouth, to_mouth)] {
                if let Some(level) = water {
                    y = (level - JOIN_DROP_M) + (y - (level - JOIN_DROP_M)) * apart;
                }
            }
            Section {
                center: [p.x, y, p.z],
                flow,
                reach: if turn > 0.0 {
                    [half, inner]
                } else {
                    [inner, half]
                },
                along: along[i],
                speed: p.speed,
                depth: p.depth,
                width: p.width,
                presence: from_source * if mouth.is_some() { to_mouth } else { 1.0 },
            }
        })
        .collect()
}

fn push_row(mesh: &mut MeshData, s: &Section, columns: &[f32]) {
    let [fx, fy, fz] = s.flow;
    let length = (1.0 + fy * fy).sqrt();
    for &u in columns {
        let side = (u - 0.5) * 2.0;
        let offset = side * if side < 0.0 { s.reach[0] } else { s.reach[1] };
        mesh.push_position([
            s.center[0] - fz * offset,
            s.center[1],
            s.center[2] + fx * offset,
        ]);
        mesh.normals
            .push([-fx * fy / length, 1.0 / length, -fz * fy / length]);
        mesh.tangents
            .push([fx / length, fy / length, fz / length, 1.0]);
        mesh.uvs.push([u, s.along]);
        let half = s.width * 0.5;
        let across = (side.abs() * (half + RIVER_OVERLAP_M) / half).min(1.0);
        let depth = s.depth * (1.0 - across * across);
        let from_edge = (1.0 - side.abs()) * (half + RIVER_OVERLAP_M);
        let open = smoothstep(0.0, RIVER_OVERLAP_M + half.min(3.0), from_edge);
        mesh.colors.push([
            (s.speed / 4.0).min(1.0),
            (depth / 8.0).min(1.0),
            open * s.presence,
            (s.width / 64.0).min(1.0),
        ]);
    }
}

/// The map's own rivers.
pub fn rivers(ground: &Ground) -> Vec<RiverChunk> {
    let rivers = ground.map().rivers.iter().enumerate();
    ribbons(rivers.filter(|(_, river)| !river.points.is_empty()).map(|(index, river)| {
        let water = |p: Option<&RiverPoint>| ground.receiving_water(index, p?);
        (river, [water(river.points.first()), water(river.points.last())])
    }))
}

pub fn player_rivers(rivers: &PlayerRivers) -> Vec<RiverChunk> {
    let pairs = rivers.courses.iter().zip(&rivers.list);
    ribbons(pairs.map(|(course, river)| (course, [river.source, river.mouth])))
}

/// Ribbons cut into pieces of about a kilometre; neighbouring streams share a
/// chunk so thousands of them stay cheap to draw. Each river comes with the
/// surfaces of the water at its ends.
fn ribbons<'a>(
    rivers: impl Iterator<Item = (&'a MapRiver, [Option<f32>; 2])>,
) -> Vec<RiverChunk> {
    let mut chunks: BTreeMap<(bool, i32, i32), RiverChunk> = BTreeMap::new();
    for (river, [source, mouth]) in rivers {
        if river.points.len() < 2 {
            continue;
        }
        let sections = sections(&river.points, source, mouth);
        let widest = river.points.iter().map(|p| p.width).fold(0.0, f32::max);
        let columns: &[f32] = if widest < 6.0 { &NARROW } else { &WIDE };
        let cell = |s: &Section| {
            (
                (s.center[0] / CHUNK_M).floor() as i32,
                (s.center[2] / CHUNK_M).floor() as i32,
            )
        };
        let mut start = 0;
        while start + 1 < sections.len() {
            let here = cell(&sections[start]);
            let mut end = start + 1;
            while end + 1 < sections.len() && cell(&sections[end]) == here {
                end += 1;
            }
            let chunk = chunks
                .entry((river.is_stream, here.0, here.1))
                .or_insert_with(|| RiverChunk {
                    mesh: MeshData::at(sections[start].center),
                    is_stream: river.is_stream,
                    max_width: 0.0,
                });
            chunk.max_width = chunk.max_width.max(widest);
            push_row(&mut chunk.mesh, &sections[start], columns);
            for section in &sections[start + 1..=end] {
                push_row(&mut chunk.mesh, section, columns);
                chunk.mesh.join_rows(columns.len());
            }
            start = end;
        }
    }
    chunks.into_values().collect()
}

/// Moves a ring outwards (islands inwards), so the shore lies under the bank.
fn widened(ring: &[[f32; 2]], is_shore: bool) -> Vec<[f32; 2]> {
    let count = ring.len();
    let area: f32 = (0..count)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % count]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let sign = if (area > 0.0) == is_shore { 1.0 } else { -1.0 };
    (0..count)
        .map(|i| {
            let (a, p, b) = (
                ring[(i + count - 1) % count],
                ring[i],
                ring[(i + 1) % count],
            );
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let length = dx.hypot(dz).max(1e-4);
            let by = LAKE_OVERLAP_M * sign / length;
            [p[0] + dz * by, p[1] - dx * by]
        })
        .collect()
}

/// A flat sheet of water inside the first ring and outside the others.
pub fn sheet(rings: &[Vec<[f32; 2]>], surface_y: f32) -> MeshData {
    let mut outline: Vec<[f32; 2]> = Vec::new();
    let mut holes: Vec<u32> = Vec::new();
    for (i, ring) in rings.iter().enumerate() {
        if i > 0 {
            holes.push(outline.len() as u32);
        }
        outline.extend(ring);
    }
    let corner = outline.first().copied().unwrap_or_default();
    let origin = [corner[0], surface_y, corner[1]];
    let mut triangles: Vec<u32> = Vec::new();
    earcut::Earcut::new().earcut(outline.iter().copied(), &holes, &mut triangles);
    let mut mesh = MeshData::at(origin);
    for p in &outline {
        mesh.push_position([p[0], surface_y, p[1]]);
        mesh.normals.push([0.0, 1.0, 0.0]);
        mesh.uvs.push(*p);
    }
    for t in triangles.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| outline[i as usize]);
        let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let order = if cross > 0.0 { [0, 1, 2] } else { [0, 2, 1] };
        mesh.indices.extend(order.map(|i: usize| t[i] as i32));
    }
    mesh
}

fn lake(source: usize, lake: &MapLake) -> Option<Lake> {
    if lake.rings.first()?.len() < 3 {
        return None;
    }
    let rings = lake.rings.iter().enumerate();
    let rings: Vec<_> = rings
        .filter(|(_, ring)| ring.len() >= 3)
        .map(|(i, ring)| widened(ring, i == 0))
        .collect();
    let mesh = sheet(&rings, lake.surface_y);
    (!mesh.is_empty()).then_some(Lake {
        source: Some(source),
        mesh,
        surface_y: lake.surface_y,
    })
}

/// Lake surfaces. Version 1 maps store all inland water as loose triangles,
/// which are returned in square pieces instead.
pub fn lakes(map: &MapData) -> Vec<Lake> {
    let mut out: Vec<Lake> = (map.lakes.iter().enumerate())
        .filter_map(|(i, l)| lake(i, l))
        .collect();
    let mut pieces: BTreeMap<(i32, i32), MeshData> = BTreeMap::new();
    for triangle in map.legacy_water.chunks_exact(3) {
        let key = (
            (triangle[0][0] / LEGACY_CHUNK_M).floor() as i32,
            (triangle[0][2] / LEGACY_CHUNK_M).floor() as i32,
        );
        let mesh = pieces
            .entry(key)
            .or_insert_with(|| MeshData::at(triangle[0]));
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]];
        let cross = (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0]);
        for p in if cross > 0.0 { [a, b, c] } else { [a, c, b] } {
            let index = mesh.push_position(p);
            mesh.normals.push([0.0, 1.0, 0.0]);
            mesh.uvs.push([p[0], p[2]]);
            mesh.indices.push(index);
        }
    }
    out.extend(pieces.into_values().map(|mesh| Lake {
        source: None,
        surface_y: mesh.origin[1],
        mesh,
    }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::test_world;

    fn up_facing_area(mesh: &MeshData) -> f32 {
        mesh.indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
                let cross = (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0]);
                assert!(cross > -0.01, "triangle faces down");
                cross * 0.5
            })
            .sum()
    }

    #[test]
    fn river_edges_are_buried_and_the_middle_is_not() {
        let terrain = test_world::terrain();
        let chunks = rivers(terrain.ground().unwrap());
        assert!(!chunks.is_empty());
        for chunk in &chunks {
            let mesh = &chunk.mesh;
            assert!(up_facing_area(mesh) > 0.0);
            for (i, p) in mesh.positions.iter().enumerate() {
                let u = mesh.uvs[i][0];
                let world = [
                    p[0] + mesh.origin[0],
                    p[1] + mesh.origin[1],
                    p[2] + mesh.origin[2],
                ];
                let ground = terrain.height_at(world[0], world[2]);
                let along = mesh.uvs[i][1];
                if !(JOIN_M..700.0).contains(&along) {
                    continue;
                }
                if u == 0.5 {
                    assert!(ground < world[1], "dry at {world:?}");
                } else if u == 0.0 || u == 1.0 {
                    assert!(ground > world[1], "edge shows at {world:?}: {ground}");
                }
            }
        }
    }

    #[test]
    fn lake_surfaces_leave_their_islands_open() {
        let terrain = test_world::terrain();
        let lakes = lakes(terrain.map().unwrap());
        assert_eq!(lakes.len(), 1);
        // 200 m square lake with a 40 m square island, edges under the banks.
        let area = up_facing_area(&lakes[0].mesh);
        let expected = 206.0f32.powi(2) - 34.0f32.powi(2);
        assert!((area / expected - 1.0).abs() < 0.05, "{area} vs {expected}");
    }

    #[test]
    fn version_1_triangles_become_upward_surfaces() {
        let map = MapData {
            legacy_water: vec![[0.0, 510.0, 0.0], [0.0, 510.0, 10.0], [10.0, 510.0, 0.0]],
            ..Default::default()
        };
        let lakes = lakes(&map);
        assert_eq!(lakes[0].surface_y, 510.0);
        assert!((up_facing_area(&lakes[0].mesh) - 50.0).abs() < 1e-3);
    }
}
