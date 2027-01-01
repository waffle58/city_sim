//! Surface cover from the USGS GAP/LANDFIRE land-cover raster. Man-made and
//! disturbed cells are refilled from the natural cover around them, and every
//! class edge is softened, so the terrain gets smooth weights instead of blocks.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use tiff::decoder::{Decoder, DecodingResult};

/// Weights per cell: forest, open ground, bare rock, wet or sandy ground.
pub const CHANNELS: usize = 4;
pub const FOREST: usize = 0;
pub const OPEN: usize = 1;
pub const ROCK: usize = 2;
pub const WET: usize = 3;

/// The GAP raster is NAD83 Albers, 30 m cells, with this upper-left corner.
const RASTER_ORIGIN: [f64; 2] = [-2_143_170.0, 3_177_270.0];
const RASTER_CELL_M: f64 = 30.0;
/// Reach used to refill a man-made cell from its natural neighbours.
const FILL_RADIUS_M: f32 = 300.0;
/// Reach of the final softening between neighbouring classes.
const SOFTEN_RADIUS_M: f32 = 60.0;

/// Where a heightmap sits on the web-mercator grid it was exported from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geo {
    pub lat: f64,
    pub lon: f64,
    pub zoom: u32,
    /// Heightmap pixels per side.
    pub size: usize,
}

/// Reads `lat_latfrac_lon_lonfrac_zoom_width_height` from a web-map export name.
pub fn geo_from_name(path: &Path) -> Option<Geo> {
    let stem = path.file_stem()?.to_str()?;
    let parts: Vec<&str> = stem.split('_').collect();
    if parts.len() < 7 {
        return None;
    }
    let decimal = |whole: &str, frac: &str| -> Option<f64> {
        let negative = whole.starts_with('-');
        let value: f64 = format!("{}.{}", whole.trim_start_matches('-'), frac)
            .parse()
            .ok()?;
        Some(if negative { -value } else { value })
    };
    Some(Geo {
        lat: decimal(parts[0], parts[1])?,
        lon: decimal(parts[2], parts[3])?,
        zoom: parts[4].parse().ok()?,
        size: parts[5].parse().ok()?,
    })
}

/// Ground metres per heightmap pixel at the export's latitude and zoom.
pub fn metres_per_pixel(geo: &Geo) -> f64 {
    156_543.033_92 * geo.lat.to_radians().cos() / f64::from(1u32 << geo.zoom)
}

fn mercator_pixel(lat: f64, lon: f64, zoom: u32) -> [f64; 2] {
    let side = 256.0 * f64::from(1u32 << zoom);
    let x = (lon + 180.0) / 360.0 * side;
    let phi = lat.to_radians();
    let y = (1.0 - (phi.tan() + 1.0 / phi.cos()).ln() / std::f64::consts::PI) / 2.0 * side;
    [x, y]
}

/// Albers (NAD83 / GRS80) coordinates in metres, for the GAP raster.
fn albers(lat: f64, lon: f64) -> [f64; 2] {
    const A: f64 = 6_378_137.0;
    const E2: f64 = 0.006_694_380_022_90;
    let e = E2.sqrt();
    let q = |phi: f64| {
        let s = phi.sin();
        (1.0 - E2)
            * (s / (1.0 - E2 * s * s) - (1.0 / (2.0 * e)) * ((1.0 - e * s) / (1.0 + e * s)).ln())
    };
    let m = |phi: f64| phi.cos() / (1.0 - E2 * phi.sin().powi(2)).sqrt();
    let (p1, p2, p0) = (
        29.5f64.to_radians(),
        45.5f64.to_radians(),
        23.0f64.to_radians(),
    );
    let l0 = (-96.0f64).to_radians();
    let (m1, m2) = (m(p1), m(p2));
    let (q0, q1, q2) = (q(p0), q(p1), q(p2));
    let n = (m1 * m1 - m2 * m2) / (q2 - q1);
    let c = m1 * m1 + n * q1;
    let rho0 = A * (c - n * q0).sqrt() / n;
    let rho = A * (c - n * q(lat.to_radians())).sqrt() / n;
    let theta = n * (lon.to_radians() - l0);
    [rho * theta.sin(), rho0 - rho * theta.cos()]
}

/// Projected position of a point given as fractions (0..1) of the heightmap.
fn albers_at(geo: &Geo, u: f64, v: f64) -> [f64; 2] {
    let [cx, cy] = mercator_pixel(geo.lat, geo.lon, geo.zoom);
    let half = geo.size as f64 / 2.0;
    let px = cx + u * geo.size as f64 - half;
    let py = cy + v * geo.size as f64 - half;
    let side = 256.0 * f64::from(1u32 << geo.zoom);
    let lon = px / side * 360.0 - 180.0;
    let lat = (std::f64::consts::PI - 2.0 * std::f64::consts::PI * py / side)
        .sinh()
        .atan()
        .to_degrees();
    albers(lat, lon)
}

/// The natural weight channel for a GAP class, or `None` when the cell is
/// man-made, disturbed, open water or unknown and must be refilled.
pub fn natural_channel(code: i32) -> Option<usize> {
    match code {
        54 | 57 | 58 | 136..=152 | 166..=178 | 265 | 268 | 270 | 272 | 273 | 276 | 431 => {
            Some(FOREST)
        }
        182 | 184 | 266 | 269 | 306..=314 | 319..=321 | 323 | 484..=498 | 502 | 506 | 507 => {
            Some(OPEN)
        }
        380 | 529 | 531..=533 | 543 | 546 | 549 | 551 | 552 | 554 => Some(ROCK),
        274
        | 275
        | 381
        | 397
        | 398
        | 430
        | 432..=434
        | 438..=441
        | 443
        | 455..=458
        | 508
        | 510
        | 513
        | 545
        | 578
        | 579 => Some(WET),
        _ => None,
    }
}

/// Blurs one line with a box of `radius`, averaging only the cells in range.
fn blur_line(input: &[f32], radius: usize, out: &mut [f32]) {
    let n = input.len();
    let mut prefix = vec![0.0f64; n + 1];
    for (i, &v) in input.iter().enumerate() {
        prefix[i + 1] = prefix[i] + f64::from(v);
    }
    for (i, slot) in out.iter_mut().enumerate().take(n) {
        let lo = i.saturating_sub(radius);
        let hi = (i + radius + 1).min(n);
        *slot = ((prefix[hi] - prefix[lo]) / (hi - lo) as f64) as f32;
    }
}

/// Separable box blur over a `width` by `height` plane, edges included.
fn box_blur(plane: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    let mut rows = vec![0.0f32; plane.len()];
    for y in 0..height {
        let line = &plane[y * width..(y + 1) * width];
        blur_line(line, radius, &mut rows[y * width..(y + 1) * width]);
    }
    let mut column = vec![0.0f32; height];
    let mut blurred = vec![0.0f32; height];
    let mut out = vec![0.0f32; plane.len()];
    for x in 0..width {
        for y in 0..height {
            column[y] = rows[y * width + x];
        }
        blur_line(&column, radius, &mut blurred);
        for y in 0..height {
            out[y * width + x] = blurred[y];
        }
    }
    out
}

/// Turns classes (`None` = refill) into smooth, normalised weights per cell.
pub fn weights_from_classes(
    classes: &[Option<usize>],
    side: usize,
    cell_m: f32,
) -> Vec<[f32; CHANNELS]> {
    let fill_r = ((FILL_RADIUS_M / cell_m).round() as usize).max(1);
    let soften_r = ((SOFTEN_RADIUS_M / cell_m).round() as usize).max(1);
    let mut planes = vec![vec![0.0f32; side * side]; CHANNELS];
    let mut natural = vec![0.0f32; side * side];
    for (i, class) in classes.iter().enumerate() {
        if let Some(c) = class {
            planes[*c][i] = 1.0;
            natural[i] = 1.0;
        }
    }
    let mask = box_blur(&natural, side, side, fill_r);
    let filled: Vec<Vec<f32>> = planes
        .iter()
        .map(|plane| box_blur(plane, side, side, fill_r))
        .collect();
    let mut weights = vec![[0.0f32; CHANNELS]; side * side];
    for (i, class) in classes.iter().enumerate() {
        match class {
            Some(c) => weights[i][*c] = 1.0,
            None if mask[i] > 1e-3 => {
                for c in 0..CHANNELS {
                    weights[i][c] = filled[c][i] / mask[i];
                }
            }
            None => weights[i][OPEN] = 1.0,
        }
    }
    let mut soft: Vec<Vec<f32>> = (0..CHANNELS)
        .map(|c| {
            let plane: Vec<f32> = weights.iter().map(|w| w[c]).collect();
            box_blur(&plane, side, side, soften_r)
        })
        .collect();
    for i in 0..side * side {
        let total: f32 = (0..CHANNELS).map(|c| soft[c][i]).sum();
        if total > 1e-6 {
            for channel in soft.iter_mut() {
                channel[i] /= total;
            }
        }
        for (c, channel) in soft.iter().enumerate() {
            weights[i][c] = if total > 1e-6 {
                channel[i]
            } else {
                [0.0, 1.0, 0.0, 0.0][c]
            };
        }
    }
    weights
}

/// Opens the GAP raster and reads the cells inside `rows` and `cols`.
fn read_window(
    path: &Path,
    rows: std::ops::Range<usize>,
    cols: std::ops::Range<usize>,
) -> Result<Vec<i32>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = Decoder::new(BufReader::new(file)).map_err(|e| e.to_string())?;
    let (width, _) = decoder.dimensions().map_err(|e| e.to_string())?;
    let (chunk_w, chunk_h) = decoder.chunk_dimensions();
    let (chunk_w, chunk_h) = (chunk_w as usize, chunk_h as usize);
    let across = (width as usize).div_ceil(chunk_w);
    let window_w = cols.len();
    let mut out = vec![0i32; rows.len() * window_w];
    for cy in rows.start / chunk_h..=(rows.end - 1) / chunk_h {
        for cx in cols.start / chunk_w..=(cols.end - 1) / chunk_w {
            let index = (cy * across + cx) as u32;
            let (dw, dh) = decoder.chunk_data_dimensions(index);
            let values = match decoder.read_chunk(index).map_err(|e| e.to_string())? {
                DecodingResult::I16(values) => values,
                _ => return Err("land cover raster must hold 16-bit signed classes".to_string()),
            };
            for y in 0..dh as usize {
                let gy = cy * chunk_h + y;
                if !rows.contains(&gy) {
                    continue;
                }
                for x in 0..dw as usize {
                    let gx = cx * chunk_w + x;
                    if cols.contains(&gx) {
                        out[(gy - rows.start) * window_w + (gx - cols.start)] =
                            i32::from(values[y * dw as usize + x]);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Bakes the world window of `world_m` metres (centred on the origin) as
/// `side` by `side` RGBA cells, read from the GAP raster at `path`.
/// `to_image` maps world metres to heightmap fractions (0..1 across the image),
/// so the cover follows wherever the heightmap was placed. Cells outside the
/// raster are refilled from their surroundings, or left as open ground.
pub fn bake(
    path: &Path,
    geo: &Geo,
    world_m: f32,
    side: usize,
    to_image: impl Fn(f64, f64) -> (f64, f64),
) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut decoder = Decoder::new(BufReader::new(file)).map_err(|e| e.to_string())?;
    let (raster_w, raster_h) = decoder.dimensions().map_err(|e| e.to_string())?;
    drop(decoder);
    let (raster_w, raster_h) = (raster_w as i64, raster_h as i64);

    let cell = f64::from(world_m) / side as f64;
    let mut raster_cells = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let wx = -f64::from(world_m) * 0.5 + (x as f64 + 0.5) * cell;
            let wz = -f64::from(world_m) * 0.5 + (y as f64 + 0.5) * cell;
            let (u, v) = to_image(wx, wz);
            let [e, n] = albers_at(geo, u, v);
            let col = ((e - RASTER_ORIGIN[0]) / RASTER_CELL_M).floor() as i64;
            let row = ((RASTER_ORIGIN[1] - n) / RASTER_CELL_M).floor() as i64;
            let inside = (0..raster_w).contains(&col) && (0..raster_h).contains(&row);
            raster_cells.push(inside.then_some((row as usize, col as usize)));
        }
    }
    let hit: Vec<(usize, usize)> = raster_cells.iter().flatten().copied().collect();
    let Some(&(first_row, first_col)) = hit.first() else {
        return Ok([0u8, 255, 0, 0].repeat(side * side));
    };
    let (mut r0, mut r1, mut c0, mut c1) = (first_row, first_row + 1, first_col, first_col + 1);
    for &(r, c) in &hit {
        r0 = r0.min(r);
        r1 = r1.max(r + 1);
        c0 = c0.min(c);
        c1 = c1.max(c + 1);
    }
    let window = read_window(path, r0..r1, c0..c1)?;
    let width = c1 - c0;
    let classes: Vec<Option<usize>> = raster_cells
        .iter()
        .map(|cell| cell.and_then(|(r, c)| natural_channel(window[(r - r0) * width + (c - c0)])))
        .collect();
    let weights = weights_from_classes(&classes, side, cell as f32);
    Ok(weights
        .iter()
        .flat_map(|w| w.map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8))
        .collect())
}

/// Finds a GAP land-cover GeoTIFF next to a heightmap or in its
/// `WashingtonLandCover` folder.
pub fn find_raster(heightmap: &Path) -> Option<PathBuf> {
    let dir = heightmap.parent()?;
    [dir.to_path_buf(), dir.join("WashingtonLandCover")]
        .into_iter()
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flatten()
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .find(|path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let lower = name.to_ascii_lowercase();
            lower.starts_with("gap") && lower.contains("lc") && lower.ends_with(".tif")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_name_gives_the_centre_and_zoom() {
        let geo = geo_from_name(Path::new("48_236_-124_630_13_3900_3900_16bit.png")).unwrap();
        assert!((geo.lat - 48.236).abs() < 1e-9);
        assert!((geo.lon + 124.630).abs() < 1e-9);
        assert_eq!((geo.zoom, geo.size), (13, 3900));
    }

    #[test]
    fn classes_split_into_natural_channels_and_refill_cells() {
        assert_eq!(natural_channel(273), Some(FOREST));
        assert_eq!(natural_channel(310), Some(OPEN));
        assert_eq!(natural_channel(380), Some(ROCK));
        assert_eq!(natural_channel(578), Some(WET));
        assert_eq!(natural_channel(581), None, "developed land is refilled");
        assert_eq!(natural_channel(-32768), None);
    }

    #[test]
    fn projection_lands_on_the_washington_raster() {
        let [e, n] = albers(48.236, -124.630);
        assert!((e + 2_114_107.0).abs() < 2.0, "easting {e}");
        assert!((n - 3_125_057.0).abs() < 2.0, "northing {n}");
    }

    #[test]
    fn a_man_made_patch_takes_the_forest_around_it() {
        let side = 40;
        let mut classes = vec![Some(FOREST); side * side];
        for y in 15..20 {
            for x in 15..20 {
                classes[y * side + x] = None;
            }
        }
        let weights = weights_from_classes(&classes, side, 25.0);
        let centre = weights[17 * side + 17];
        assert!(centre[FOREST] > 0.95, "centre {centre:?}");
        for w in &weights {
            let total: f32 = w.iter().sum();
            assert!((total - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn class_edges_are_softened_not_stepped() {
        let side = 40;
        let classes: Vec<Option<usize>> = (0..side * side)
            .map(|i| Some(if i % side < side / 2 { FOREST } else { OPEN }))
            .collect();
        let weights = weights_from_classes(&classes, side, 25.0);
        let edge = weights[20 * side + 20][FOREST];
        assert!(edge > 0.05 && edge < 0.95, "edge weight {edge}");
    }
}
