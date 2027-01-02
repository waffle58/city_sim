use super::*;
use crate::{
    lakes::Hollow,
    mapdata::{MapData, MapLayer},
    EditSource, HEIGHT_UNIT,
};

const PIT: [f32; 2] = [300.0, 0.0];

/// A 4 km world: sea west of x = -100, a plain 5 m above it to the east, and a
/// natural hollow below sea level around (700, 700).
fn coast() -> Terrain {
    let (spacing, side) = (8.0, 513u32);
    let half = (side - 1) as f32 * spacing * 0.5;
    let heights: Vec<f32> = (0..side * side)
        .map(|i| {
            let x = (i % side) as f32 * spacing - half;
            let z = (i / side) as f32 * spacing - half;
            let plain = 500.0 + ((x + 100.0) * 0.1).clamp(-20.0, 5.0);
            let hollow = (x - 700.0).hypot(z - 700.0) * 0.1 + 495.0;
            plain.min(hollow.max(495.0))
        })
        .collect();
    let map = MapData {
        id: 1,
        layers: vec![MapLayer::from_metres([-half; 2], spacing, side, side, &heights)],
        sea_level: Some(500.0),
        ..Default::default()
    };
    Terrain::from_map(1024, 2.0, Arc::new(map))
}

/// Levels a rectangle of world metres.
fn level(terrain: &mut Terrain, stroke: u64, x: [i32; 2], z: [i32; 2], metres: f32) {
    let vertices = |v: [i32; 2]| (v[0] + 1024) as u32 / 2..=(v[1] + 1024) as u32 / 2;
    let cells: Vec<_> = vertices(z)
        .flat_map(|z| vertices(x).map(move |x| (x, z, metres / HEIGHT_UNIT)))
        .collect();
    terrain.apply_edit(EditSource::PlayerBrush(stroke), &cells);
}

fn is_wet(terrain: &Terrain, [x, z]: [f32; 2]) -> bool {
    terrain.water_flow(x, z).is_some()
}

fn with_pit() -> Terrain {
    let mut terrain = coast();
    level(&mut terrain, 1, [270, 330], [-30, 30], 490.0);
    terrain.refresh_sea();
    terrain
}

#[test]
fn the_maps_sea_is_wet_and_inland_hollows_are_dry() {
    let terrain = with_pit();
    assert!(is_wet(&terrain, [-500.0, 0.0]) && is_wet(&terrain, [-110.0, 300.0]));
    assert!(is_wet(&terrain, [-1900.0, 1900.0]), "outside the city limits");
    assert!(!is_wet(&terrain, PIT), "a dug pit");
    assert!(!is_wet(&terrain, [700.0, 700.0]), "a hollow of the map");
    assert!(!is_wet(&terrain, [0.0, 0.0]));
}

#[test]
fn a_trench_floods_a_pit_and_filling_it_dries_the_pit() {
    let mut terrain = with_pit();
    level(&mut terrain, 2, [-120, 272], [-4, 4], 497.0);
    terrain.refresh_sea();
    assert!(is_wet(&terrain, PIT) && is_wet(&terrain, [100.0, 0.0]));
    assert!(!is_wet(&terrain, [700.0, 700.0]));
    // Counted from the old shore at -100, and growing on the way in.
    let travel = |x: f32, z: f32| terrain.sea_mask().unwrap().travel(x, z);
    assert_eq!(travel(-200.0, 0.0), Some(0.0));
    assert!((travel(100.0, 0.0).unwrap() - 200.0).abs() < 6.0);
    assert!((travel(300.0, 0.0).unwrap() - 400.0).abs() < 6.0);
    assert!(travel(326.0, 26.0) > travel(300.0, 0.0));
    assert_eq!(travel(100.0, 40.0), None);

    level(&mut terrain, 3, [50, 70], [-10, 10], 505.0);
    terrain.refresh_sea();
    assert!(!is_wet(&terrain, PIT) && is_wet(&terrain, [30.0, 0.0]));

    terrain.revert_source(EditSource::PlayerBrush(3));
    terrain.refresh_sea();
    assert!(is_wet(&terrain, PIT), "undo brings the water back");
    terrain.revert_source(EditSource::PlayerBrush(2));
    terrain.refresh_sea();
    assert!(!is_wet(&terrain, PIT));
}

#[test]
fn water_runs_on_through_the_maps_own_hollows_but_not_past_corners() {
    let mut terrain = coast();
    level(&mut terrain, 1, [-120, 700], [696, 704], 498.0);
    terrain.refresh_sea();
    assert!(is_wet(&terrain, [700.0, 700.0]) && is_wet(&terrain, [700.0, 730.0]));

    // Two pits that only meet at a corner.
    let mut terrain = coast();
    level(&mut terrain, 1, [-120, 100], [0, 20], 498.0);
    level(&mut terrain, 2, [102, 140], [22, 60], 498.0);
    terrain.refresh_sea();
    assert!(is_wet(&terrain, [90.0, 10.0]) && !is_wet(&terrain, [120.0, 40.0]));
}

#[test]
fn a_bay_that_is_cut_off_keeps_its_water_and_landfill_is_dry() {
    let mut terrain = coast();
    // A ring of land in the sea.
    for (stroke, x, z) in [
        (1, [-400, -200], [-100, -80]),
        (2, [-400, -200], [80, 100]),
        (3, [-400, -380], [-100, 100]),
        (4, [-220, -200], [-100, 100]),
    ] {
        level(&mut terrain, stroke, x, z, 503.0);
    }
    terrain.refresh_sea();
    assert!(is_wet(&terrain, [-300.0, 0.0]) && !is_wet(&terrain, [-390.0, 0.0]));
}

#[test]
fn a_lake_below_sea_level_gives_way_to_the_sea_and_comes_back() {
    let mut terrain = with_pit();
    assert_eq!(terrain.lake_spot_problem(PIT[0], PIT[1]), None);
    let hollow = Hollow::around(&terrain, PIT);
    assert!(hollow.max_level() > 504.0);
    terrain.create_lake(&hollow, 496.0).unwrap();
    assert!(terrain.player_lake_at(PIT[0], PIT[1]).is_some());

    level(&mut terrain, 2, [-120, 272], [-4, 4], 497.0);
    terrain.refresh_sea();
    terrain.refresh_lakes();
    assert!(terrain.player_lake_at(PIT[0], PIT[1]).is_none());
    assert!((terrain.water_flow(PIT[0], PIT[1]).unwrap().surface_y - 500.0).abs() < 0.01);
    assert!(terrain.lake_spot_problem(PIT[0], PIT[1]).is_some());

    terrain.revert_source(EditSource::PlayerBrush(2));
    terrain.refresh_sea();
    terrain.refresh_lakes();
    let lake = terrain.player_lake_at(PIT[0], PIT[1]).unwrap();
    assert_eq!(lake.surface_y(), 496.0);
}

#[test]
fn a_window_marks_dry_pits_up_to_their_rim_at_every_size() {
    let mut terrain = with_pit();
    for trench in [false, true] {
        if trench {
            level(&mut terrain, 2, [-120, 272], [-4, 4], 497.0);
            terrain.refresh_sea();
        }
        for size in 0..4u32 {
            let texel = 2 << size;
            let window = Window { level: size, x: -600 / texel, z: -600 / texel, cols: 800, rows: 800 };
            let wide = window.grown(1);
            let (mut heights, mut dry) = (vec![0.0; wide.len()], vec![0; window.len()]);
            terrain.fill_heights(&wide, &mut heights);
            terrain.sea_mask().unwrap().fill_dry(&window, &heights, &mut dry);
            let at = |x: i32, z: i32| dry[((z / texel - window.z) * 800 + x / texel - window.x) as usize];
            assert_eq!(at(304, 0), if trench { 0 } else { 255 }, "pit, size {size}");
            assert_eq!((at(-400, 0), at(-112, 304), at(0, 304)), (0, 0, 0), "sea and plain, size {size}");
            assert_eq!(at(704, 704), 255, "hollow, size {size}");
            // The first ground above the sea on the pit's rim takes the mark over.
            let rim = (304..400).step_by(texel as usize).find(|x| terrain.height_at_world(*x as f32, 0.0) >= 500.0);
            assert_eq!(at(rim.unwrap(), 0), if trench { 0 } else { 255 }, "rim, size {size}");
        }
    }
}

#[test]
fn the_watch_works_on_its_own_thread_and_settles() {
    let mut terrain = coast();
    let mut watch = SeaWatch::default();
    let settle = |watch: &mut SeaWatch, terrain: &mut Terrain| {
        watch.poll(terrain);
        while watch.is_busy() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            watch.poll(terrain);
        }
    };
    settle(&mut watch, &mut terrain);
    level(&mut terrain, 1, [270, 330], [-30, 30], 490.0);
    settle(&mut watch, &mut terrain);
    assert!(!is_wet(&terrain, PIT));
    let revision = terrain.sea_revision;
    level(&mut terrain, 2, [-120, 272], [-4, 4], 497.0);
    settle(&mut watch, &mut terrain);
    assert!(is_wet(&terrain, PIT));
    assert_eq!(terrain.sea_revision, revision + 1);
    assert!(watch.poll(&mut terrain).is_none() && !watch.is_busy());
}

/// Run with `--ignored --nocapture`, from the repository's own checkout.
#[test]
#[ignore = "needs the shipped map; prints timings"]
fn time_the_shipped_map() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mapssources/presets/cape_flattery.csmap");
    let map = MapData::read(std::path::Path::new(path)).unwrap();
    let mut terrain = Terrain::from_map(20_000, 2.0, Arc::new(map));
    for label in ["first", "again"] {
        let start = std::time::Instant::now();
        terrain.refresh_sea();
        println!("{label}: {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    }
    let natural = &terrain.sea.as_ref().unwrap().natural;
    let (mut mixed, mut dry_low) = (0, 0u32);
    for tile in &natural.tiles {
        if let Natural::Mixed(tile) = tile {
            mixed += 1;
            dry_low += combine(&tile.low, &tile.wet, |a, b| a & !b).iter().map(|b| b.count_ones()).sum::<u32>();
        }
    }
    println!("{mixed} mixed of {} tiles, {} m2 low but dry", natural.tiles.len(), dry_low * 4);
}
