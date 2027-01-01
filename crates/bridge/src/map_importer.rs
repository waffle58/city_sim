//! World creation for the pre-game screen.

use std::path::Path;
use std::sync::Arc;

use godot::prelude::*;
use sim::mapdata::MapData;
use sim::mapimport::{self, ElevationUnits, Heightmap, ImportSettings};
use sim::{Sim, Terrain, Tunables};

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct MapImporter {
    source: Option<Heightmap>,
}

fn failure(message: &str) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("error", message);
    out
}

fn save_world(path: &str, terrain: Terrain) -> Result<(), String> {
    if Path::new(path).exists() {
        return Err("a save with that name already exists".to_string());
    }
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    Sim::new_world(seed, Tunables::default(), terrain)
        .save(path)
        .map_err(|error| error.to_string())
}

#[godot_api]
impl MapImporter {
    #[func]
    fn supported_extensions(&self) -> PackedStringArray {
        mapimport::SUPPORTED_EXTENSIONS
            .iter()
            .map(|e| GString::from(*e))
            .collect()
    }

    /// Read a heightmap and describe it, with an RGB preview.
    #[func]
    fn load_source(&mut self, path: GString) -> VarDictionary {
        self.source = None;
        let source = match Heightmap::load(Path::new(&path.to_string())) {
            Ok(source) => source,
            Err(error) => return failure(&error),
        };
        let sea_level = source.suggested_sea_level();
        let flood = source.has_ocean();
        let (width, height, pixels) = source.preview(1024, sea_level, flood);
        let [low, high] = source.range();
        let mut out = VarDictionary::new();
        out.set("error", "");
        out.set("sea_level", sea_level);
        out.set("has_ocean", flood);
        out.set("lakes", source.lake_count() as i64);
        out.set("rivers", source.river_count() as i64);
        out.set("streams", source.stream_count() as i64);
        out.set("width", source.width as i64);
        out.set("height", source.height as i64);
        out.set("preview_width", width as i64);
        out.set("preview_height", height as i64);
        out.set("preview", &PackedByteArray::from(pixels.as_slice()));
        out.set("metres", source.units == ElevationUnits::Metres);
        out.set("low", low);
        out.set("high", high);
        out.set("source_width_m", source.source_width_m.unwrap_or(0.0));
        self.source = Some(source);
        out
    }

    /// Redraw the preview for another waterline; same size as `load_source`'s.
    #[func]
    fn preview(&self, sea_level: f32, flood_ocean: bool) -> PackedByteArray {
        let Some(source) = &self.source else {
            return PackedByteArray::new();
        };
        let (_, _, pixels) = source.preview(1024, sea_level, flood_ocean);
        PackedByteArray::from(pixels.as_slice())
    }

    /// Build and save a world from the loaded heightmap. `elevation` holds
    /// `sea_level`, `peak_m` (0 keeps the file's metres), `relief` and
    /// `flood_ocean`.
    #[func]
    fn create_world(
        &self,
        save_path: GString,
        source_width_m: f32,
        center: Vector2,
        playable_m: f32,
        elevation: VarDictionary,
    ) -> VarDictionary {
        let Some(source) = &self.source else {
            return failure("choose a heightmap first");
        };
        let number = |key: &str, fallback: f32| {
            elevation
                .get(key)
                .and_then(|v| v.try_to::<f64>().ok())
                .map_or(fallback, |v| v as f32)
        };
        let settings = ImportSettings {
            source_width_m,
            center: [center.x, center.y],
            playable_m,
            sea_level: number("sea_level", source.suggested_sea_level()),
            peak_m: Some(number("peak_m", 0.0)).filter(|&v| v > 0.0),
            relief: number("relief", 1.0),
            flood_ocean: elevation
                .get("flood_ocean")
                .and_then(|v| v.try_to::<bool>().ok())
                .unwrap_or(true),
        };
        let imported = match source.build(&settings) {
            Ok(imported) => imported,
            Err(error) => return failure(&error),
        };
        let notes = imported.notes.join("\n");
        let terrain = Terrain::from_map(
            imported.cells,
            sim::TERRAIN_CELL_SIZE,
            Arc::new(imported.map),
        );
        match save_world(&save_path.to_string(), terrain) {
            Ok(()) => {
                let mut out = VarDictionary::new();
                out.set("error", "");
                out.set("notes", notes.as_str());
                out
            }
            Err(error) => failure(&error),
        }
    }

    /// Build and save a world from a baked `.csmap` (see `bake_preset`).
    #[func]
    fn create_preset_world(
        &self,
        save_path: GString,
        preset_path: GString,
        playable_m: f32,
    ) -> VarDictionary {
        let map = match MapData::read(Path::new(&preset_path.to_string())) {
            Ok(map) => map,
            Err(error) => return failure(&error.to_string()),
        };
        let terrain = Terrain::from_map(
            mapimport::playable_cells(playable_m),
            sim::TERRAIN_CELL_SIZE,
            Arc::new(map),
        );
        match save_world(&save_path.to_string(), terrain) {
            Ok(()) => {
                let mut out = VarDictionary::new();
                out.set("error", "");
                out
            }
            Err(error) => failure(&error),
        }
    }

    #[func]
    fn create_flat_world(&self, save_path: GString, playable_m: f32) -> VarDictionary {
        let cells = mapimport::playable_cells(playable_m);
        let terrain = Terrain::flat(
            cells,
            cells,
            sim::TERRAIN_CELL_SIZE,
            sim::TERRAIN_GROUND_LEVEL,
        );
        match save_world(&save_path.to_string(), terrain) {
            Ok(()) => {
                let mut out = VarDictionary::new();
                out.set("error", "");
                out
            }
            Err(error) => failure(&error),
        }
    }
}
