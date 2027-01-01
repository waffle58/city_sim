//! The `.csmap` world file: layered base heights, imagery, vegetation masks and
//! the rivers, lakes and roads drawn on them. The format is described in
//! `docs/ARCHITECTURE.md`; version 1 files are converted while reading.

use std::io::{self, Read, Write};
use std::path::Path;

use crate::HEIGHT_UNIT;

const MAGIC_V1: &[u8; 8] = b"CSMAP\0\x01\0";
const MAGIC_V2: &[u8; 8] = b"CSMAP\0\x02\0";
/// Refuse to allocate layers beyond this many samples when reading a file.
const MAX_LAYER_SAMPLES: u64 = 100_000_000;
const MAX_RASTER_SIDE: u32 = 8192;
const MAX_HEIGHT_LAYERS: usize = 8;
/// Stand height given to fully forested ground when a source has only cover.
const DEFAULT_STAND_HEIGHT_M: f32 = 28.0;
/// Metres per step of the mask's stand-height channel.
pub const STAND_HEIGHT_STEP_M: f32 = 0.25;

#[derive(Debug, Clone)]
pub struct MapLayer {
    pub origin: [f32; 2],
    pub spacing: f32,
    pub cols: u32,
    pub rows: u32,
    /// World y = offset + value * scale.
    pub offset: f32,
    pub scale: f32,
    /// Row major.
    pub data: Vec<u16>,
}

impl MapLayer {
    /// Stores heights in metres with the finest step the value range allows.
    pub fn from_metres(
        origin: [f32; 2],
        spacing: f32,
        cols: u32,
        rows: u32,
        heights: &[f32],
    ) -> Self {
        let (low, high) = heights
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| {
                (a.min(v), b.max(v))
            });
        let scale = ((high - low) / u16::MAX as f32).max(0.001);
        MapLayer {
            origin,
            spacing,
            cols,
            rows,
            offset: low,
            scale,
            data: heights
                .iter()
                .map(|v| ((v - low) / scale).round() as u16)
                .collect(),
        }
    }
}

/// A square picture over the world; `data` holds `channels` bytes per pixel.
#[derive(Debug, Clone)]
pub struct Raster {
    /// World x and z of the first pixel's corner.
    pub origin: [f32; 2],
    pub spacing: f32,
    pub side: u32,
    pub channels: u32,
    pub data: Vec<u8>,
}

impl Raster {
    /// Bilinear value (0..255) of every channel at a world position.
    pub fn sample(&self, x: f32, z: f32) -> [f32; 4] {
        let last = (self.side - 1) as f32;
        let fx = ((x - self.origin[0]) / self.spacing - 0.5).clamp(0.0, last);
        let fz = ((z - self.origin[1]) / self.spacing - 0.5).clamp(0.0, last);
        let (x0, z0) = (fx as usize, fz as usize);
        let (tx, tz) = (fx - x0 as f32, fz - z0 as f32);
        let side = self.side as usize;
        let (x1, z1) = ((x0 + 1).min(side - 1), (z0 + 1).min(side - 1));
        let channels = self.channels as usize;
        let mut out = [0.0; 4];
        for (pixel, weight) in [
            (z0 * side + x0, (1.0 - tx) * (1.0 - tz)),
            (z0 * side + x1, tx * (1.0 - tz)),
            (z1 * side + x0, (1.0 - tx) * tz),
            (z1 * side + x1, tx * tz),
        ] {
            let at = pixel * channels;
            for (value, &byte) in out.iter_mut().zip(&self.data[at..at + channels]) {
                *value += byte as f32 * weight;
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RiverPoint {
    pub x: f32,
    pub z: f32,
    pub surface_y: f32,
    pub width: f32,
    pub depth: f32,
    pub speed: f32,
}

#[derive(Debug, Clone)]
pub struct MapRiver {
    pub name: String,
    pub is_stream: bool,
    /// Ordered downstream.
    pub points: Vec<RiverPoint>,
}

#[derive(Debug, Clone)]
pub struct MapLake {
    pub name: String,
    pub surface_y: f32,
    pub max_depth: f32,
    /// The shore, then any islands.
    pub rings: Vec<Vec<[f32; 2]>>,
}

impl MapLake {
    /// True when a point lies on the lake's water.
    pub fn contains(&self, x: f32, z: f32) -> bool {
        // Even-odd over all rings, so islands count as land.
        let mut inside = false;
        for ring in &self.rings {
            for (i, a) in ring.iter().enumerate() {
                let b = &ring[(i + 1) % ring.len()];
                if (a[1] > z) != (b[1] > z) && x < a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1])
                {
                    inside = !inside;
                }
            }
        }
        inside
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum RoadClass {
    Trunk,
    Secondary,
    Tertiary,
    Unclassified,
    Residential,
    Service,
    Track,
    Rail,
}

impl RoadClass {
    const ALL: [Self; 8] = [
        Self::Trunk,
        Self::Secondary,
        Self::Tertiary,
        Self::Unclassified,
        Self::Residential,
        Self::Service,
        Self::Track,
        Self::Rail,
    ];

    pub fn is_paved(self) -> bool {
        self < Self::Track
    }
}

#[derive(Debug, Clone)]
pub struct MapRoad {
    pub name: String,
    pub class: RoadClass,
    pub is_bridge: bool,
    pub width: f32,
    pub points: Vec<[f32; 3]>,
}

impl MapRoad {
    /// A highway or state route: the only map roads a new city gets as its own.
    pub fn is_highway(&self) -> bool {
        self.class == RoadClass::Trunk
            || ["State Highway ", "State Route "]
                .iter()
                .any(|prefix| self.name.starts_with(prefix))
    }
}

#[derive(Debug, Default)]
pub struct MapData {
    /// Identifies the content, so a save only reuses its own map file.
    pub id: u64,
    /// Finest first; the last one spans the whole rendered world.
    pub layers: Vec<MapLayer>,
    /// World y of the sea, when the map has one.
    pub sea_level: Option<f32>,
    /// Ground colour (RGB) and its coarser surroundings.
    pub color: Option<Raster>,
    pub color_far: Option<Raster>,
    /// RGBA: tree cover, stand height, bare rock, beach.
    pub mask: Option<Raster>,
    pub rivers: Vec<MapRiver>,
    pub lakes: Vec<MapLake>,
    pub roads: Vec<MapRoad>,
    /// Lake and river surfaces of a version 1 map, as a triangle list.
    pub legacy_water: Vec<[f32; 3]>,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Reads little-endian values out of one section.
struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn bytes(&mut self, count: usize) -> io::Result<&'a [u8]> {
        if count > self.0.len() {
            return Err(invalid("map section ends early"));
        }
        let (head, tail) = self.0.split_at(count);
        self.0 = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        Ok(self.bytes(N)?.try_into().expect("length was checked"))
    }

    fn u8(&mut self) -> io::Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn f32(&mut self) -> io::Result<f32> {
        let value = f32::from_le_bytes(self.array()?);
        if value.is_finite() {
            Ok(value)
        } else {
            Err(invalid("map section holds a value that is not finite"))
        }
    }

    fn floats<const N: usize>(&mut self) -> io::Result<[f32; N]> {
        let mut out = [0.0; N];
        for value in &mut out {
            *value = self.f32()?;
        }
        Ok(out)
    }

    fn string(&mut self) -> io::Result<String> {
        let length = u16::from_le_bytes(self.array()?) as usize;
        Ok(String::from_utf8_lossy(self.bytes(length)?).into_owned())
    }

    /// A count of items taking at least `size` bytes each.
    fn count(&mut self, size: usize) -> io::Result<usize> {
        let count = self.u32()? as usize;
        if count.saturating_mul(size) > self.0.len() {
            return Err(invalid("map section count is too large"));
        }
        Ok(count)
    }
}

fn read_layer(c: &mut Cursor, scaled: bool) -> io::Result<MapLayer> {
    let [x, z, spacing] = c.floats()?;
    let (cols, rows) = (c.u32()?, c.u32()?);
    let [offset, scale] = if scaled {
        c.floats()?
    } else {
        [0.0, HEIGHT_UNIT]
    };
    let samples = cols as u64 * rows as u64;
    if cols < 2 || rows < 2 || samples > MAX_LAYER_SAMPLES || spacing <= 0.0 || scale <= 0.0 {
        return Err(invalid("invalid map layer"));
    }
    Ok(MapLayer {
        origin: [x, z],
        spacing,
        cols,
        rows,
        offset,
        scale,
        data: c
            .bytes(samples as usize * 2)?
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect(),
    })
}

fn read_raster(c: &mut Cursor, channels: u32) -> io::Result<Raster> {
    let [x, z, spacing] = c.floats()?;
    let side = c.u32()?;
    if side == 0 || side > MAX_RASTER_SIDE || spacing <= 0.0 {
        return Err(invalid("invalid map raster"));
    }
    Ok(Raster {
        origin: [x, z],
        spacing,
        side,
        channels,
        data: c.bytes((side * side * channels) as usize)?.to_vec(),
    })
}

fn read_rivers(c: &mut Cursor) -> io::Result<Vec<MapRiver>> {
    (0..c.count(7)?)
        .map(|_| {
            Ok(MapRiver {
                name: c.string()?,
                is_stream: c.u8()? == 1,
                points: (0..c.count(24)?)
                    .map(|_| {
                        let [x, z, surface_y, width, depth, speed] = c.floats()?;
                        Ok(RiverPoint {
                            x,
                            z,
                            surface_y,
                            width,
                            depth,
                            speed,
                        })
                    })
                    .collect::<io::Result<_>>()?,
            })
        })
        .collect()
}

fn read_lakes(c: &mut Cursor) -> io::Result<Vec<MapLake>> {
    (0..c.count(14)?)
        .map(|_| {
            let name = c.string()?;
            let [surface_y, max_depth] = c.floats()?;
            let rings = (0..c.count(4)?)
                .map(|_| (0..c.count(8)?).map(|_| c.floats()).collect())
                .collect::<io::Result<_>>()?;
            Ok(MapLake {
                name,
                surface_y,
                max_depth,
                rings,
            })
        })
        .collect()
}

fn read_roads(c: &mut Cursor) -> io::Result<Vec<MapRoad>> {
    (0..c.count(12)?)
        .map(|_| {
            let name = c.string()?;
            let class = *RoadClass::ALL
                .get(c.u8()? as usize)
                .ok_or_else(|| invalid("unknown road class"))?;
            Ok(MapRoad {
                name,
                class,
                is_bridge: c.u8()? != 0,
                width: c.f32()?,
                points: (0..c.count(12)?)
                    .map(|_| c.floats())
                    .collect::<io::Result<_>>()?,
            })
        })
        .collect()
}

fn read_triangles(c: &mut Cursor) -> io::Result<Vec<[f32; 3]>> {
    (0..c.count(12)?).map(|_| c.floats()).collect()
}

/// Appends little-endian values to a section being written.
#[derive(Default)]
struct Section(Vec<u8>);

impl Section {
    fn u32(&mut self, value: usize) -> &mut Self {
        self.0.extend((value as u32).to_le_bytes());
        self
    }

    fn floats(&mut self, values: &[f32]) -> &mut Self {
        self.0.extend(values.iter().flat_map(|v| v.to_le_bytes()));
        self
    }

    fn string(&mut self, value: &str) -> &mut Self {
        let mut length = value.len().min(u16::MAX as usize);
        while !value.is_char_boundary(length) {
            length -= 1;
        }
        self.0.extend((length as u16).to_le_bytes());
        self.0.extend(&value.as_bytes()[..length]);
        self
    }

    fn write(self, out: &mut impl Write, tag: &[u8]) -> io::Result<()> {
        out.write_all(tag)?;
        out.write_all(&0u32.to_le_bytes())?;
        out.write_all(&(self.0.len() as u64).to_le_bytes())?;
        out.write_all(&self.0)
    }
}

impl MapData {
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
        if &header[..8] != MAGIC_V1 && &header[..8] != MAGIC_V2 {
            return Err(invalid("not a city map file"));
        }
        Ok(u64::from_le_bytes(header[8..].try_into().expect("8 bytes")))
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        let mut sections: Vec<([u8; 4], Section)> = Vec::new();
        for (i, layer) in self.layers.iter().enumerate() {
            let mut section = Section::default();
            section
                .floats(&[layer.origin[0], layer.origin[1], layer.spacing])
                .u32(layer.cols as usize)
                .u32(layer.rows as usize)
                .floats(&[layer.offset, layer.scale]);
            section
                .0
                .extend(layer.data.iter().flat_map(|v| v.to_le_bytes()));
            sections.push(([b'H', b'G', b'T', b'0' + i as u8], section));
        }
        for (tag, raster) in [
            (b"COLR", &self.color),
            (b"COL1", &self.color_far),
            (b"MASK", &self.mask),
        ] {
            if let Some(raster) = raster {
                let mut section = Section::default();
                section
                    .floats(&[raster.origin[0], raster.origin[1], raster.spacing])
                    .u32(raster.side as usize);
                section.0.extend(&raster.data);
                sections.push((*tag, section));
            }
        }
        if !self.rivers.is_empty() {
            let mut section = Section::default();
            section.u32(self.rivers.len());
            for river in &self.rivers {
                section.string(&river.name);
                section.0.push(river.is_stream as u8);
                section.u32(river.points.len());
                for p in &river.points {
                    section.floats(&[p.x, p.z, p.surface_y, p.width, p.depth, p.speed]);
                }
            }
            sections.push((*b"RIVR", section));
        }
        if !self.lakes.is_empty() {
            let mut section = Section::default();
            section.u32(self.lakes.len());
            for lake in &self.lakes {
                section
                    .string(&lake.name)
                    .floats(&[lake.surface_y, lake.max_depth])
                    .u32(lake.rings.len());
                for ring in &lake.rings {
                    section.u32(ring.len()).floats(ring.as_flattened());
                }
            }
            sections.push((*b"LAKE", section));
        }
        if !self.roads.is_empty() {
            let mut section = Section::default();
            section.u32(self.roads.len());
            for road in &self.roads {
                section.string(&road.name);
                section.0.extend([road.class as u8, road.is_bridge as u8]);
                section
                    .floats(&[road.width])
                    .u32(road.points.len())
                    .floats(road.points.as_flattened());
            }
            sections.push((*b"ROAD", section));
        }
        if !self.legacy_water.is_empty() {
            let mut section = Section::default();
            section
                .u32(self.legacy_water.len())
                .floats(self.legacy_water.as_flattened());
            sections.push((*b"WTRI", section));
        }

        let mut out = io::BufWriter::new(std::fs::File::create(path)?);
        out.write_all(MAGIC_V2)?;
        out.write_all(&self.id.to_le_bytes())?;
        out.write_all(&self.sea_level.unwrap_or(f32::NAN).to_le_bytes())?;
        out.write_all(&(sections.len() as u32).to_le_bytes())?;
        for (tag, section) in sections {
            section.write(&mut out, &tag)?;
        }
        out.flush()?;
        out.get_ref().sync_all()
    }

    pub fn read(path: &Path) -> io::Result<Self> {
        let mut file = std::fs::File::open(path)?;
        let mut header = [0; 24];
        file.read_exact(&mut header)?;
        let id = Self::file_id(path)?;
        let mut c = Cursor(&header[16..]);
        let sea = f32::from_le_bytes(c.array()?);
        let count = c.u32()?;
        let map = MapData {
            id,
            sea_level: sea.is_finite().then_some(sea),
            ..Default::default()
        };
        if &header[..8] == MAGIC_V1 {
            let mut body = Vec::new();
            file.read_to_end(&mut body)?;
            return Self::read_v1(map, count as usize, &body);
        }
        Self::read_v2(map, count, file)
    }

    fn read_v2(mut map: MapData, sections: u32, mut file: std::fs::File) -> io::Result<Self> {
        let mut left = file.metadata()?.len().saturating_sub(24);
        let mut layers: Vec<(u8, MapLayer)> = Vec::new();
        for _ in 0..sections {
            let mut head = [0; 16];
            file.read_exact(&mut head)?;
            let length = u64::from_le_bytes(head[8..].try_into().expect("8 bytes"));
            left = left
                .checked_sub(16)
                .filter(|&rest| length <= rest)
                .ok_or_else(|| invalid("map section is longer than the file"))?
                - length;
            let mut payload = vec![0; length as usize];
            file.read_exact(&mut payload)?;
            let c = &mut Cursor(&payload);
            match &head[..4] {
                [b'H', b'G', b'T', index @ b'0'..=b'9'] => {
                    layers.push((*index, read_layer(c, true)?))
                }
                b"COLR" => map.color = Some(read_raster(c, 3)?),
                b"COL1" => map.color_far = Some(read_raster(c, 3)?),
                b"MASK" => map.mask = Some(read_raster(c, 4)?),
                b"RIVR" => map.rivers = read_rivers(c)?,
                b"LAKE" => map.lakes = read_lakes(c)?,
                b"ROAD" => map.roads = read_roads(c)?,
                b"WTRI" => map.legacy_water = read_triangles(c)?,
                _ => {}
            }
        }
        layers.sort_by_key(|(index, _)| *index);
        map.layers = layers.into_iter().map(|(_, layer)| layer).collect();
        if map.layers.is_empty() {
            return Err(invalid("map has no heights"));
        }
        Ok(map)
    }

    fn read_v1(mut map: MapData, layers: usize, body: &[u8]) -> io::Result<Self> {
        if layers == 0 || layers > MAX_HEIGHT_LAYERS {
            return Err(invalid("unreasonable map layer count"));
        }
        let c = &mut Cursor(body);
        for _ in 0..layers {
            map.layers.push(read_layer(c, false)?);
        }
        // Water and cover are optional: the oldest files end after the layers.
        if !c.0.is_empty() {
            map.legacy_water = read_triangles(c)?;
        }
        if !c.0.is_empty() {
            map.mask = Some(mask_from_cover(read_raster(c, 4)?));
        }
        Ok(map)
    }
}

/// Turns land-cover weights (forest, open, rock, wet) into the vegetation mask.
pub(crate) fn mask_from_cover(mut cover: Raster) -> Raster {
    for pixel in cover.data.chunks_exact_mut(4) {
        let stand = pixel[0] as f32 / 255.0 * DEFAULT_STAND_HEIGHT_M / STAND_HEIGHT_STEP_M;
        (pixel[1], pixel[2], pixel[3]) = (stand as u8, pixel[2], 0);
    }
    cover
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("city_sim_{}_{name}.csmap", std::process::id()))
    }

    fn sample_map() -> MapData {
        let heights: Vec<f32> = (0..25).map(|i| 480.0 + i as f32 * 3.0).collect();
        MapData {
            id: 77,
            layers: vec![MapLayer::from_metres([-8.0, -8.0], 4.0, 5, 5, &heights)],
            sea_level: Some(500.0),
            color: Some(Raster {
                origin: [-8.0, -8.0],
                spacing: 8.0,
                side: 2,
                channels: 3,
                data: (0..12).collect(),
            }),
            color_far: None,
            mask: Some(Raster {
                origin: [-8.0, -8.0],
                spacing: 8.0,
                side: 2,
                channels: 4,
                data: (0..16).collect(),
            }),
            rivers: vec![MapRiver {
                name: "Sooes River".into(),
                is_stream: false,
                points: vec![
                    RiverPoint {
                        x: 0.0,
                        z: 1.0,
                        surface_y: 510.0,
                        width: 12.0,
                        depth: 2.0,
                        speed: 1.5,
                    };
                    2
                ],
            }],
            lakes: vec![MapLake {
                name: "Lake".into(),
                surface_y: 505.0,
                max_depth: 6.0,
                rings: vec![vec![[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]], vec![[1.0, 1.0]]],
            }],
            roads: vec![MapRoad {
                name: "Café Road".into(),
                class: RoadClass::Tertiary,
                is_bridge: true,
                width: 7.0,
                points: vec![[0.0, 501.0, 0.0], [5.0, 502.0, 0.0]],
            }],
            legacy_water: vec![[1.0, 2.0, 3.0]; 3],
        }
    }

    #[test]
    fn version_2_files_round_trip() {
        let map = sample_map();
        let path = scratch("v2");
        map.write(&path).unwrap();
        let read = MapData::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read.id, 77);
        assert_eq!(read.sea_level, Some(500.0));
        assert_eq!(read.layers[0].data, map.layers[0].data);
        assert_eq!(read.layers[0].scale, map.layers[0].scale);
        assert_eq!(read.color.unwrap().data, map.color.unwrap().data);
        assert!(read.color_far.is_none());
        assert_eq!(read.mask.unwrap().data, map.mask.unwrap().data);
        assert_eq!(read.rivers[0].points, map.rivers[0].points);
        assert_eq!(read.lakes[0].rings, map.lakes[0].rings);
        assert_eq!(read.roads[0].name, "Café Road");
        assert_eq!(read.roads[0].class, RoadClass::Tertiary);
        assert_eq!(read.roads[0].points, map.roads[0].points);
        assert_eq!(read.legacy_water.len(), 3);
    }

    #[test]
    fn unknown_sections_are_skipped_and_truncation_is_an_error() {
        let path = scratch("odd");
        sample_map().write(&path).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        let count = u32::from_le_bytes(bytes[20..24].try_into().unwrap());
        bytes[20..24].copy_from_slice(&(count + 1).to_le_bytes());
        bytes.extend(b"XTRA");
        bytes.extend(0u32.to_le_bytes());
        bytes.extend(3u64.to_le_bytes());
        bytes.extend([1, 2, 3]);
        std::fs::write(&path, &bytes).unwrap();
        assert!(MapData::read(&path).is_ok());
        std::fs::write(&path, &bytes[..bytes.len() - 2]).unwrap();
        assert!(MapData::read(&path).is_err());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn version_1_files_still_load() {
        let mut bytes = MAGIC_V1.to_vec();
        bytes.extend(5u64.to_le_bytes());
        bytes.extend(499.5f32.to_le_bytes());
        bytes.extend(1u32.to_le_bytes());
        for value in [0.0f32, 0.0, 10.0] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(2u32.to_le_bytes());
        bytes.extend(2u32.to_le_bytes());
        for value in [10_000u16, 10_020, 10_040, 10_060] {
            bytes.extend(value.to_le_bytes());
        }
        let path = scratch("v1");
        std::fs::write(&path, &bytes).unwrap();
        let bare = MapData::read(&path).unwrap();
        assert_eq!(bare.layers[0].data[3], 10_060);
        assert_eq!(bare.layers[0].scale, HEIGHT_UNIT);

        bytes.extend(0u32.to_le_bytes());
        for value in [0.0f32, 0.0, 10.0] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(1u32.to_le_bytes());
        bytes.extend([255, 0, 9, 40]);
        std::fs::write(&path, &bytes).unwrap();
        let full = MapData::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(full.mask.unwrap().data, [255, 112, 9, 0]);
    }
}
