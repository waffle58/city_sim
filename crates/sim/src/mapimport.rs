//! Reading heightmaps and turning a chosen square of one into a layered world.

use std::path::{Path, PathBuf};

use crate::landcover::{self, Geo};
use crate::mapdata::{mask_from_cover, MapData, MapLayer, Raster};
use crate::water::{self, Ground, Spline, SplineKind};
use crate::{ocean, GROUND_LEVEL_M, TERRAIN_CELL_SIZE, TERRAIN_CHUNK_CELLS};

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "png", "tif", "tiff", "hgt", "asc", "r16", "raw", "jpg", "jpeg", "bmp", "tga", "exr",
];
pub const MIN_PLAYABLE_M: f32 = 1_000.0;
pub const MAX_PLAYABLE_M: f32 = 40_000.0;
/// Side of the whole drawn map, playable area included.
pub const WORLD_SIZE_M: f32 = 80_000.0;

const MAX_SOURCE_PIXELS: usize = 300_000_000;
const METRES_PER_DEGREE: f64 = 111_320.0;
/// Steepest rise from the flooded sea's edge, in metres per metre.
const SHORE_GRADE: f32 = 0.25;
/// Finest spacing worth storing; the grid interpolates smoothly below it.
const MIN_LAYER_SPACING: f32 = 4.0;
const MAX_LAYER_SIDE: f32 = 8192.0;
/// How far each layer reaches beyond the playable edge, and its coarsest detail.
/// The last one always reaches the edge of the map.
const LAYERS: [(f32, f32); 3] = [(3_000.0, 0.0), (12_000.0, 64.0), (f32::INFINITY, 128.0)];
/// Heights the u16 grid can hold, relative to the sea (`GROUND_LEVEL_M`).
const DEEPEST_M: f32 = 30.0 - GROUND_LEVEL_M;
const HIGHEST_M: f32 = 2_750.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElevationUnits {
    /// Values are metres above sea level.
    Metres,
    /// Values are 0..1 shades; the player says what they mean.
    Shades,
}

pub struct Heightmap {
    pub width: usize,
    pub height: usize,
    data: Vec<f32>,
    pub units: ElevationUnits,
    /// East-west ground size of the image, when the file says.
    pub source_width_m: Option<f32>,
    /// Seam pixels filled in while loading.
    pub repaired: usize,
    /// Open sea found in a shaded image; empty when there is none.
    ocean: Vec<bool>,
    /// The shade where land meets that sea.
    shore: Option<f32>,
    lakes: Vec<Vec<usize>>,
    splines: Vec<Spline>,
    /// GAP land-cover raster and the heightmap's place on the web-mercator grid.
    landcover: Option<(PathBuf, Geo)>,
}

#[derive(Clone, Copy, Debug)]
pub struct ImportSettings {
    pub source_width_m: f32,
    /// Middle of the playable square as a fraction of the image.
    pub center: [f32; 2],
    pub playable_m: f32,
    /// The file value (shade or metres) that becomes the waterline.
    pub sea_level: f32,
    /// Height of the highest point above the sea; `None` keeps the file's metres.
    pub peak_m: Option<f32>,
    /// Vertical exaggeration applied on top.
    pub relief: f32,
    /// Make the detected open sea water, even where it is brighter than the shore.
    pub flood_ocean: bool,
}

pub struct ImportedMap {
    pub map: MapData,
    /// Playable grid cells per side.
    pub cells: u32,
    /// Anything the import had to change, for the player.
    pub notes: Vec<String>,
}

/// Playable size in grid cells, in whole chunks.
pub fn playable_cells(playable_m: f32) -> u32 {
    let chunk_m = TERRAIN_CELL_SIZE * TERRAIN_CHUNK_CELLS as f32;
    let chunks = (playable_m.clamp(MIN_PLAYABLE_M, MAX_PLAYABLE_M) / chunk_m).round();
    chunks as u32 * TERRAIN_CHUNK_CELLS
}

fn luminance(pixels: Vec<f32>, channels: usize) -> Vec<f32> {
    match channels {
        1 => pixels,
        2 => pixels.iter().step_by(2).copied().collect(),
        _ => pixels
            .chunks_exact(channels)
            .map(|p| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2])
            .collect(),
    }
}

/// Ground width of a web-map tile export named
/// `lat_latfrac_lon_lonfrac_zoom_width_height`.
fn width_from_name(path: &Path, width: usize) -> Option<f32> {
    let parts: Vec<&str> = path.file_stem()?.to_str()?.split('_').collect();
    let number = |i: usize| parts.get(i)?.parse::<f64>().ok();
    if number(5)? != width as f64 {
        return None;
    }
    let latitude: f64 = format!("{}.{}", parts[0], parts[1]).parse().ok()?;
    let zoom = number(4)?;
    if latitude.abs() > 85.0 || !(1.0..=22.0).contains(&zoom) {
        return None;
    }
    let metres = width as f64 * 156_543.033_92 * latitude.to_radians().cos() / zoom.exp2();
    Some(metres as f32)
}

fn load_png(path: &Path) -> Result<Heightmap, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (width, height) = (reader.info().width, reader.info().height);
    check_size(width as usize, height as usize)?;
    let size = reader.output_buffer_size().ok_or("PNG is too large")?;
    let mut buffer = vec![0; size];
    let info = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
    let bytes = &buffer[..info.buffer_size()];
    let pixels: Vec<f32> = match info.bit_depth {
        png::BitDepth::Sixteen => bytes
            .chunks_exact(2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]) as f32 / u16::MAX as f32)
            .collect(),
        _ => bytes.iter().map(|&b| b as f32 / u8::MAX as f32).collect(),
    };
    let data = luminance(pixels, info.color_type.samples());
    let (width, height) = (width as usize, height as usize);
    Ok(Heightmap::new(
        width,
        height,
        data,
        ElevationUnits::Shades,
        None,
    ))
}

fn load_tiff(path: &Path) -> Result<Heightmap, String> {
    use tiff::decoder::{Decoder, DecodingResult, Limits};
    use tiff::tags::Tag;

    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = Decoder::new(std::io::BufReader::new(file))
        .map_err(|e| e.to_string())?
        .with_limits(Limits::unlimited());
    let (width, height) = decoder.dimensions().map_err(|e| e.to_string())?;
    let (width, height) = (width as usize, height as usize);
    check_size(width, height)?;
    let scale = decoder
        .get_tag_f64_vec(Tag::Unknown(33550))
        .ok()
        .filter(|s| s.len() >= 2 && s[0] > 0.0);
    let latitude = decoder
        .get_tag_f64_vec(Tag::Unknown(33922))
        .ok()
        .and_then(|tie| tie.get(4).copied());
    let nodata = decoder
        .get_tag_ascii_string(Tag::Unknown(42113))
        .ok()
        .and_then(|s| s.trim_end_matches('\0').trim().parse::<f32>().ok());

    let (pixels, units): (Vec<f32>, _) = match decoder.read_image().map_err(|e| e.to_string())? {
        DecodingResult::U8(v) => (
            v.into_iter().map(|x| x as f32 / u8::MAX as f32).collect(),
            ElevationUnits::Shades,
        ),
        DecodingResult::U16(v) => (
            v.into_iter().map(|x| x as f32 / u16::MAX as f32).collect(),
            ElevationUnits::Shades,
        ),
        DecodingResult::I16(v) => (
            v.into_iter().map(|x| x as f32).collect(),
            ElevationUnits::Metres,
        ),
        DecodingResult::I32(v) => (
            v.into_iter().map(|x| x as f32).collect(),
            ElevationUnits::Metres,
        ),
        DecodingResult::F32(v) => (v, ElevationUnits::Metres),
        DecodingResult::F64(v) => (
            v.into_iter().map(|x| x as f32).collect(),
            ElevationUnits::Metres,
        ),
        _ => return Err("unsupported TIFF sample type".to_string()),
    };
    let channels = pixels.len() / (width * height).max(1);
    if channels == 0 || pixels.len() != width * height * channels {
        return Err("unsupported TIFF layout".to_string());
    }
    // A GeoTIFF with 16-bit unsigned samples and a ground scale is real data.
    let (pixels, units) = if units == ElevationUnits::Shades && scale.is_some() && channels == 1 {
        let max = u16::MAX as f32;
        (
            pixels.into_iter().map(|v| v * max).collect(),
            ElevationUnits::Metres,
        )
    } else {
        (pixels, units)
    };
    let mut data = luminance(pixels, channels);
    if let Some(nodata) = nodata {
        data.iter_mut()
            .filter(|v| **v == nodata)
            .for_each(|v| *v = f32::NAN);
    }
    let source_width_m = scale.map(|s| {
        // Scales below a hundredth are degrees of longitude, not metres.
        let pixel = if s[0] < 0.01 {
            s[0] * METRES_PER_DEGREE * latitude.unwrap_or(0.0).to_radians().cos().abs()
        } else {
            s[0]
        };
        (pixel * width as f64) as f32
    });
    Ok(Heightmap::new(width, height, data, units, source_width_m))
}

/// SRTM tiles: a square of big-endian metres, one degree across.
fn load_hgt(path: &Path) -> Result<Heightmap, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let side = square_side(bytes.len() / 2)?;
    let data = bytes
        .chunks_exact(2)
        .map(|b| match i16::from_be_bytes([b[0], b[1]]) {
            i16::MIN => f32::NAN,
            v => v as f32,
        })
        .collect();
    // File names such as N45W122 give the latitude.
    let latitude = path
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.get(1..3))
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(45.0);
    let degree = (METRES_PER_DEGREE * latitude.to_radians().cos()) as f32;
    Ok(Heightmap::new(
        side,
        side,
        data,
        ElevationUnits::Metres,
        Some(degree),
    ))
}

/// ESRI ASCII grid.
fn load_asc(path: &Path) -> Result<Heightmap, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut tokens = text.split_ascii_whitespace().peekable();
    let mut header = std::collections::HashMap::new();
    while let Some(key) = tokens.next_if(|t| t.starts_with(|c: char| c.is_ascii_alphabetic())) {
        let value: f64 = tokens
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or("bad ASCII grid header")?;
        header.insert(key.to_ascii_lowercase(), value);
    }
    let field = |name: &str| header.get(name).copied();
    let width = field("ncols").ok_or("ASCII grid has no ncols")? as usize;
    let height = field("nrows").ok_or("ASCII grid has no nrows")? as usize;
    check_size(width, height)?;
    let nodata = field("nodata_value").map(|v| v as f32);
    let mut data = Vec::with_capacity(width * height);
    for token in tokens.take(width * height) {
        let value: f32 = token.parse().map_err(|_| "bad ASCII grid value")?;
        data.push(if Some(value) == nodata {
            f32::NAN
        } else {
            value
        });
    }
    if data.len() != width * height {
        return Err("ASCII grid is truncated".to_string());
    }
    let source_width_m = field("cellsize").map(|cell| {
        let cell = if cell < 0.01 {
            let latitude = field("yllcorner").unwrap_or(0.0);
            cell * METRES_PER_DEGREE * latitude.to_radians().cos().abs()
        } else {
            cell
        };
        (cell * width as f64) as f32
    });
    let units = ElevationUnits::Metres;
    Ok(Heightmap::new(width, height, data, units, source_width_m))
}

/// Headerless square of little-endian 16-bit shades.
fn load_r16(path: &Path) -> Result<Heightmap, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let side = square_side(bytes.len() / 2)?;
    let data = bytes
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]) as f32 / u16::MAX as f32)
        .collect();
    Ok(Heightmap::new(
        side,
        side,
        data,
        ElevationUnits::Shades,
        None,
    ))
}

fn load_picture(path: &Path) -> Result<Heightmap, String> {
    let mut reader = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    reader.no_limits();
    let picture = reader.decode().map_err(|e| e.to_string())?.into_rgb32f();
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    check_size(width, height)?;
    let data = luminance(picture.into_raw(), 3);
    // Float images may hold metres directly.
    let metres = data.iter().any(|&v| v > 1.5 || v < -0.5);
    let units = if metres {
        ElevationUnits::Metres
    } else {
        ElevationUnits::Shades
    };
    Ok(Heightmap::new(width, height, data, units, None))
}

/// Fill seams of missing data, such as black lines where tiles were stitched.
/// Only pixels at the file's floor that are narrow and walled in by a sheer
/// drop on both sides are touched; channels with sloping banks and wide low
/// ground stay. Returns the pixels it changed.
fn fill_seams(data: &mut [f32], width: usize, height: usize) -> Vec<usize> {
    /// Widest seam, in pixels.
    const REACH: isize = 4;
    let (low, high) = data
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    let floor = low + (high - low) * 0.002;
    let wall = (high - low) * 0.03;
    if wall <= 0.0 {
        return Vec::new();
    }
    // The first pixel above the floor in one direction.
    let bank = |x: usize, y: usize, dx: isize, dy: isize| {
        (1..=REACH).find_map(|step| {
            let sx = x.checked_add_signed(dx * step).filter(|&v| v < width)?;
            let sy = y.checked_add_signed(dy * step).filter(|&v| v < height)?;
            Some(data[sy * width + sx]).filter(|&v| v > floor)
        })
    };
    // Low ground filling a block wider than any seam stays, corners included.
    const SOLID: usize = REACH as usize + 1;
    let solid = |x: usize, y: usize| {
        (x.saturating_sub(SOLID - 1)..=x).any(|left| {
            (y.saturating_sub(SOLID - 1)..=y).any(|top| {
                left + SOLID <= width
                    && top + SOLID <= height
                    && (top..top + SOLID)
                        .all(|sy| (left..left + SOLID).all(|sx| data[sy * width + sx] <= floor))
            })
        })
    };
    let mut fills = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let i = y * width + x;
            if data[i] > floor || solid(x, y) {
                continue;
            }
            let fill = [(1, 0), (0, 1), (1, 1), (1, -1)]
                .iter()
                .filter_map(|&(dx, dy)| {
                    let side = bank(x, y, dx, dy)?.min(bank(x, y, -dx, -dy)?);
                    (side - data[i] >= wall).then_some(side)
                })
                .reduce(f32::min);
            if let Some(fill) = fill {
                fills.push((i, fill));
            }
        }
    }
    for &(i, value) in &fills {
        data[i] = value;
    }
    fills.into_iter().map(|(i, _)| i).collect()
}

fn check_size(width: usize, height: usize) -> Result<(), String> {
    if width < 2 || height < 2 {
        return Err("heightmap is too small".to_string());
    }
    if width.saturating_mul(height) > MAX_SOURCE_PIXELS {
        return Err("heightmap is larger than 300 megapixels; downscale it first".to_string());
    }
    Ok(())
}

fn square_side(samples: usize) -> Result<usize, String> {
    let side = (samples as f64).sqrt() as usize;
    if side * side != samples {
        return Err("raw heightmap is not square".to_string());
    }
    check_size(side, side)?;
    Ok(side)
}

/// A source image and its successively halved copies, so that coarse layers
/// average their footprint instead of picking single pixels.
struct Pyramid {
    levels: Vec<(usize, usize, Vec<f32>)>,
}

impl Pyramid {
    fn new(width: usize, height: usize, data: Vec<f32>) -> Self {
        let mut levels = vec![(width, height, data)];
        while levels.last().is_some_and(|l| l.0 > 2 && l.1 > 2) {
            let (w, h, source) = levels.last().expect("pyramid has a base");
            let (nw, nh) = (w.div_ceil(2), h.div_ceil(2));
            let mut next = Vec::with_capacity(nw * nh);
            for y in 0..nh {
                let (y0, y1) = (y * 2, (y * 2 + 1).min(h - 1));
                for x in 0..nw {
                    let (x0, x1) = (x * 2, (x * 2 + 1).min(w - 1));
                    next.push(
                        (source[y0 * w + x0]
                            + source[y0 * w + x1]
                            + source[y1 * w + x0]
                            + source[y1 * w + x1])
                            * 0.25,
                    );
                }
            }
            levels.push((nw, nh, next));
        }
        Pyramid { levels }
    }

    /// Bilinear sample at base-pixel coordinates, mirrored beyond the edges.
    fn sample(&self, level: usize, x: f64, y: f64) -> f32 {
        let mirror = |v: f64, size: usize| {
            let max = (size - 1) as f64;
            let wrapped = v.rem_euclid(2.0 * max);
            if wrapped > max {
                2.0 * max - wrapped
            } else {
                wrapped
            }
        };
        let (width, height) = (self.levels[0].0, self.levels[0].1);
        let (x, y) = (mirror(x, width), mirror(y, height));
        let (w, h, data) = &self.levels[level];
        let scale = (1u64 << level) as f64;
        // A coarse pixel sits in the middle of the pixels it averaged.
        let lx = ((x - (scale - 1.0) * 0.5) / scale).clamp(0.0, (*w - 1) as f64);
        let ly = ((y - (scale - 1.0) * 0.5) / scale).clamp(0.0, (*h - 1) as f64);
        let (ix, iy) = (lx as usize, ly as usize);
        let (tx, ty) = ((lx - ix as f64) as f32, (ly - iy as f64) as f32);
        let (jx, jy) = ((ix + 1).min(w - 1), (iy + 1).min(h - 1));
        let near = data[iy * w + ix] * (1.0 - tx) + data[iy * w + jx] * tx;
        let far = data[jy * w + ix] * (1.0 - tx) + data[jy * w + jx] * tx;
        near * (1.0 - ty) + far * ty
    }

    fn level_for(&self, pixels_per_sample: f64) -> usize {
        (pixels_per_sample.max(1.0).log2().floor() as usize).min(self.levels.len() - 1)
    }
}

impl Heightmap {
    fn new(
        width: usize,
        height: usize,
        data: Vec<f32>,
        units: ElevationUnits,
        source_width_m: Option<f32>,
    ) -> Self {
        Heightmap {
            width,
            height,
            data,
            units,
            source_width_m,
            repaired: 0,
            ocean: Vec::new(),
            shore: None,
            lakes: Vec::new(),
            splines: Vec::new(),
            landcover: None,
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let mut map = match extension.as_str() {
            "png" => load_png(path),
            "tif" | "tiff" => load_tiff(path),
            "hgt" => load_hgt(path),
            "asc" => load_asc(path),
            "r16" | "raw" => load_r16(path),
            "jpg" | "jpeg" | "bmp" | "tga" | "exr" => load_picture(path),
            _ => Err(format!(
                "unsupported file type '{extension}'; use one of {}",
                SUPPORTED_EXTENSIONS.join(", ")
            )),
        }?;
        map.landcover = landcover::find_raster(path).zip(landcover::geo_from_name(path));
        // Fill voids with the lowest real value.
        let low = map
            .data
            .iter()
            .copied()
            .filter(|v| v.is_finite() && *v > -12_000.0)
            .fold(f32::INFINITY, f32::min);
        if !low.is_finite() {
            return Err("heightmap holds no usable values".to_string());
        }
        for value in &mut map.data {
            if !value.is_finite() || *value <= -12_000.0 || *value > 12_000.0 {
                *value = low;
            }
        }
        if map.units == ElevationUnits::Shades {
            // Seam repair softens the very edges the sea must stop at.
            let original = map.data.clone();
            let seams = fill_seams(&mut map.data, map.width, map.height);
            map.repaired = seams.len();
            let mut sea = ocean::detect(&map.data, map.width, map.height);
            if sea.contains(&true) {
                // Taken before the flooding below, which covers higher shades.
                map.shore = ocean::shore_level(&map.data, map.width, map.height, &sea);
                if let Some(shore) = map.shore.filter(|_| !seams.is_empty()) {
                    ocean::flood_apron(
                        &map.data, map.width, map.height, shore, &original, &seams, &mut sea,
                    );
                }
                map.ocean = sea;
            }
            map.source_width_m = map
                .source_width_m
                .or_else(|| width_from_name(path, map.width));
        }
        // Resampling a flat DEM lake can introduce sub-millimetre float
        // differences. Keep the original elevations for all other uses.
        let flat_tolerance = if map.units == ElevationUnits::Metres {
            0.001
        } else {
            0.0
        };
        map.lakes = water::find_lakes(&map.data, map.width, map.height, &map.ocean, flat_tolerance);
        map.splines = water::load_splines(path);
        Ok(map)
    }

    pub fn has_ocean(&self) -> bool {
        !self.ocean.is_empty()
    }

    pub fn lake_count(&self) -> usize {
        self.lakes.len()
    }

    pub fn river_count(&self) -> usize {
        self.count_splines(SplineKind::River)
    }

    pub fn stream_count(&self) -> usize {
        self.count_splines(SplineKind::Stream)
    }

    fn count_splines(&self, kind: SplineKind) -> usize {
        self.splines.iter().filter(|s| s.kind == kind).count()
    }

    /// Where the shore seems to be, in file values.
    pub fn suggested_sea_level(&self) -> f32 {
        self.shore.unwrap_or(match self.units {
            ElevationUnits::Metres => 0.0,
            ElevationUnits::Shades => self.range()[0],
        })
    }

    /// Lowest and highest value (metres or shades, per `units`).
    pub fn range(&self) -> [f32; 2] {
        self.data
            .iter()
            .fold([f32::INFINITY, f32::NEG_INFINITY], |[low, high], &v| {
                [low.min(v), high.max(v)]
            })
    }

    /// A shaded RGB picture no larger than `max_side` for choosing the crop.
    pub fn preview(
        &self,
        max_side: usize,
        sea_level: f32,
        flood_ocean: bool,
    ) -> (usize, usize, Vec<u8>) {
        let step = (self.width.max(self.height) as f64 / max_side.max(2) as f64).max(1.0);
        let width = ((self.width as f64 / step) as usize).max(1);
        let height = ((self.height as f64 / step) as usize).max(1);
        let index = |x: usize, y: usize| {
            let sx = ((x as f64 * step) as usize).min(self.width - 1);
            let sy = ((y as f64 * step) as usize).min(self.height - 1);
            sy * self.width + sx
        };
        let at = |x: usize, y: usize| self.data[index(x, y)];
        let [low, high] = self.range();
        let span = (high - low).max(1e-6);
        // Mirrors the water `build` makes.
        let flood = flood_ocean && self.has_ocean();
        let flat_sea = self.data.iter().filter(|&&v| v <= sea_level).count() * 200
            > self.data.len()
            && low >= sea_level - 1e-6;
        let mut pixels = Vec::with_capacity(width * height * 3);
        for y in 0..height {
            for x in 0..width {
                let value = (at(x, y) - low) / span;
                let east = at((x + 1).min(width - 1), y) - at(x.saturating_sub(1), y);
                let south = at(x, (y + 1).min(height - 1)) - at(x, y.saturating_sub(1));
                let shade = (1.0 + (east + south) / span * 12.0).clamp(0.5, 1.4);
                let sea = if flood {
                    self.ocean[index(x, y)]
                } else {
                    at(x, y) < sea_level || (flat_sea && at(x, y) <= sea_level)
                };
                // The seabed under the flood is rebuilt, so its shading is noise.
                let shade = if sea && flood { 1.0 } else { shade };
                let color = if sea {
                    [50.0, 90.0, 150.0]
                } else if value < 0.5 {
                    let t = value * 2.0;
                    [70.0 + 90.0 * t, 130.0 + 20.0 * t, 60.0 + 20.0 * t]
                } else {
                    let t = value * 2.0 - 1.0;
                    [160.0 + 80.0 * t, 150.0 + 90.0 * t, 80.0 + 160.0 * t]
                };
                pixels.extend(color.map(|c| (c * shade).clamp(0.0, 255.0) as u8));
            }
        }
        let mut paint = |px: f64, py: f64| {
            let (x, y) = ((px / step) as usize, (py / step) as usize);
            if x < width && y < height {
                let i = (y * width + x) * 3;
                pixels[i..i + 3].copy_from_slice(&[70, 140, 215]);
            }
        };
        for &i in self.lakes.iter().flatten() {
            paint((i % self.width) as f64, (i / self.width) as f64);
        }
        for river in self.splines.iter().filter(|s| s.is_water()) {
            for pair in river.points.windows(2) {
                let [a, b] = [pair[0], pair[1]];
                let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) as f64 / step).ceil() as usize;
                for k in 0..=steps {
                    let t = k as f32 / steps.max(1) as f32;
                    paint(
                        (a[0] + (b[0] - a[0]) * t) as f64,
                        (a[1] + (b[1] - a[1]) * t) as f64,
                    );
                }
            }
        }
        (width, height, pixels)
    }

    /// Each value as metres relative to the sea, fitted to the height grid.
    fn metres(&self, settings: &ImportSettings, notes: &mut Vec<String>) -> Vec<f32> {
        let [_, high] = self.range();
        let sea_level = settings.sea_level;
        let scale = settings
            .peak_m
            .map_or(1.0, |peak| peak / (high - sea_level).max(1e-6))
            * settings.relief;
        let mut data: Vec<f32> = self.data.iter().map(|&v| (v - sea_level) * scale).collect();
        let flood = settings.flood_ocean && self.has_ocean();
        if flood {
            let pixel = settings.source_width_m / self.width as f32;
            let distance = ocean::distance_from_land(&self.ocean, self.width, self.height, 2_000);
            let land: Vec<bool> = self.ocean.iter().map(|&s| !s).collect();
            let inland = ocean::distance_from_land(&land, self.width, self.height, 128);
            for ((value, &steps), &from_sea) in data.iter_mut().zip(&distance).zip(&inland) {
                // Inland ground stays clear of the height that is drawn as beach.
                let floor = if from_sea <= 3 { 1.0 } else { 5.0 };
                if steps > 0 {
                    *value = -(2.0 + steps as f32 * pixel * 0.02).min(40.0);
                } else if *value < floor {
                    // Only the sea floods: keep low inland ground just dry, in order.
                    *value = (floor + (*value - floor) * 0.05).max(floor - 0.9);
                } else if from_sea < 128 {
                    // Slope down to the water instead of standing over it as a wall.
                    *value = value.min(1.0 + from_sea as f32 * pixel * SHORE_GRADE);
                }
            }
        }
        // Elevation models usually store open sea as exactly zero, and shaded
        // images as flat black.
        let lowest = data.iter().copied().fold(f32::INFINITY, f32::min);
        if !flood && (-1.0..=0.0).contains(&lowest) {
            let sea = data.iter().filter(|&&v| v <= 0.0).count();
            if sea * 200 > data.len() {
                data.iter_mut()
                    .filter(|v| **v <= 0.0)
                    .for_each(|v| *v = -6.0);
                notes.push("Flat sea-level areas were lowered to form open water.".to_string());
            }
        }
        let (mut bottom, mut top) = data
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| {
                (a.min(v), b.max(v))
            });
        if top > HIGHEST_M && bottom > 0.0 {
            data.iter_mut().for_each(|v| *v -= bottom);
            notes.push(format!(
                "Lowered the whole map by {bottom:.0} m to fit the height limit."
            ));
            (bottom, top) = (0.0, top - bottom);
        }
        if top > HIGHEST_M {
            let scale = HIGHEST_M / top;
            data.iter_mut()
                .filter(|v| **v > 0.0)
                .for_each(|v| *v *= scale);
            notes.push(format!(
                "Heights above sea were scaled to {:.0}% so the {top:.0} m peak fits.",
                scale * 100.0
            ));
        }
        if bottom < DEEPEST_M {
            data.iter_mut().for_each(|v| *v = v.max(DEEPEST_M));
            notes.push(format!("Depths below {:.0} m were flattened.", -DEEPEST_M));
        }
        if self.ocean.iter().any(|&is_ocean| is_ocean) {
            let adjusted = smooth_shoreline(&mut data, self.width, self.height, &self.ocean);
            if adjusted > 0 {
                notes.push(format!(
                    "Smoothed {adjusted} shoreline elevation samples while preserving steep banks."
                ));
            }
        }
        data
    }

    pub fn build(&self, settings: &ImportSettings) -> Result<ImportedMap, String> {
        if !(settings.source_width_m > 0.0 && settings.source_width_m.is_finite()) {
            return Err("source width must be positive".to_string());
        }
        if !settings.center.iter().all(|v| v.is_finite()) || !settings.playable_m.is_finite() {
            return Err("invalid crop".to_string());
        }
        let finite = [
            settings.sea_level,
            settings.relief,
            settings.peak_m.unwrap_or(1.0),
        ];
        if !finite.iter().all(|v| v.is_finite()) || settings.relief <= 0.0 {
            return Err("invalid elevation settings".to_string());
        }
        if settings.peak_m.is_some_and(|peak| peak <= 0.0) {
            return Err("the tallest peak must be positive".to_string());
        }
        if self.units == ElevationUnits::Shades && settings.peak_m.is_none() {
            return Err("a tallest peak is required for a shaded heightmap".to_string());
        }
        let mut notes = Vec::new();
        if self.repaired > 0 {
            notes.push(format!(
                "Filled {} pixels of thin black seams in the image.",
                self.repaired
            ));
        }
        let mut metres = self.metres(settings, &mut notes);
        let water = metres.iter().any(|&v| v < -0.5).then_some(GROUND_LEVEL_M);

        let cells = playable_cells(settings.playable_m);
        let playable = cells as f32 * TERRAIN_CELL_SIZE;
        let pixel = settings.source_width_m / self.width as f32;
        let center = [
            settings.center[0].clamp(0.0, 1.0) as f64 * (self.width - 1) as f64,
            settings.center[1].clamp(0.0, 1.0) as f64 * (self.height - 1) as f64,
        ];
        if playable > settings.source_width_m + 1.0 {
            notes.push("The playable area is wider than the image; its edges are mirrored.".into());
        }

        let river_ground = metres.clone();
        let mut ground = Ground {
            metres: &mut metres,
            width: self.width,
            height: self.height,
            pixel_m: pixel,
            center,
            sea_y: GROUND_LEVEL_M,
        };
        let in_world = |x: f32, z: f32| x.abs().max(z.abs()) <= WORLD_SIZE_M * 0.5;
        let roads = self
            .splines
            .iter()
            .filter_map(|spline| ground.road(spline))
            .filter(|road| road.points.iter().any(|p| in_world(p[0], p[2])))
            .collect();
        let lakes = self
            .lakes
            .iter()
            .map(|lake| ground.lake(lake))
            .filter(|lake| lake.rings[0].iter().any(|p| in_world(p[0], p[1])))
            .collect();
        let rivers = self
            .splines
            .iter()
            .filter(|spline| spline.is_water())
            .flat_map(|river| ground.river(river, &self.ocean, &river_ground))
            .filter(|river| river.points.iter().any(|p| in_world(p.x, p.z)))
            .collect();
        drop(river_ground);
        let mask = self.vegetation_mask(center, pixel, &mut notes);
        let pyramid = Pyramid::new(self.width, self.height, metres);

        let layers = LAYERS
            .iter()
            .map(|&(margin, coarsest)| {
                let half = (playable * 0.5 + margin).min(WORLD_SIZE_M * 0.5);
                let spacing = pixel
                    .max(coarsest)
                    .max(MIN_LAYER_SPACING)
                    .max(2.0 * half / MAX_LAYER_SIDE);
                let side = (2.0 * half / spacing).ceil() as u32 + 1;
                let origin = -((side - 1) as f32 * spacing) * 0.5;
                let level = pyramid.level_for((spacing / pixel) as f64);
                let mut data = Vec::with_capacity(side as usize * side as usize);
                for row in 0..side {
                    let z = origin + row as f32 * spacing;
                    let y = center[1] + (z / pixel) as f64;
                    for column in 0..side {
                        let x = origin + column as f32 * spacing;
                        let height = pyramid.sample(level, center[0] + (x / pixel) as f64, y);
                        data.push(height + GROUND_LEVEL_M);
                    }
                }
                MapLayer::from_metres([origin, origin], spacing, side, side, &data)
            })
            .collect();
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        Ok(ImportedMap {
            map: MapData {
                id,
                layers,
                sea_level: water,
                mask,
                rivers,
                lakes,
                roads,
                ..Default::default()
            },
            cells,
            notes,
        })
    }

    /// Bakes tree cover and rock over the whole drawn map, when a land-cover
    /// raster for this heightmap was found.
    fn vegetation_mask(
        &self,
        center: [f64; 2],
        pixel: f32,
        notes: &mut Vec<String>,
    ) -> Option<Raster> {
        let (raster, geo) = self.landcover.as_ref()?;
        let side = SURFACE_SIDE;
        let (width, height) = (self.width as f64, self.height as f64);
        let to_image = |x: f64, z: f64| {
            (
                (center[0] + x / f64::from(pixel)) / width,
                (center[1] + z / f64::from(pixel)) / height,
            )
        };
        match landcover::bake(raster, geo, WORLD_SIZE_M, side, to_image) {
            Ok(data) => Some(mask_from_cover(Raster {
                origin: [-WORLD_SIZE_M * 0.5; 2],
                spacing: WORLD_SIZE_M / side as f32,
                side: side as u32,
                channels: 4,
                data,
            })),
            Err(error) => {
                notes.push(format!("Land cover was skipped: {error}"));
                None
            }
        }
    }
}

/// Softens only low coastal land within five source pixels of the detected
/// ocean edge. The sea mask stays fixed; cliff faces and inland relief remain
/// at source elevation. This removes one-pixel teeth from coarse DEM shorelines.
fn smooth_shoreline(data: &mut [f32], width: usize, height: usize, ocean: &[bool]) -> usize {
    if data.len() != width * height || ocean.len() != data.len() || width < 3 || height < 3 {
        return 0;
    }
    let land: Vec<bool> = ocean.iter().map(|is_ocean| !is_ocean).collect();
    let distance_to_sea = ocean::distance_from_land(&land, width, height, 6);
    let source = data.to_vec();
    let mut adjusted = 0;
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let i = y * width + x;
            if ocean[i] || distance_to_sea[i] == 0 || distance_to_sea[i] > 5 {
                continue;
            }
            let center = source[i];
            if !(0.0..=36.0).contains(&center) {
                continue;
            }
            let mut sum = center * 2.0;
            let mut weight = 2.0;
            let mut low = center;
            let mut high = center;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let n = (y as isize + dy) as usize * width + (x as isize + dx) as usize;
                    if ocean[n] {
                        continue;
                    }
                    let value = source[n];
                    low = low.min(value);
                    high = high.max(value);
                    sum += value;
                    weight += 1.0;
                }
            }
            // Leave sharp sea cliffs intact even when their first cells are wet.
            if high - low > 32.0 || weight <= 2.0 {
                continue;
            }
            let smoothed = center * 0.35 + (sum / weight) * 0.65;
            if (smoothed - center).abs() > 0.01 {
                data[i] = smoothed.max(0.25);
                adjusted += 1;
            }
        }
    }
    adjusted
}

/// Cells per side of the baked land-cover map over the whole drawn world.
const SURFACE_SIDE: usize = 1600;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaded_heightmaps_require_an_explicit_elevation_scale() {
        let source = Heightmap::new(
            2,
            2,
            vec![0.0, 0.25, 0.5, 1.0],
            ElevationUnits::Shades,
            None,
        );
        let mut chosen = settings(1_000.0, [0.5, 0.5]);
        chosen.peak_m = None;
        assert!(matches!(source.build(&chosen), Err(message) if message.contains("tallest peak")));
        chosen.peak_m = Some(600.0);
        let metres = source.metres(&chosen, &mut Vec::new());
        assert!((metres[3] - 600.0).abs() < 1e-4);
    }

    #[test]
    fn metre_heightmaps_detect_lakes_with_interpolation_roundoff() {
        let dir = scratch("float_lake");
        let path = dir.join("lake.tif");
        let mut heights = vec![30.0_f32; 40 * 40];
        heights[0] = 0.0;
        for y in 10..30 {
            for x in 10..30 {
                heights[y * 40 + x] = 20.005 + (((x + y) % 3) as f32 - 1.0) * 0.00001;
            }
        }
        let file = std::fs::File::create(&path).unwrap();
        let mut encoder = tiff::encoder::TiffEncoder::new(file).unwrap();
        encoder
            .write_image::<tiff::encoder::colortype::Gray32Float>(40, 40, &heights)
            .unwrap();
        let source = Heightmap::load(&path).unwrap();
        assert_eq!(source.lake_count(), 1);
    }

    use crate::{Sim, Terrain, Tunables};

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("city_sim_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn seams_are_filled_but_dark_terrain_stays() {
        let (width, height) = (60, 40);
        let mut data = vec![0.5_f32; width * height];
        let mut set = |x: usize, y: usize, v: f32| data[y * width + x] = v;
        for i in 0..30 {
            // A stair-stepped one-pixel seam, with a corner.
            set(5, i, 0.0);
            set(5 + i.min(10), 29, 0.0);
            // A river with sloping banks.
            for (dx, v) in [0.03, 0.02, 0.01, 0.0, 0.01, 0.02, 0.03]
                .into_iter()
                .enumerate()
            {
                set(22 + dx, i, v);
            }
            // A wide, sheer trench.
            (40..52).for_each(|x| set(x, i, 0.0));
        }
        let before = data.clone();
        assert!(!fill_seams(&mut data, width, height).is_empty());
        for y in 0..height {
            for x in 0..width {
                let i = y * width + x;
                let seam = (x == 5 && y < 30) || (y == 29 && (5..=15).contains(&x));
                if seam {
                    assert!(data[i] > 0.4, "seam left at {x},{y}");
                } else {
                    assert_eq!(data[i], before[i], "terrain changed at {x},{y}");
                }
            }
        }
    }

    /// 101×101 shades rising eastwards.
    fn write_png(path: &Path) {
        let file = std::fs::File::create(path).unwrap();
        let mut encoder = png::Encoder::new(file, 101, 101);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Sixteen);
        let bytes: Vec<u8> = (0..101 * 101)
            .flat_map(|i| ((i % 101 * 600) as u16).to_be_bytes())
            .collect();
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&bytes)
            .unwrap();
    }

    fn settings(playable_m: f32, center: [f32; 2]) -> ImportSettings {
        ImportSettings {
            source_width_m: 10_100.0,
            center,
            playable_m,
            sea_level: 0.0,
            peak_m: Some(100.0),
            relief: 1.0,
            flood_ocean: true,
        }
    }

    #[test]
    fn flooding_the_detected_sea_keeps_low_inland_ground_dry() {
        let (width, height) = (100, 100);
        // Smooth sea brighter than the rough land, which dips below its shore.
        let data = (0..width * height)
            .map(|i| match (i % width, i / width) {
                (0..50, _) => 0.5,
                (x, y) => 0.2 + ((x + y) % 2) as f32 * 0.2,
            })
            .collect::<Vec<f32>>();
        let ocean = ocean::detect(&data, width, height);
        let source = Heightmap {
            width,
            height,
            data,
            units: ElevationUnits::Shades,
            source_width_m: None,
            repaired: 0,
            ocean,
            shore: None,
            lakes: Vec::new(),
            splines: Vec::new(),
            landcover: None,
        };
        let mut chosen = settings(2_000.0, [0.5, 0.5]);
        chosen.sea_level = 0.3;
        let metres = source.metres(&chosen, &mut Vec::new());
        assert!(metres[50 * width + 10] < -2.0, "sea is dry");
        let (low, high) = (metres[50 * width + 70], metres[50 * width + 71]);
        assert!(low > 0.0 && high > low);
        // The land at the water's edge slopes to it rather than walling it.
        let edge = metres[51 * width + 49];
        assert!(edge > 0.0 && edge <= 1.0 + 101.0 * SHORE_GRADE, "{edge}");

        chosen.flood_ocean = false;
        let metres = source.metres(&chosen, &mut Vec::new());
        assert!(metres[50 * width + 10] > 0.0 && metres[50 * width + 70] < 0.0);
    }

    #[test]
    fn width_comes_from_a_tile_export_name() {
        let path = Path::new("48_236_-124_630_13_3900_3900_16bit.png");
        let width = width_from_name(path, 3900).unwrap();
        assert!((width - 49_630.0).abs() < 100.0, "{width}");
        assert_eq!(width_from_name(Path::new("coast.png"), 3900), None);
        assert_eq!(width_from_name(path, 1024), None);
    }

    #[test]
    fn crop_follows_the_chosen_center_and_elevation_range() {
        let dir = scratch("crop");
        write_png(&dir.join("ramp.png"));
        let source = Heightmap::load(&dir.join("ramp.png")).unwrap();
        for (u, expected) in [(0.5, 50.0), (0.25, 25.0)] {
            let imported = source.build(&settings(2_000.0, [u, 0.5])).unwrap();
            let terrain = Terrain::from_map(imported.cells, 2.0, std::sync::Arc::new(imported.map));
            let middle = terrain.height_at(0.0, 0.0) - GROUND_LEVEL_M;
            assert!((middle - expected).abs() < 1.0, "{middle} vs {expected}");
            // One percent of the image is a metre of height.
            let east = terrain.height_at(1_000.0, 0.0) - GROUND_LEVEL_M;
            assert!((east - middle - 10.0).abs() < 1.0);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn imported_world_survives_saving_and_links_its_map() {
        let dir = scratch("world");
        write_png(&dir.join("ramp.png"));
        let imported = Heightmap::load(&dir.join("ramp.png"))
            .unwrap()
            .build(&settings(4_000.0, [0.5, 0.5]))
            .unwrap();
        let terrain = Terrain::from_map(imported.cells, 2.0, std::sync::Arc::new(imported.map));
        let sim = Sim::new_world(3, Tunables::default(), terrain);
        let save = dir.join("save");
        let save = save.to_str().unwrap();
        sim.save(save).unwrap();
        sim.save(save).unwrap();

        let loaded = Sim::load(save).unwrap();
        assert_eq!(loaded.terrain.cols, 2_001);
        for (x, y) in [(0, 0), (1_000, 1_000), (2_000, 333)] {
            assert_eq!(loaded.terrain.raw_at(x, y), sim.terrain.raw_at(x, y));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn map_is_80_km_across_with_at_most_40_km_playable() {
        let dir = scratch("size");
        write_png(&dir.join("ramp.png"));
        let imported = Heightmap::load(&dir.join("ramp.png"))
            .unwrap()
            .build(&settings(70_000.0, [0.5, 0.5]))
            .unwrap();
        assert_eq!(imported.cells, 20_000);
        let extent = imported.map.extent();
        let width = extent[2] - extent[0];
        assert!(
            (WORLD_SIZE_M..WORLD_SIZE_M + 200.0).contains(&width),
            "{width}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn metre_grids_report_their_size_and_keep_sea_as_water() {
        let dir = scratch("asc");
        let path = dir.join("coast.asc");
        std::fs::write(
            &path,
            "ncols 3\nnrows 3\ncellsize 1000\nNODATA_value -9999\n\
             0 0 4000\n0 0 4000\n0 -9999 4000\n",
        )
        .unwrap();
        let source = Heightmap::load(&path).unwrap();
        assert_eq!(source.units, ElevationUnits::Metres);
        assert_eq!(source.source_width_m, Some(3_000.0));

        let mut notes = Vec::new();
        let mut chosen = settings(1_000.0, [0.5, 0.5]);
        (chosen.peak_m, chosen.sea_level) = (None, source.suggested_sea_level());
        let metres = source.metres(&chosen, &mut notes);
        assert_eq!(metres[0], -6.0);
        assert!((metres[2] - HIGHEST_M).abs() < 0.1);
        assert_eq!(notes.len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
