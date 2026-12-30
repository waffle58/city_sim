//! Layered base heights of an imported world: fine data around the playable
//! square, progressively coarser data out to the horizon.

use std::io::{self, Read, Write};
use std::path::Path;

const MAGIC: &[u8; 8] = b"CSMAP\0\x01\0";
/// Refuse to allocate layers beyond this many samples when reading a file.
const MAX_LAYER_SAMPLES: u64 = 100_000_000;

#[derive(Debug)]
pub struct MapLayer {
    pub origin: [f32; 2],
    pub spacing: f32,
    pub cols: u32,
    pub rows: u32,
    /// Heights in `HEIGHT_UNIT`s, row major.
    pub data: Vec<u16>,
}

impl MapLayer {
    fn at(&self, x: i64, y: i64) -> f32 {
        let x = x.clamp(0, self.cols as i64 - 1) as usize;
        let y = y.clamp(0, self.rows as i64 - 1) as usize;
        self.data[y * self.cols as usize + x] as f32
    }

    /// Distance from a point to the nearest layer edge; negative outside.
    fn depth_inside(&self, x: f32, z: f32) -> f32 {
        let max_x = self.origin[0] + (self.cols - 1) as f32 * self.spacing;
        let max_z = self.origin[1] + (self.rows - 1) as f32 * self.spacing;
        (x - self.origin[0])
            .min(max_x - x)
            .min(z - self.origin[1])
            .min(max_z - z)
    }

    fn sample(&self, x: f32, z: f32, smooth: bool) -> f32 {
        let fx = ((x - self.origin[0]) / self.spacing).clamp(0.0, (self.cols - 1) as f32);
        let fz = ((z - self.origin[1]) / self.spacing).clamp(0.0, (self.rows - 1) as f32);
        let (ix, iz) = (fx.floor() as i64, fz.floor() as i64);
        let (tx, tz) = (fx - ix as f32, fz - iz as f32);
        if !smooth {
            let near = self.at(ix, iz) * (1.0 - tx) + self.at(ix + 1, iz) * tx;
            let far = self.at(ix, iz + 1) * (1.0 - tx) + self.at(ix + 1, iz + 1) * tx;
            return near * (1.0 - tz) + far * tz;
        }
        // Catmull-Rom: passes through the samples without faceted slopes.
        let weights = |t: f32| {
            let (t2, t3) = (t * t, t * t * t);
            [
                0.5 * (-t3 + 2.0 * t2 - t),
                0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
                0.5 * (-3.0 * t3 + 4.0 * t2 + t),
                0.5 * (t3 - t2),
            ]
        };
        let (wx, wz) = (weights(tx), weights(tz));
        let mut height = 0.0;
        for (row, weight_z) in wz.iter().enumerate() {
            for (column, weight_x) in wx.iter().enumerate() {
                height +=
                    self.at(ix + column as i64 - 1, iz + row as i64 - 1) * weight_x * weight_z;
            }
        }
        height
    }
}

#[derive(Debug)]
pub struct MapData {
    /// Identifies the content, so a save only reuses its own map file.
    pub id: u64,
    /// Finest first; the last one spans the whole rendered world.
    pub layers: Vec<MapLayer>,
    /// Water surface height in metres, when the map has ground below sea level.
    pub water_level_m: Option<f32>,
    /// Lake and river surfaces as a world-space triangle list.
    pub water_surface: Vec<[f32; 3]>,
}

impl MapData {
    /// Height in raw units at a world position.
    pub fn sample(&self, x: f32, z: f32) -> f32 {
        for (i, layer) in self.layers.iter().enumerate() {
            let depth = layer.depth_inside(x, z);
            let Some(next) = self.layers.get(i + 1) else {
                return layer.sample(x, z, i == 0);
            };
            if depth < 0.0 {
                continue;
            }
            let height = layer.sample(x, z, i == 0);
            // Ease into the coarser layer so its edge never shows as a step.
            let band = next.spacing * 4.0;
            if depth >= band {
                return height;
            }
            let coarse = next.sample(x, z, false);
            return coarse + (height - coarse) * (depth / band);
        }
        0.0
    }

    /// [min_x, min_z, max_x, max_z] of everything the map describes.
    pub fn extent(&self) -> [f32; 4] {
        let Some(layer) = self.layers.last() else {
            return [0.0; 4];
        };
        [
            layer.origin[0],
            layer.origin[1],
            layer.origin[0] + (layer.cols - 1) as f32 * layer.spacing,
            layer.origin[1] + (layer.rows - 1) as f32 * layer.spacing,
        ]
    }

    pub fn file_id(path: &Path) -> io::Result<u64> {
        let mut header = [0; 16];
        std::fs::File::open(path)?.read_exact(&mut header)?;
        if &header[..8] != MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "not a city map file",
            ));
        }
        Ok(u64::from_le_bytes(header[8..].try_into().expect("8 bytes")))
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        let mut out = io::BufWriter::new(std::fs::File::create(path)?);
        out.write_all(MAGIC)?;
        out.write_all(&self.id.to_le_bytes())?;
        out.write_all(&self.water_level_m.unwrap_or(f32::NAN).to_le_bytes())?;
        out.write_all(&(self.layers.len() as u32).to_le_bytes())?;
        for layer in &self.layers {
            for value in [layer.origin[0], layer.origin[1], layer.spacing] {
                out.write_all(&value.to_le_bytes())?;
            }
            out.write_all(&layer.cols.to_le_bytes())?;
            out.write_all(&layer.rows.to_le_bytes())?;
            let mut bytes = Vec::with_capacity(layer.cols as usize * 2);
            for row in layer.data.chunks(layer.cols as usize) {
                bytes.clear();
                bytes.extend(row.iter().flat_map(|v| v.to_le_bytes()));
                out.write_all(&bytes)?;
            }
        }
        out.write_all(&(self.water_surface.len() as u32).to_le_bytes())?;
        for value in self.water_surface.iter().flatten() {
            out.write_all(&value.to_le_bytes())?;
        }
        out.flush()
    }

    pub fn read(path: &Path) -> io::Result<Self> {
        let invalid = |message: &str| io::Error::new(io::ErrorKind::InvalidData, message);
        let id = Self::file_id(path)?;
        let mut input = io::BufReader::new(std::fs::File::open(path)?);
        input.read_exact(&mut [0; 16])?;
        let mut word = [0; 4];
        let mut next = |input: &mut io::BufReader<std::fs::File>| -> io::Result<[u8; 4]> {
            input.read_exact(&mut word)?;
            Ok(word)
        };
        let water = f32::from_le_bytes(next(&mut input)?);
        let count = u32::from_le_bytes(next(&mut input)?);
        if count == 0 || count > 8 {
            return Err(invalid("unreasonable map layer count"));
        }
        let mut layers = Vec::new();
        for _ in 0..count {
            let origin = [
                f32::from_le_bytes(next(&mut input)?),
                f32::from_le_bytes(next(&mut input)?),
            ];
            let spacing = f32::from_le_bytes(next(&mut input)?);
            let cols = u32::from_le_bytes(next(&mut input)?);
            let rows = u32::from_le_bytes(next(&mut input)?);
            let samples = cols as u64 * rows as u64;
            if cols < 2
                || rows < 2
                || samples > MAX_LAYER_SAMPLES
                || !(spacing > 0.0 && spacing.is_finite())
                || origin.iter().any(|v| !v.is_finite())
            {
                return Err(invalid("invalid map layer"));
            }
            let mut bytes = vec![0; samples as usize * 2];
            input.read_exact(&mut bytes)?;
            layers.push(MapLayer {
                origin,
                spacing,
                cols,
                rows,
                data: bytes
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .collect(),
            });
        }
        // Maps written before lakes and rivers end after the layers.
        let mut rest = Vec::new();
        input.read_to_end(&mut rest)?;
        let mut water_surface = Vec::new();
        if let Some((count, bytes)) = rest.split_first_chunk::<4>() {
            if bytes.len() as u64 != u32::from_le_bytes(*count) as u64 * 12 {
                return Err(invalid("invalid water surface"));
            }
            water_surface = bytes
                .chunks_exact(12)
                .map(|v| {
                    std::array::from_fn(|i| {
                        f32::from_le_bytes(v[i * 4..i * 4 + 4].try_into().expect("4 bytes"))
                    })
                })
                .collect();
        }
        Ok(MapData {
            id,
            layers,
            water_level_m: water.is_finite().then_some(water),
            water_surface,
        })
    }
}
