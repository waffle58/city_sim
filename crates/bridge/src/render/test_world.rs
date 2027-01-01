//! A small version 2 map with one of everything, for the renderer tests.

use std::sync::{Arc, OnceLock};

use sim::Terrain;
use sim::mapdata::{MapData, MapLake, MapLayer, MapRiver, MapRoad, Raster, RiverPoint, RoadClass};

pub fn terrain() -> Terrain {
    static MAP: OnceLock<Terrain> = OnceLock::new();
    MAP.get_or_init(|| Terrain::from_map(1_536, 2.0, Arc::new(map())))
        .snapshot()
}

fn square(half: f32, center: [f32; 2]) -> Vec<[f32; 2]> {
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    (0..4)
        .flat_map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            (0..4).map(move |k| {
                let t = k as f32 / 4.0;
                [0, 1].map(|axis| center[axis] + half * (a[axis] + (b[axis] - a[axis]) * t))
            })
        })
        .collect()
}

fn map() -> MapData {
    let (half, spacing) = (2_048.0f32, 8.0f32);
    let side = (half * 2.0 / spacing) as u32 + 1;
    let lake = [500.0, 500.0];
    let heights: Vec<f32> = (0..side * side)
        .map(|i| {
            let x = (i % side) as f32 * spacing - half;
            let z = (i / side) as f32 * spacing - half;
            let hills = 600.0 + 20.0 * (x / 300.0).sin() * (z / 260.0).cos();
            let from_lake = (x - lake[0]).abs().max((z - lake[1]).abs());
            let from_island = 20.0 - from_lake;
            if from_island > 0.0 {
                602.0
            } else if from_lake < 100.0 {
                595.0
            } else {
                hills.max(601.0)
            }
        })
        .collect();
    let river = |z: f32, y: f32, width: f32, is_stream: bool| MapRiver {
        name: String::new(),
        is_stream,
        points: (0..40)
            .map(|i| {
                let x = 400.0 - i as f32 * 20.0;
                RiverPoint {
                    x,
                    z: z + 15.0 * (x / 90.0).sin(),
                    surface_y: y - i as f32 * 0.1,
                    width,
                    depth: 2.5,
                    speed: 1.2,
                }
            })
            .collect(),
    };
    let road = |x: f32, is_bridge: bool, y: f32| MapRoad {
        name: String::new(),
        class: RoadClass::Secondary,
        is_bridge,
        width: 7.0,
        points: (0..30)
            .map(|i| {
                [
                    x + 4.0 * (i as f32 * 0.3).sin(),
                    y,
                    i as f32 * 12.0 - 1_200.0,
                ]
            })
            .collect(),
    };
    MapData {
        id: 3,
        layers: vec![MapLayer::from_metres(
            [-half; 2], spacing, side, side, &heights,
        )],
        sea_level: Some(500.0),
        mask: Some(Raster {
            origin: [-half; 2],
            spacing: 64.0,
            side: 64,
            channels: 4,
            data: [255u8, 140, 0, 0].repeat(64 * 64),
        }),
        rivers: vec![
            river(0.0, 600.0, 18.0, false),
            river(-300.0, 604.0, 3.0, true),
        ],
        lakes: vec![MapLake {
            name: String::new(),
            surface_y: 600.0,
            max_depth: 5.0,
            rings: vec![square(100.0, lake), square(20.0, lake)],
        }],
        roads: vec![road(-300.0, false, 610.0), road(1_200.0, true, 640.0)],
        ..Default::default()
    }
}
