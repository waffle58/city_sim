//! Prepare the public-domain USGS 3DEP n49w125 tile for the Cape preset.
//!
//! Run: `cargo run -p sim --example prepare_cape_dem --release -- <usgs.tif> <mapssources> <new-output-directory>`
//! The output directory must not already exist. It receives the resampled
//! float TIFF and copies of the supplied spline and land-cover inputs; the
//! originals are never modified. Pass the resulting TIFF to `bake_preset`.
//!
//! The target grid is the supplied 3900-square web-map export. Its exact
//! centre was recovered from the matching GPS coordinates and pixel positions
//! in the supplied GeoJSON/CSV, rather than the rounded filename.

use std::collections::VecDeque;
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::Path;

use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::encoder::{colortype::Gray32Float, TiffEncoder};
use tiff::tags::Tag;

const SIZE: usize = 3900;
const ZOOM: u32 = 13;
const CENTER_PIXEL: [f64; 2] = [322_556.0, 726_944.0];
const CENTER_LATITUDE: f64 = 48.235_650_294;
const OUTPUT_STEM: &str = "48_235650294_-124_629592901_13_3900_3900";
const INPUT_STEM: &str = "48_236_-124_630_13_3900_3900";

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn location(pixel_x: f64, pixel_y: f64) -> [f64; 2] {
    let side = (256_u32 << ZOOM) as f64;
    let x = CENTER_PIXEL[0] + pixel_x - SIZE as f64 / 2.0;
    let y = CENTER_PIXEL[1] + pixel_y - SIZE as f64 / 2.0;
    let lon = x / side * 360.0 - 180.0;
    let lat = (std::f64::consts::PI - 2.0 * std::f64::consts::PI * y / side)
        .sinh()
        .atan()
        .to_degrees();
    [lon, lat]
}

fn sample(
    data: &[f32],
    width: usize,
    height: usize,
    x: f64,
    y: f64,
    nodata: f32,
) -> Result<f32, io::Error> {
    if !x.is_finite()
        || !y.is_finite()
        || x < 0.0
        || y < 0.0
        || x >= (width - 1) as f64
        || y >= (height - 1) as f64
    {
        return Err(invalid("USGS tile does not cover the target map"));
    }
    let (ix, iy) = (x.floor() as usize, y.floor() as usize);
    let values = [
        data[iy * width + ix],
        data[iy * width + ix + 1],
        data[(iy + 1) * width + ix],
        data[(iy + 1) * width + ix + 1],
    ];
    if values
        .iter()
        .any(|v| !v.is_finite() || *v == nodata || *v <= -12_000.0)
    {
        return Err(invalid("USGS tile contains missing data in the target map"));
    }
    let (fx, fy) = (x - ix as f64, y - iy as f64);
    let top = f64::from(values[0]) * (1.0 - fx) + f64::from(values[1]) * fx;
    let bottom = f64::from(values[2]) * (1.0 - fx) + f64::from(values[3]) * fx;
    Ok((top * (1.0 - fy) + bottom * fy) as f32)
}

fn lower_edge_ocean(data: &mut [f32], width: usize, height: usize) -> usize {
    let mut seen = vec![false; data.len()];
    let mut queue = VecDeque::new();
    for y in 0..height {
        for x in 0..width {
            if x != 0 && y != 0 && x + 1 != width && y + 1 != height {
                continue;
            }
            let i = y * width + x;
            if data[i] <= 0.01 && !seen[i] {
                seen[i] = true;
                queue.push_back(i);
            }
        }
    }
    let mut count = 0;
    while let Some(i) = queue.pop_front() {
        count += 1;
        data[i] = -6.0;
        let (x, y) = (i % width, i / width);
        for nz in y.saturating_sub(1)..=(y + 1).min(height - 1) {
            for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                let n = nz * width + nx;
                if !seen[n] && data[n] <= 0.01 {
                    seen[n] = true;
                    queue.push_back(n);
                }
            }
        }
    }
    count
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() != 4 {
        return Err(
            "usage: prepare_cape_dem <usgs.tif> <mapssources> <new-output-directory>".into(),
        );
    }
    let source = Path::new(&args[1]);
    let map_sources = Path::new(&args[2]);
    let output = Path::new(&args[3]);
    let splines = map_sources.join(format!("{INPUT_STEM}_splines.csv"));
    let cover = map_sources
        .join("WashingtonLandCover")
        .join("gaplf2011lc_v30_wa.tif");
    if !source.is_file() || !splines.is_file() || !cover.is_file() {
        return Err(
            "USGS tile, supplied spline CSV, or Washington land-cover raster is missing".into(),
        );
    }
    if output.exists() {
        return Err("output directory already exists; choose a new directory".into());
    }

    let mut decoder =
        Decoder::new(BufReader::new(File::open(source)?))?.with_limits(Limits::unlimited());
    let (width, height) = decoder.dimensions()?;
    let scale = decoder.get_tag_f64_vec(Tag::Unknown(33550))?;
    let tie = decoder.get_tag_f64_vec(Tag::Unknown(33922))?;
    let keys = decoder.get_tag_u16_vec(Tag::Unknown(34735))?;
    if width < 2
        || height < 2
        || scale.len() < 2
        || tie.len() < 6
        || !scale[0].is_finite()
        || !scale[1].is_finite()
        || scale[0] <= 0.0
        || scale[1] <= 0.0
        || tie[..3] != [0.0, 0.0, 0.0]
        || !keys.chunks_exact(4).any(|k| k == [2048, 0, 1, 4269])
        || !keys.chunks_exact(4).any(|k| k == [1025, 0, 1, 1])
    {
        return Err(invalid("expected a north-up NAD83 pixel-is-area USGS elevation tile").into());
    }
    let nodata = decoder
        .get_tag_ascii_string(Tag::Unknown(42113))?
        .trim_end_matches('\0')
        .trim()
        .parse::<f32>()?;
    let source_data = match decoder.read_image()? {
        DecodingResult::F32(data) if data.len() == width as usize * height as usize => data,
        _ => return Err(invalid("expected a single-channel float32 USGS elevation tile").into()),
    };

    let mut result = Vec::with_capacity(SIZE * SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let [lon, lat] = location(x as f64, y as f64);
            let px = (lon - tie[3]) / scale[0] - 0.5;
            let py = (tie[4] - lat) / scale[1] - 0.5;
            result.push(sample(
                &source_data,
                width as usize,
                height as usize,
                px,
                py,
                nodata,
            )?);
        }
    }
    let sea_pixels = lower_edge_ocean(&mut result, SIZE, SIZE);
    if sea_pixels == 0 {
        return Err(invalid("no edge-connected sea was found in the USGS tile").into());
    }
    fs::create_dir(output)?;
    let target = output.join(format!("{OUTPUT_STEM}_16bit.tif"));
    let pixel_m = 156_543.033_92 * CENTER_LATITUDE.to_radians().cos() / f64::from(1_u32 << ZOOM);
    let mut encoder = TiffEncoder::new(File::create(&target)?)?;
    let mut image = encoder.new_image::<Gray32Float>(SIZE as u32, SIZE as u32)?;
    image
        .encoder()
        .write_tag(Tag::Unknown(33550), &[pixel_m, pixel_m, 0.0][..])?;
    image.write_data(&result)?;
    fs::copy(splines, output.join(format!("{OUTPUT_STEM}_splines.csv")))?;
    fs::copy(cover, output.join("gaplf2011lc_v30_wa.tif"))?;
    println!("wrote {} ({sea_pixels} sea pixels)", target.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spline_pixel_maps_to_its_supplied_gps_coordinate() {
        let [lon, lat] = location(1718.64, 982.36);
        assert!((lon - -124.669_307_7).abs() < 0.000_002);
        assert!((lat - 48.346_168_8).abs() < 0.000_002);
    }

    #[test]
    fn sampling_interpolates_and_rejects_missing_data() {
        let data = [1.0, 3.0, 5.0, 7.0];
        assert!((sample(&data, 2, 2, 0.5, 0.5, -999.0).unwrap() - 4.0).abs() < 1e-6);
        assert!(sample(&data, 2, 2, 2.0, 0.0, -999.0).is_err());
        assert!(sample(&data, 2, 2, 0.5, 0.5, 7.0).is_err());
    }

    #[test]
    fn ocean_flood_preserves_disconnected_inland_water() {
        let mut data = vec![4.0; 25];
        data[0] = 0.0;
        data[6] = 0.0;
        data[18] = 0.0;
        assert_eq!(lower_edge_ocean(&mut data, 5, 5), 2);
        assert_eq!(data[0], -6.0);
        assert_eq!(data[6], -6.0);
        assert_eq!(data[18], 0.0);
    }
}
