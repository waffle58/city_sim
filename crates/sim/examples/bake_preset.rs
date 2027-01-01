//! Bakes a heightmap into the `.csmap` used by the Cape Flattery preset.
//!
//! Run: `cargo run -p sim --example bake_preset --release -- <heightmap> <out.csmap> [peak_m] [sea_shade]`
//! Use the image's reported width when available, otherwise 80 km. The 40 km
//! playable area is centred, the sea level and ocean flooding come from the
//! image, and relief is 1.0. Shaded images default to a 600 m peak and a
//! detected shoreline unless measured values are supplied. `sea_shade` is
//! normalized to 0..1.
//!
//! For the supplied Cape Flattery image, spline `z_m` samples fitted against
//! bilinearly sampled 8-bit heightmap shades give an approximate 509.1 m
//! peak and sea shade of 22.35 / 255 = 0.08765. This is a source-derived
//! calibration, not surveyed ground truth. The filename supplies the
//! approximately 49.6 km projected image width.

use std::path::Path;

use sim::mapimport::{ElevationUnits, Heightmap, ImportSettings};

const SOURCE_WIDTH_M: f32 = 80_000.0;
const PLAYABLE_M: f32 = 40_000.0;
const SHADED_PEAK_M: f32 = 600.0;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if !(3..=5).contains(&args.len()) {
        return Err("usage: bake_preset <heightmap> <out.csmap> [peak_m] [sea_shade]".to_string());
    }
    let source = &args[1];
    let out = &args[2];
    let peak = match args.get(3) {
        Some(value) => value
            .parse::<f32>()
            .map_err(|_| "peak_m must be a positive number".to_string())?,
        None => SHADED_PEAK_M,
    };
    let sea_shade = match args.get(4) {
        Some(value) => {
            let shade = value
                .parse::<f32>()
                .map_err(|_| "sea_shade must be between 0 and 1".to_string())?;
            if !(0.0..=1.0).contains(&shade) {
                return Err("sea_shade must be between 0 and 1".to_string());
            }
            Some(shade)
        }
        None => None,
    };
    let heightmap = Heightmap::load(Path::new(source))?;
    let settings = ImportSettings {
        source_width_m: heightmap.source_width_m.unwrap_or(SOURCE_WIDTH_M),
        center: [0.5, 0.5],
        playable_m: PLAYABLE_M,
        sea_level: sea_shade.unwrap_or_else(|| heightmap.suggested_sea_level()),
        peak_m: (heightmap.units == ElevationUnits::Shades).then_some(peak),
        relief: 1.0,
        flood_ocean: heightmap.has_ocean(),
    };
    if args.len() > 3 && heightmap.units != ElevationUnits::Shades {
        return Err("peak_m and sea_shade apply only to shaded heightmaps".to_string());
    }
    if heightmap.units == ElevationUnits::Shades && settings.sea_level >= heightmap.range()[1] {
        return Err("sea_shade must be below the lightest heightmap shade".to_string());
    }
    println!(
        "source width: {:.1} m; sea level: {:.6}; shaded peak: {:?} m",
        settings.source_width_m, settings.sea_level, settings.peak_m
    );
    println!(
        "detected {} lakes, {} rivers and {} streams",
        heightmap.lake_count(),
        heightmap.river_count(),
        heightmap.stream_count()
    );
    let imported = heightmap.build(&settings)?;
    for note in &imported.notes {
        println!("{note}");
    }
    imported
        .map
        .write(Path::new(out))
        .map_err(|error| error.to_string())?;
    println!("wrote {out}");
    Ok(())
}
