//! Arrow grids for the map views, ready to hand to a MultiMesh.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use godot::prelude::*;
use sim::Terrain;

use crate::CityBridge;

/// Floats per MultiMesh instance: three transform rows, then the colour.
const STRIDE: usize = 16;
const MAX_SIDE: i32 = 64;
/// Spots tried per cell and axis, so narrow things such as streams are found.
const PROBES: usize = 4;
/// Shallower water looks like land.
const MIN_DEPTH_M: f32 = 0.15;
/// Slower water counts as still and gets a dot.
const MIN_SPEED: f32 = 0.05;
/// Weaker wind counts as none and gets a dot.
const CALM: f32 = 0.02;
/// Height above the surface.
const LIFT_M: f32 = 1.0;
// Sizes as shares of the spacing.
const ARROW_SIZE: f32 = 0.7;
const STILL_SIZE: f32 = 0.18;
const DEPTH_SIZE: f32 = 0.45;

/// Cell of the world-wide grid whose cell 0, 0 has its middle at the origin.
type Cell = [i32; 2];

/// What a cell shows, and where.
#[derive(Clone, Copy)]
struct Spot {
    at: [f32; 3],
    direction: [f32; 2],
    speed: f32,
    depth: f32,
}

/// The water over a spot, if it is deep enough to see.
fn water_spot(terrain: &Terrain, x: f32, z: f32) -> Option<Spot> {
    let water = terrain.water_flow(x, z)?;
    (water.depth >= MIN_DEPTH_M).then_some(Spot {
        at: [x, water.surface_y, z],
        direction: water.direction,
        speed: water.speed,
        depth: water.depth,
    })
}

/// The ground at a spot, or the water over it.
fn surface_spot(terrain: &Terrain, x: f32, z: f32) -> Spot {
    water_spot(terrain, x, z).unwrap_or_else(|| Spot {
        at: [x, terrain.height_at_world(x, z), z],
        direction: [0.0; 2],
        speed: 0.0,
        depth: 0.0,
    })
}

/// Cells already looked up at one spacing.
#[derive(Default)]
struct Cells {
    spacing: f32,
    /// What is in the middle of a cell.
    middles: HashMap<Cell, Option<Spot>>,
    /// What a cell shows.
    shown: HashMap<Cell, Option<Spot>>,
}

impl Cells {
    fn middle(&mut self, cell: Cell, look: &impl Fn(f32, f32) -> Option<Spot>) -> Option<Spot> {
        let [x, z] = cell.map(|c| c as f32 * self.spacing);
        *self.middles.entry(cell).or_insert_with(|| look(x, z))
    }

    /// One spot per cell at most. It is off centre only for water too narrow
    /// to reach a neighbouring cell, so that shores keep an even grid.
    fn find(&mut self, cell: Cell, look: &impl Fn(f32, f32) -> Option<Spot>) {
        if self.shown.contains_key(&cell) {
            return;
        }
        let mut found = self.middle(cell, look);
        let [cx, cz] = cell;
        let beside = [[cx - 1, cz], [cx + 1, cz], [cx, cz - 1], [cx, cz + 1]];
        if found.is_none() && beside.iter().all(|&c| self.middle(c, look).is_none()) {
            let place = |c: i32, probe: usize| {
                (c as f32 + (probe as f32 + 0.5) / PROBES as f32 - 0.5) * self.spacing
            };
            found = (0..PROBES * PROBES)
                .find_map(|i| look(place(cx, i % PROBES), place(cz, i / PROBES)));
        }
        self.shown.insert(cell, found);
    }

    fn forget(&mut self, keep: impl Fn(&Cell) -> bool) {
        self.middles.retain(|cell, _| keep(cell));
        self.shown.retain(|cell, _| keep(cell));
    }
}

/// MultiMesh buffers: arrows along their direction, and dots.
#[derive(Default)]
struct Instances {
    arrows: Vec<f32>,
    dots: Vec<f32>,
}

impl Instances {
    fn arrow(&mut self, at: [f32; 3], direction: [f32; 2], size: f32, color: Color) {
        push(&mut self.arrows, at, direction.map(|v| v * size), color);
    }

    fn dot(&mut self, at: [f32; 3], size: f32, color: Color) {
        push(&mut self.dots, at, [size, 0.0], color);
    }

    /// Fills both buffers up with zeros to `cells` instances.
    fn into_dictionary(self, cells: usize) -> VarDictionary {
        let mut out = VarDictionary::new();
        for (mut buffer, name, count) in [
            (self.arrows, "arrows", "arrow_count"),
            (self.dots, "dots", "dot_count"),
        ] {
            out.set(count, (buffer.len() / STRIDE) as i64);
            buffer.resize(cells * STRIDE, 0.0);
            out.set(name, &PackedFloat32Array::from(buffer));
        }
        out
    }
}

/// `along` is where the mesh's x axis ends up, in world x and z.
fn push(into: &mut Vec<f32>, [x, y, z]: [f32; 3], [dx, dz]: [f32; 2], color: Color) {
    #[rustfmt::skip]
    into.extend_from_slice(&[
        dx, 0.0, -dz, x,
        0.0, 1.0, 0.0, y + LIFT_M,
        dz, 0.0, dx, z,
        color.r, color.g, color.b, color.a,
    ]);
}

/// The colour for a value between stops in rising order, held past the ends.
fn color_at(stops: &[(f32, Color)], value: f32) -> Color {
    let after = stops.partition_point(|stop| stop.0 < value);
    match (after.checked_sub(1).map(|i| stops[i]), stops.get(after)) {
        (Some((from, a)), Some(&(to, b))) => {
            let t = (value - from) / (to - from);
            let mix = |a: f32, b: f32| a + (b - a) * t;
            Color::from_rgba(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
        }
        (Some((_, color)), None) | (None, Some(&(_, color))) => color,
        (None, None) => Color::WHITE,
    }
}

/// The wind at a place: a square of regions in rows along +x, `span` metres wide
/// around the origin, blended between their middles as the shaders do.
fn blend_wind(regions: &[Vector2], span: f32, x: f32, z: f32) -> Vector2 {
    let side = regions.len().isqrt();
    if side == 0 || !(x.is_finite() && z.is_finite()) {
        return Vector2::ZERO;
    }
    let last = (side - 1) as f32;
    let [x, z] = [x, z].map(|v| ((v / span + 0.5) * side as f32 - 0.5).clamp(0.0, last));
    let (left, top) = (x as usize, z as usize);
    let (right, bottom) = ((left + 1).min(side - 1), (top + 1).min(side - 1));
    let row = |z: usize| regions[z * side + left].lerp(regions[z * side + right], x.fract());
    row(top).lerp(row(bottom), z.fract())
}

/// A square grid of spots for a map view. It remembers its cells, so moving it
/// looks up only the new ones, a few milliseconds' worth at a time.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct ArrowGrid {
    /// Every cell shows its ground or water surface, instead of water alone.
    #[var]
    everywhere: bool,
    cells: Cells,
    first: Cell,
    side: i32,
}

impl ArrowGrid {
    fn in_grid(&self) -> impl Iterator<Item = Cell> + use<> {
        let ([x, z], side) = (self.first, self.side);
        (0..side * side).map(move |i| [x + i % side, z + i / side])
    }

    fn spots(&self) -> impl Iterator<Item = &Spot> {
        self.in_grid()
            .filter_map(|cell| self.cells.shown.get(&cell)?.as_ref())
    }

    fn cell_count(&self) -> usize {
        (self.side * self.side) as usize
    }
}

#[godot_api]
impl ArrowGrid {
    /// For when the ground or water has changed.
    #[func]
    fn clear(&mut self) {
        self.cells = Cells::default();
    }

    /// Moves the grid of `side` by `side` cells to around `at` (x, z) and works
    /// for up to `budget_ms`. True once every cell is known; until then call
    /// again with the same place.
    #[func]
    fn update(
        &mut self,
        bridge: Gd<CityBridge>,
        at: Vector2,
        spacing: f32,
        side: i32,
        budget_ms: f32,
    ) -> bool {
        let began = Instant::now();
        let sound = at.is_finite() && spacing.is_finite() && spacing > 0.0;
        let bridge = bridge.bind();
        let (true, Some(sim)) = (sound && (1..=MAX_SIDE).contains(&side), &bridge.sim) else {
            self.side = 0;
            return true;
        };
        if self.cells.spacing != spacing {
            self.cells = Cells {
                spacing,
                ..Cells::default()
            };
        }
        self.side = side;
        self.first = [at.x, at.y].map(|v| (v / spacing).round() as i32 - side / 2);
        let budget = Duration::from_secs_f32(budget_ms.clamp(0.0, 1000.0) / 1000.0);
        let (terrain, everywhere) = (&sim.terrain, self.everywhere);
        let look = |x: f32, z: f32| {
            if everywhere {
                Some(surface_spot(terrain, x, z))
            } else {
                water_spot(terrain, x, z)
            }
        };
        for cell in self.in_grid() {
            self.cells.find(cell, &look);
            if began.elapsed() > budget {
                return false;
            }
        }
        // The cells just outside are neighbours of those at the edge.
        let first = self.first;
        self.cells
            .forget(|cell| (0..2).all(|i| (-1..=side).contains(&(cell[i] - first[i]))));
        true
    }

    /// With `by_depth` dots coloured by metres of depth, otherwise arrows along
    /// the current coloured by m/s, and dots where it is still. `values` and
    /// `colors` are the colour stops. {arrows, arrow_count, dots, dot_count},
    /// with MultiMesh buffers of side * side instances.
    #[func]
    fn water(
        &self,
        by_depth: bool,
        values: PackedFloat32Array,
        colors: PackedColorArray,
    ) -> VarDictionary {
        let values = values.as_slice().iter().copied();
        let stops: Vec<(f32, Color)> = values.zip(colors.as_slice().iter().copied()).collect();
        let spacing = self.cells.spacing;
        let mut instances = Instances::default();
        for spot in self.spots() {
            if by_depth {
                let color = color_at(&stops, spot.depth);
                instances.dot(spot.at, spacing * DEPTH_SIZE, color);
            } else if spot.speed > MIN_SPEED {
                let color = color_at(&stops, spot.speed);
                instances.arrow(spot.at, spot.direction, spacing * ARROW_SIZE, color);
            } else {
                let color = color_at(&stops, spot.speed);
                instances.dot(spot.at, spacing * STILL_SIZE, color);
            }
        }
        instances.into_dictionary(self.cell_count())
    }

    /// Arrows along the wind, longer and coloured by its strength (0..1), and
    /// dots where it is calm. `regions` and `span` are as for `wind_at`, the
    /// colour stops and the result as for `water`.
    #[func]
    fn wind(
        &self,
        regions: PackedVector2Array,
        span: f32,
        values: PackedFloat32Array,
        colors: PackedColorArray,
    ) -> VarDictionary {
        let values = values.as_slice().iter().copied();
        let stops: Vec<(f32, Color)> = values.zip(colors.as_slice().iter().copied()).collect();
        let spacing = self.cells.spacing;
        let mut instances = Instances::default();
        for spot in self.spots() {
            let wind = blend_wind(regions.as_slice(), span, spot.at[0], spot.at[2]);
            let strength = wind.length();
            let color = color_at(&stops, strength);
            if strength > CALM {
                let size = spacing * ARROW_SIZE * (0.5 + 0.6 * strength.min(1.0));
                instances.arrow(spot.at, [wind.x / strength, wind.y / strength], size, color);
            } else {
                instances.dot(spot.at, spacing * STILL_SIZE, color);
            }
        }
        instances.into_dictionary(self.cell_count())
    }

    /// Wind at a place, blended between square regions that cover `span` metres
    /// around the origin, in rows along +x.
    #[func]
    fn wind_at(regions: PackedVector2Array, span: f32, at: Vector2) -> Vector2 {
        blend_wind(regions.as_slice(), span, at.x, at.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell as Counter;

    #[test]
    fn colors_blend_between_stops_and_hold_past_them() {
        let black = Color::from_rgb(0.0, 0.0, 0.0);
        let white = Color::from_rgb(1.0, 1.0, 1.0);
        let stops = [(0.05, white), (0.05, black), (2.05, white)];
        assert_eq!(color_at(&stops, 0.0).r, 1.0);
        assert!((color_at(&stops, 1.05).r - 0.5).abs() < 1e-5);
        assert_eq!(color_at(&stops, 9.0).r, 1.0);
        assert_eq!(color_at(&[], 1.0).r, 1.0);
    }

    #[test]
    fn wind_blends_between_regions_and_holds_at_the_edge() {
        let (east, south) = (Vector2::new(1.0, 0.0), Vector2::new(0.0, 1.0));
        let regions = [east, south, east, south];
        assert_eq!(blend_wind(&regions, 400.0, -100.0, 30.0), east);
        assert_eq!(blend_wind(&regions, 400.0, 100.0, -100.0), south);
        let middle = blend_wind(&regions, 400.0, 0.0, 0.0);
        assert!((middle - Vector2::new(0.5, 0.5)).length() < 1e-5);
        assert_eq!(blend_wind(&regions, 400.0, 9000.0, 9000.0), south);
        assert_eq!(blend_wind(&[], 400.0, 0.0, 0.0), Vector2::ZERO);
    }

    /// Water from x = `from` to x = `to`.
    fn strip(from: f32, to: f32) -> impl Fn(f32, f32) -> Option<Spot> {
        move |x, z| {
            (from..to).contains(&x).then_some(Spot {
                at: [x, 0.0, z],
                direction: [0.0; 2],
                speed: 0.0,
                depth: 1.0,
            })
        }
    }

    fn cells() -> Cells {
        Cells {
            spacing: 8.0,
            ..Cells::default()
        }
    }

    #[test]
    fn only_narrow_water_is_shown_off_centre() {
        let mut narrow = cells();
        narrow.find([0, 0], &strip(2.0, 4.0));
        assert_eq!(narrow.shown[&[0, 0]].unwrap().at[0], 3.0);
        // The shore reaches into cell 0, but cell 1 already shows that water.
        let mut wide = cells();
        wide.find([0, 0], &strip(2.0, 50.0));
        wide.find([1, 0], &strip(2.0, 50.0));
        assert!(wide.shown[&[0, 0]].is_none());
        assert_eq!(wide.shown[&[1, 0]].unwrap().at[0], 8.0);
    }

    #[test]
    fn known_cells_are_not_looked_up_again() {
        let looks = Counter::new(0);
        let look = |_: f32, _: f32| {
            looks.set(looks.get() + 1);
            None
        };
        let mut cells = cells();
        cells.find([0, 0], &look);
        assert_eq!(looks.get(), 5 + PROBES * PROBES);
        cells.find([0, 0], &look);
        assert_eq!(looks.get(), 5 + PROBES * PROBES);
    }
}
