//! Where water goes and how much of it: the same numbers the water is drawn
//! with, for dams, sewage and anything else that needs them. Nothing moves yet.

use std::collections::HashMap;

use crate::mapdata::{MapData, MapLake, MapRiver, RiverPoint};
use crate::terrain::Terrain;

const CELL_M: f32 = 64.0;
/// A river bed is rounded, so it carries less than width * depth * speed.
const SECTION_FILL: f32 = 0.67;
/// Rivers that stop this close to a lake still belong to it.
const JOIN_M: f32 = 25.0;
/// The sea drifts the way its waves are drawn.
pub const SEA_CURRENT: [f32; 2] = [0.12, 0.09];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterKind {
    Sea,
    Lake,
    PlayerLake(u32),
    River,
    Stream,
}

#[derive(Clone, Copy, Debug)]
pub struct WaterFlow {
    pub kind: WaterKind,
    /// Unit vector in world x, z; zero in still water.
    pub direction: [f32; 2],
    /// Metres per second here.
    pub speed: f32,
    /// Cubic metres per second through the whole river or lake; 0 for the sea.
    pub rate: f32,
    pub surface_y: f32,
    pub depth: f32,
}

/// Where a river runs into (`rate` > 0) or out of (< 0) a lake, in m3/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Port {
    pub at: [f32; 2],
    pub rate: f32,
}

fn river_rate(p: &RiverPoint) -> f32 {
    p.width * p.depth * p.speed * SECTION_FILL
}

/// Total inflow of a lake in m3/s.
pub fn inflow(ports: &[Port]) -> f32 {
    ports.iter().map(|port| port.rate.max(0.0)).sum()
}

/// Makes what leaves a lake equal to what arrives, over `overflow` if no river
/// takes it away.
pub(crate) fn balanced(mut ports: Vec<Port>, overflow: Option<[f32; 2]>) -> Vec<Port> {
    let arriving = inflow(&ports);
    let leaving: f32 = ports.iter().map(|port| (-port.rate).max(0.0)).sum();
    if arriving > 0.0 && leaving > 0.0 {
        for port in ports.iter_mut().filter(|port| port.rate < 0.0) {
            port.rate *= arriving / leaving;
        }
    } else if let Some(at) = overflow.filter(|_| arriving > 0.0) {
        ports.push(Port {
            at,
            rate: -arriving,
        });
    }
    ports
}

/// Finds the rivers near a spot, and the ports of the map's own lakes.
#[derive(Debug, Default)]
pub struct FlowIndex {
    /// Square of `CELL_M` -> (river, first point of a segment).
    cells: HashMap<[i32; 2], Vec<(u32, u32)>>,
    lake_ports: Vec<Vec<Port>>,
}

fn cells_of([x0, z0, x1, z1]: [f32; 4]) -> impl Iterator<Item = [i32; 2]> {
    let [x0, z0, x1, z1] = [x0, z0, x1, z1].map(|v| (v / CELL_M).floor() as i32);
    (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| [x, z]))
}

impl FlowIndex {
    /// The rivers alone, without lakes.
    pub fn of_rivers(rivers: &[MapRiver]) -> Self {
        let mut cells: HashMap<[i32; 2], Vec<(u32, u32)>> = HashMap::new();
        for (r, river) in rivers.iter().enumerate() {
            for (i, pair) in river.points.windows(2).enumerate() {
                let (a, b) = (&pair[0], &pair[1]);
                let reach = a.width.max(b.width) * 0.5;
                let low = [a.x.min(b.x) - reach, a.z.min(b.z) - reach];
                let high = [a.x.max(b.x) + reach, a.z.max(b.z) + reach];
                for cell in cells_of([low[0], low[1], high[0], high[1]]) {
                    cells.entry(cell).or_default().push((r as u32, i as u32));
                }
            }
        }
        FlowIndex {
            cells,
            lake_ports: Vec::new(),
        }
    }

    pub fn new(map: &MapData, lake_bounds: &[[f32; 4]]) -> Self {
        let mut index = Self::of_rivers(&map.rivers);
        let lakes = map.lakes.iter().zip(lake_bounds);
        index.lake_ports = lakes
            .map(|(lake, bounds)| index.ports(map, lake, *bounds, None))
            .collect();
        index
    }

    pub fn lake_ports(&self, lake: usize) -> &[Port] {
        self.lake_ports.get(lake).map_or(&[], Vec::as_slice)
    }

    /// Inlets and outlets of a lake. Without a river to take the water away it
    /// leaves at `overflow`. Outflow adds up to inflow when there is a way out.
    pub fn ports(
        &self,
        map: &MapData,
        lake: &MapLake,
        bounds: [f32; 4],
        overflow: Option<[f32; 2]>,
    ) -> Vec<Port> {
        balanced(self.crossings(&map.rivers, lake, bounds), overflow)
    }

    /// Where the indexed rivers enter and leave a lake, each at its own rate.
    pub(crate) fn crossings(
        &self,
        rivers: &[MapRiver],
        lake: &MapLake,
        [x0, z0, x1, z1]: [f32; 4],
    ) -> Vec<Port> {
        let around = cells_of([x0 - JOIN_M, z0 - JOIN_M, x1 + JOIN_M, z1 + JOIN_M]);
        let mut near: Vec<(u32, u32)> = around
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .copied()
            .collect();
        near.sort_unstable();
        near.dedup();
        let mut ports = Vec::new();
        for (r, i) in near {
            let points = &rivers[r as usize].points;
            let (a, b) = (&points[i as usize], &points[i as usize + 1]);
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let beyond = JOIN_M / dx.hypot(dz).max(1e-3);
            let (from, to) = (lake.contains(a.x, a.z), lake.contains(b.x, b.z));
            let is_last = i as usize + 2 == points.len();
            if from != to {
                let at = [(a.x + b.x) * 0.5, (a.z + b.z) * 0.5];
                let rate = if to { river_rate(a) } else { -river_rate(b) };
                ports.push(Port { at, rate });
            } else if !from && i == 0 && lake.contains(a.x - dx * beyond, a.z - dz * beyond) {
                let rate = -river_rate(a);
                ports.push(Port {
                    at: [a.x, a.z],
                    rate,
                });
            } else if !from && is_last && lake.contains(b.x + dx * beyond, b.z + dz * beyond) {
                let rate = river_rate(b);
                ports.push(Port {
                    at: [b.x, b.z],
                    rate,
                });
            }
        }
        ports
    }

    /// The river over a spot. Its depth is left at 0.
    fn river_at(&self, rivers: &[MapRiver], x: f32, z: f32) -> Option<WaterFlow> {
        let cell = [x, z].map(|v| (v / CELL_M).floor() as i32);
        let mut best: Option<(f32, WaterFlow)> = None;
        for &(r, i) in self.cells.get(&cell)? {
            let river = &rivers[r as usize];
            let (a, b) = (&river.points[i as usize], &river.points[i as usize + 1]);
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let length = dx.hypot(dz).max(1e-3);
            let t = (((x - a.x) * dx + (z - a.z) * dz) / (length * length)).clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let half_width = (mix(a.width, b.width) * 0.5).max(0.1);
            let off = (x - a.x - dx * t).hypot(z - a.z - dz * t) / half_width;
            if off > 1.0 || best.is_some_and(|(nearest, _)| nearest <= off) {
                continue;
            }
            let flow = WaterFlow {
                kind: if river.is_stream {
                    WaterKind::Stream
                } else {
                    WaterKind::River
                },
                direction: [dx / length, dz / length],
                speed: mix(a.speed, b.speed) * across(off),
                rate: mix(river_rate(a), river_rate(b)),
                surface_y: mix(a.surface_y, b.surface_y),
                depth: 0.0,
            };
            best = Some((off, flow));
        }
        best.map(|(_, flow)| flow)
    }
}

/// Share of a river's speed at `off` half widths from its middle. The river
/// shader uses the same curve.
fn across(off: f32) -> f32 {
    1.0 - 0.7 * off * off
}

/// Velocity of a lake's water: spreading from inlets, gathering towards
/// outlets. The water shader uses the same sum.
pub fn lake_current(ports: &[Port], depth: f32, x: f32, z: f32) -> [f32; 2] {
    let mut flow = [0.0f32; 2];
    for port in ports {
        let (dx, dz) = (x - port.at[0], z - port.at[1]);
        let square = (dx * dx + dz * dz).max(64.0);
        let push = port.rate / (std::f32::consts::PI * depth.max(1.0) * square);
        flow[0] += dx * push;
        flow[1] += dz * push;
    }
    let speed = flow[0].hypot(flow[1]);
    if speed > 1.0 {
        flow = flow.map(|v| v / speed);
    }
    flow
}

fn drifting(kind: WaterKind, velocity: [f32; 2], rate: f32, surface_y: f32) -> WaterFlow {
    let speed = velocity[0].hypot(velocity[1]);
    WaterFlow {
        kind,
        direction: velocity.map(|v| if speed > 1e-5 { v / speed } else { 0.0 }),
        speed,
        rate,
        surface_y,
        depth: 0.0,
    }
}

impl Terrain {
    /// The water covering a spot, the topmost where several meet.
    pub fn water_flow(&self, x: f32, z: f32) -> Option<WaterFlow> {
        let ground_y = self.height_at_world(x, z);
        let mut found: Vec<WaterFlow> = Vec::new();
        let made = self.player_lake_at(x, z);
        if let Some((id, shape)) = made.and_then(|lake| Some((lake.id, lake.shape.as_ref()?))) {
            let surface_y = shape.lake.surface_y;
            let current = lake_current(&shape.ports, surface_y - ground_y, x, z);
            let kind = WaterKind::PlayerLake(id);
            found.push(drifting(kind, current, inflow(&shape.ports), surface_y));
        }
        let made = &self.rivers;
        found.extend(made.index.river_at(&made.courses, x, z));
        if let Some(ground) = self.ground() {
            let (map, index) = (ground.map(), ground.flow());
            if let Some(sea) = map.sea_level.filter(|_| self.sea_covers(x, z, ground_y)) {
                found.push(drifting(WaterKind::Sea, SEA_CURRENT, 0.0, sea));
            }
            if let Some(i) = ground.lake_at(x, z) {
                let (ports, surface_y) = (index.lake_ports(i), map.lakes[i].surface_y);
                let current = lake_current(ports, surface_y - ground_y, x, z);
                found.push(drifting(WaterKind::Lake, current, inflow(ports), surface_y));
            }
            found.extend(index.river_at(&map.rivers, x, z));
        }
        let covering = found.into_iter().filter(|water| water.surface_y > ground_y);
        covering
            .max_by(|a, b| a.surface_y.total_cmp(&b.surface_y))
            .map(|water| WaterFlow {
                depth: water.surface_y - ground_y,
                ..water
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn river(points: &[[f32; 2]]) -> MapRiver {
        let point = |p: &[f32; 2]| RiverPoint {
            x: p[0],
            z: p[1],
            surface_y: 510.0,
            width: 10.0,
            depth: 1.0,
            speed: 1.0,
        };
        MapRiver {
            name: String::new(),
            is_stream: false,
            points: points.iter().map(point).collect(),
        }
    }

    #[test]
    fn lakes_pass_on_what_their_rivers_bring() {
        let lake = MapLake {
            name: String::new(),
            surface_y: 510.0,
            max_depth: 5.0,
            rings: vec![vec![[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]]],
        };
        let bounds = [0.0, 0.0, 200.0, 200.0];
        let mut map = MapData {
            rivers: vec![river(&[[-100.0, 100.0], [-50.0, 100.0], [-10.0, 100.0]])],
            lakes: vec![lake],
            ..MapData::default()
        };
        let index = FlowIndex::new(&map, &[bounds]);
        let ports = index.ports(&map, &map.lakes[0], bounds, Some([200.0, 100.0]));
        assert_eq!(ports.len(), 2);
        assert_eq!(ports[0].rate, -ports[1].rate);
        let middle = lake_current(&ports, 5.0, 100.0, 100.0);
        assert!(middle[0] > 0.0 && middle[1].abs() < 1e-4);

        // A river leaving the far side takes the overflow's place.
        map.rivers
            .push(river(&[[190.0, 50.0], [230.0, 50.0], [300.0, 50.0]]));
        let index = FlowIndex::new(&map, &[bounds]);
        let ports = index.lake_ports(0);
        assert_eq!(ports.len(), 2);
        assert!(ports[1].rate < 0.0 && ports[1].at[1] == 50.0);

        let flow = index.river_at(&map.rivers, 250.0, 52.0).unwrap();
        assert_eq!(flow.direction, [1.0, 0.0]);
        assert!((flow.rate - 6.7).abs() < 0.01);
        assert!(flow.speed < 1.0 && flow.speed > 0.8);
        assert!(index.river_at(&map.rivers, 250.0, 60.0).is_none());
    }
}
