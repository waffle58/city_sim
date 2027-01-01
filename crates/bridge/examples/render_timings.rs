//! Times the world-render builders on a real map, outside Godot.
//!
//! Run: `cargo run -p city_bridge --example render_timings --release -- \
//!       [map.csmap] [x z] [image folder]`
//! With an image folder it also writes a shaded picture of every terrain level
//! and a tree map, for judging the ground without starting the game.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use city_bridge::render::bench;
use sim::Terrain;
use sim::corridors::Corridors;
use sim::forest::TreeEdits;
use sim::mapdata::MapData;

const DEFAULT_MAP: &str = "mapssources/presets/cape_flattery.csmap";

fn timed<T>(label: &str, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = work();
    println!(
        "{label:<34}{:>9.2} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    out
}

fn percentiles(label: &str, mut times: Vec<f64>) {
    times.sort_by(f64::total_cmp);
    let at = |share: f64| times[((times.len() - 1) as f64 * share) as usize];
    println!(
        "{label:<34}median {:.2}  p95 {:.2}  max {:.2} ms",
        at(0.5),
        at(0.95),
        at(1.0)
    );
}

fn size_of(label: &str, meshes: &[&bench::MeshData]) {
    let vertices: usize = meshes.iter().map(|m| m.positions.len()).sum();
    let triangles: usize = meshes.iter().map(|m| m.indices.len() / 3).sum();
    println!(
        "  {label}: {} chunks, {vertices} vertices, {triangles} triangles",
        meshes.len()
    );
}

fn write_png(path: &Path, side: u32, rgb: &[u8]) {
    let file = std::fs::File::create(path).expect("image folder is writable");
    let mut encoder = png::Encoder::new(file, side, side);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().expect("valid image header");
    writer.write_image_data(rgb).expect("image was written");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.first().map_or(DEFAULT_MAP, String::as_str);
    let number = |i: usize| args.get(i).and_then(|v| v.parse::<f32>().ok());
    let map = timed("read map", || {
        MapData::read(Path::new(path)).expect("map is readable")
    });
    println!(
        "  {} rivers, {} lakes, {} roads, sea {:?}",
        map.rivers.len(),
        map.lakes.len(),
        map.roads.len(),
        map.sea_level
    );
    let terrain = timed("prepare ground", || {
        Terrain::from_map(20_000, 2.0, Arc::new(map))
    });
    let ground = terrain.ground().expect("map terrain has ground");
    let (roads, edits) = (Corridors::default(), TreeEdits::default());
    let center = [number(1).unwrap_or(0.0), number(2).unwrap_or(0.0)];

    for level in 0..bench::LEVELS {
        let corner = bench::recentred(level, center, None).expect("no window yet");
        let mut times = Vec::new();
        let mut built = None;
        for _ in 0..8 {
            let start = Instant::now();
            built = Some(bench::clipmap_level(&terrain, &roads, &edits, level, corner));
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        percentiles(&format!("clipmap level {level} (512x512)"), times);
        if let (Some(folder), Some(built)) = (args.get(3), built) {
            let mut rgb = Vec::with_capacity(512 * 512 * 3);
            for i in 0..512 * 512 {
                let n = [
                    built.normal[i * 2].to_f32(),
                    built.normal[i * 2 + 1].to_f32(),
                ];
                let up = (1.0 - n[0] * n[0] - n[1] * n[1]).max(0.0).sqrt();
                let light = (-0.55 * n[0] - 0.45 * n[1] + 0.7 * up).clamp(0.0, 1.0) * 200.0 + 25.0;
                let c = built.control[i].map(|v| v as f32 / 255.0);
                let wet = built.height[i] < 500.0;
                rgb.extend([
                    (light * (1.0 - c[1] * 0.6) * if wet { 0.3 } else { 1.0 } + c[0] * 60.0) as u8,
                    (light * (1.0 - c[2] * 0.5) * if wet { 0.5 } else { 1.0 }) as u8,
                    (light * (1.0 - c[0] * 0.6) * (1.0 - c[2] * 0.4)) as u8,
                ]);
            }
            write_png(
                &Path::new(folder).join(format!("level{level}.png")),
                512,
                &rgb,
            );
        }
    }

    let coast = timed("coast distance", || bench::Coast::new(ground));
    let site = bench::Site {
        terrain: &terrain,
        built_roads: &roads,
        coast: Some(&coast),
        edits: &edits,
        start: None,
    };
    timed("tree pattern and first chunk", || {
        bench::tree_chunk(&site, [0, 0], 256.0)
    });
    let middle = center.map(|v| (v / 256.0).floor() as i32);
    let (mut times, mut counts) = (Vec::new(), [0usize; 6]);
    let mut picture = vec![0u8; 1024 * 1024 * 3];
    for z in -8..8 {
        for x in -8..8 {
            let start = Instant::now();
            let chunk = bench::tree_chunk(&site, [middle[0] + x, middle[1] + z], 256.0);
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            for (species, list) in chunk.iter().enumerate() {
                counts[species] += list.len() / 16;
                for tree in list.chunks_exact(16) {
                    let px = ((tree[3] / 256.0 - (middle[0] - 8) as f32) * 64.0) as usize;
                    let pz = ((tree[11] / 256.0 - (middle[1] - 8) as f32) * 64.0) as usize;
                    let at = (pz.min(1023) * 1024 + px.min(1023)) * 3;
                    let color = [
                        [40, 110, 120],
                        [60, 130, 60],
                        [120, 150, 50],
                        [220, 200, 60],
                        [120, 255, 120],
                        [255, 80, 80],
                    ][species];
                    picture[at..at + 3].copy_from_slice(&color);
                }
            }
        }
    }
    percentiles("tree chunk (256 m, 256 chunks)", times);
    println!("  trees per species over 16.8 km2: {counts:?}");
    if let Some(folder) = args.get(3) {
        write_png(&Path::new(folder).join("trees.png"), 1024, &picture);
    }

    let map = ground.map();
    let rivers = timed("river ribbons", || bench::rivers(ground));
    size_of(
        "rivers",
        &rivers.iter().map(|c| &c.mesh).collect::<Vec<_>>(),
    );
    let lakes = timed("lake surfaces", || bench::lakes(map));
    size_of("lakes", &lakes.iter().map(|l| &l.mesh).collect::<Vec<_>>());
    let chunks = timed("map roads", || bench::road_chunks(&terrain));
    size_of("roads", &chunks.iter().map(|c| &c.mesh).collect::<Vec<_>>());
    size_of(
        "bridges",
        &chunks.iter().map(|c| &c.bridges).collect::<Vec<_>>(),
    );

    let start = Instant::now();
    let mut sum = 0.0;
    for i in 0..100_000 {
        sum += terrain.height_at(center[0] + (i % 400) as f32, center[1] + (i / 400) as f32);
    }
    println!(
        "single height lookups             {:.0} ns each (mean height {:.1})",
        start.elapsed().as_nanos() as f64 / 1e5,
        sum / 1e5
    );
}
