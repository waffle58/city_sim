//! Trees the player planted or felled, over the forest the map grows by itself.
//!
//! Natural trees stand on a fixed pattern of stems (`stems`), so a felled one
//! is a stem that stays empty. Brushed trees take stems of the same pattern,
//! which keeps them evenly spaced however long the brush is held.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

use crate::ground::Window;
use crate::roads::Roads;
use crate::terrain::Terrain;
use crate::unit_random;

/// Spruce, hemlock, fir, alder, young conifer, snag: the renderer's order.
pub const SPECIES: usize = 6;
/// Shortest and tallest planted tree of each species, in metres.
const HEIGHTS_M: [[f32; 2]; SPECIES] = [
    [22.0, 40.0],
    [20.0, 36.0],
    [22.0, 42.0],
    [12.0, 22.0],
    [4.0, 10.0],
    [14.0, 28.0],
];

/// Stems per hectare where the forest is densest.
const MAX_STEMS_PER_HA: f32 = 300.0;
/// The stem pattern repeats at this size; cover and clumping hide it.
pub const PATTERN_M: f32 = 512.0;
/// Planted trees are kept in squares of this size.
const SQUARE_M: f32 = 256.0;
/// A tree set by itself keeps this far from other planted ones.
const SINGLE_GAP_M: f32 = 1.5;
/// Brushed trees keep this far from trees set one by one.
const BRUSH_GAP_M: f32 = 3.0;
const ROAD_GAP_M: f32 = 2.5;
/// Ground with less tree cover than this (0..255) has no natural trees.
pub const BARE_COVER: f32 = 8.0;
/// Cleared ground (0..255) from which on no tree stands.
pub const CLEARED: u8 = 90;
/// No tree stands lower than this above the sea.
pub const SHORE_M: f32 = 1.2;
/// Steepest ground (rise over run) a tree can be planted on.
const MAX_GRADE: f32 = 1.4;
/// Strokes that can be undone; more than the tool manager's list holds.
const HISTORY: usize = 130;
/// Random events of a planted tree.
const SEED: u64 = 0x91A7;

type Square = [i32; 2];

/// A candidate stem. Any subset with `rank` below a limit is evenly spread.
pub struct Stem {
    pub x: f32,
    pub z: f32,
    pub rank: f32,
}

/// Best-candidate sampling on a torus: every point goes where the gap is
/// widest, so each prefix of the sequence is a blue-noise set of its own.
/// Saves name stems by their index, so the sequence must never change.
pub fn stems() -> &'static [Stem] {
    static STEMS: OnceLock<Vec<Stem>> = OnceLock::new();
    STEMS.get_or_init(|| {
        const GRID: i32 = 64;
        let count = (PATTERN_M * PATTERN_M / 10_000.0 * MAX_STEMS_PER_HA) as usize;
        let cell = PATTERN_M / GRID as f32;
        let mut grid: Vec<Vec<[f32; 2]>> = vec![Vec::new(); (GRID * GRID) as usize];
        let gap = |a: f32, b: f32| {
            let d = (a - b).abs();
            d.min(PATTERN_M - d)
        };
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            // Spacing of a perfect grid with this many points bounds the search.
            let spacing = PATTERN_M / (i as f32 + 1.0).sqrt();
            let reach = ((spacing * 1.1 / cell).ceil() as i32).min(GRID / 2);
            let nearest = |p: [f32; 2]| {
                let (cx, cz) = ((p[0] / cell) as i32, (p[1] / cell) as i32);
                let mut best = f32::INFINITY;
                for dz in -reach..=reach {
                    for dx in -reach..=reach {
                        let (x, z) = ((cx + dx).rem_euclid(GRID), (cz + dz).rem_euclid(GRID));
                        for q in &grid[(z * GRID + x) as usize] {
                            let (x, z) = (gap(p[0], q[0]), gap(p[1], q[1]));
                            best = best.min(x * x + z * z);
                        }
                    }
                }
                best
            };
            let best = (0..24)
                .map(|k| {
                    let seed = (i * 24 + k) as u64;
                    let p = [
                        unit_random(seed, 0, 0x7EE5) * PATTERN_M,
                        unit_random(seed, 1, 0x7EE5) * PATTERN_M,
                    ];
                    (nearest(p), p)
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .expect("there are candidates")
                .1;
            let (cx, cz) = ((best[0] / cell) as i32, (best[1] / cell) as i32);
            grid[(cz * GRID + cx) as usize].push(best);
            out.push(Stem {
                x: best[0],
                z: best[1],
                rank: (i as f32 + 0.5) / count as f32,
            });
        }
        out
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlantedTree {
    pub id: u32,
    pub species: u8,
    pub at: [f32; 2],
    pub height: f32,
    /// Stem of the pattern it stands on; `None` when set by itself.
    pub stem: Option<u16>,
}

impl PlantedTree {
    /// A number in 0..1 that stays the same for this tree.
    pub fn roll(&self, event: u64) -> f32 {
        unit_random(self.id as u64, event, SEED)
    }
}

/// The square of size `size` a spot lies in.
pub fn square_of(at: [f32; 2], size: f32) -> Square {
    at.map(|v| (v / size).floor() as i32)
}

fn squares_in(bounds: [f32; 4], size: f32) -> impl Iterator<Item = Square> {
    let [x0, z0] = square_of([bounds[0], bounds[1]], size);
    let [x1, z1] = square_of([bounds[2], bounds[3]], size);
    (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| [x, z]))
}

/// A brush moved in a straight line.
#[derive(Clone, Copy, Debug)]
pub struct Sweep {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub radius: f32,
}

impl Sweep {
    fn is_finite(&self) -> bool {
        let [a, b, c, d] = [self.from[0], self.from[1], self.to[0], self.to[1]];
        [a, b, c, d, self.radius].iter().all(|v| v.abs() < 1.0e6)
    }

    fn bounds(&self) -> [f32; 4] {
        let r = self.radius;
        [
            self.from[0].min(self.to[0]) - r,
            self.from[1].min(self.to[1]) - r,
            self.from[0].max(self.to[0]) + r,
            self.from[1].max(self.to[1]) + r,
        ]
    }

    fn covers(&self, at: [f32; 2]) -> bool {
        let along = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let off = [at[0] - self.from[0], at[1] - self.from[1]];
        let length_sq = along[0] * along[0] + along[1] * along[1];
        let t = if length_sq > 0.0 {
            ((off[0] * along[0] + off[1] * along[1]) / length_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (off[0] - along[0] * t).hypot(off[1] - along[1] * t) <= self.radius
    }

    /// Stems of the pattern under the brush: tile, index, place and rank.
    fn stems(self) -> impl Iterator<Item = (Square, u16, [f32; 2], f32)> {
        squares_in(self.bounds(), PATTERN_M).flat_map(move |tile| {
            stems().iter().enumerate().filter_map(move |(i, stem)| {
                let at = stem_place(tile, stem);
                self.covers(at).then_some((tile, i as u16, at, stem.rank))
            })
        })
    }
}

pub fn stem_place(tile: Square, stem: &Stem) -> [f32; 2] {
    [
        tile[0] as f32 * PATTERN_M + stem.x,
        tile[1] as f32 * PATTERN_M + stem.z,
    ]
}

/// What stands and what was felled. Cheap to clone for the render workers.
#[derive(Clone, Default)]
pub struct TreeEdits {
    planted: HashMap<Square, Arc<Vec<PlantedTree>>>,
    /// One bit per stem of a pattern tile.
    felled: HashMap<Square, Arc<Vec<u64>>>,
}

impl TreeEdits {
    /// Planted trees in the squares touching `bounds`.
    pub fn planted_near(&self, bounds: [f32; 4]) -> impl Iterator<Item = &PlantedTree> {
        squares_in(bounds, SQUARE_M)
            .filter_map(|square| self.planted.get(&square))
            .flat_map(|trees| trees.iter())
    }

    pub fn planted_count(&self) -> usize {
        self.planted.values().map(|trees| trees.len()).sum()
    }

    pub fn is_felled(&self, tile: Square, stem: u16) -> bool {
        (self.felled.get(&tile)).is_some_and(|bits| bits[stem as usize / 64] >> (stem % 64) & 1 == 1)
    }

    /// Marks a stem; false when it already was so.
    fn set_felled(&mut self, tile: Square, stem: u16, felled: bool) -> bool {
        if self.is_felled(tile, stem) == felled {
            return false;
        }
        let empty = || Arc::new(vec![0; stems().len().div_ceil(64)]);
        let bits = Arc::make_mut(self.felled.entry(tile).or_insert_with(empty));
        bits[stem as usize / 64] ^= 1 << (stem % 64);
        if !felled && bits.iter().all(|&word| word == 0) {
            self.felled.remove(&tile);
        }
        true
    }

    fn felled_stems(bits: &[u64]) -> impl Iterator<Item = u16> + '_ {
        bits.iter().enumerate().flat_map(|(i, &word)| {
            (0..64).filter_map(move |bit| (word >> bit & 1 == 1).then_some((i * 64 + bit) as u16))
        })
    }

    fn insert(&mut self, tree: PlantedTree) {
        let square = square_of(tree.at, SQUARE_M);
        Arc::make_mut(self.planted.entry(square).or_default()).push(tree);
    }

    /// Takes out the planted trees of the squares in `bounds` that `pick` chooses.
    fn take(&mut self, bounds: [f32; 4], pick: impl Fn(&PlantedTree) -> bool) -> Vec<PlantedTree> {
        let mut out = Vec::new();
        for square in squares_in(bounds, SQUARE_M) {
            let Some(trees) = self.planted.get_mut(&square) else {
                continue;
            };
            if !trees.iter().any(&pick) {
                continue;
            }
            let (gone, kept): (Vec<_>, Vec<_>) = trees.iter().cloned().partition(&pick);
            out.extend(gone);
            if kept.is_empty() {
                self.planted.remove(&square);
            } else {
                *trees = Arc::new(kept);
            }
        }
        out
    }

    /// Marks ground cleared where most stems were felled, for the distant
    /// forest, which is drawn from the map's cover and not tree by tree.
    pub fn paint_cleared(&self, window: &Window, control: &mut [[u8; 4]]) {
        let (bounds, texel) = (window.bounds(), window.texel());
        let mut gone = HashMap::<usize, i32>::new();
        let mut add = |at: [f32; 2], amount: i32| {
            let x = (at[0] / texel).round() as i32 - window.x;
            let z = (at[1] / texel).round() as i32 - window.z;
            if (0..window.cols as i32).contains(&x) && (0..window.rows as i32).contains(&z) {
                *gone.entry(z as usize * window.cols + x as usize).or_default() += amount;
            }
        };
        for (tile, bits) in &self.felled {
            let low = tile.map(|v| v as f32 * PATTERN_M);
            let high = low.map(|v| v + PATTERN_M - 0.1);
            if low[0] > bounds[2] + texel
                || low[1] > bounds[3] + texel
                || high[0] < bounds[0] - texel
                || high[1] < bounds[1] - texel
            {
                continue;
            }
            for stem in Self::felled_stems(bits) {
                add(stem_place(*tile, &stems()[stem as usize]), 1);
            }
            for tree in self.planted_near([low[0], low[1], high[0], high[1]]) {
                add(tree.at, -2);
            }
        }
        // Stems of an evenly filled texel; most of them gone counts as all.
        let full = (MAX_STEMS_PER_HA / 10_000.0 * texel * texel * 0.7).max(1.0);
        for (i, count) in gone {
            let cleared = (count as f32 / full).clamp(0.0, 1.0) * 255.0;
            control[i][3] = control[i][3].max(cleared as u8);
        }
    }
}

/// What one stroke of the tree tool did.
#[derive(Clone, Default)]
struct Stroke {
    planted: Vec<PlantedTree>,
    removed: Vec<PlantedTree>,
    felled: Vec<(Square, u16)>,
    /// Area touched, `None` while nothing was.
    bounds: Option<[f32; 4]>,
}

impl Stroke {
    /// A tree planted and removed in the same stroke leaves no trace.
    fn remove(&mut self, tree: PlantedTree) {
        match self.planted.iter().position(|own| own.id == tree.id) {
            Some(i) => _ = self.planted.swap_remove(i),
            None => self.removed.push(tree),
        }
    }
}

fn joined(a: Option<[f32; 4]>, b: [f32; 4]) -> [f32; 4] {
    let a = a.unwrap_or(b);
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn spot(at: [f32; 2]) -> [f32; 4] {
    [at[0], at[1], at[0], at[1]]
}

#[derive(Default)]
pub struct Forest {
    pub edits: TreeEdits,
    /// Bumped by every change.
    pub revision: u32,
    next_id: u32,
    stroke: Option<Stroke>,
    history: VecDeque<(i64, Stroke)>,
    next_token: i64,
    changed: Vec<[f32; 4]>,
    /// Areas whose distant look is out of date; only finished strokes add any.
    changed_far: Vec<[f32; 4]>,
}

/// The weighted species for a roll in 0..1, if any has a weight.
fn pick_species(weights: &[f32; SPECIES], roll: f32) -> Option<u8> {
    let usable = weights.map(|w| if w.is_finite() { w.max(0.0) } else { 0.0 });
    let mut left = roll * usable.iter().sum::<f32>();
    let mut last = None;
    for (species, weight) in usable.into_iter().enumerate().filter(|(_, w)| *w > 0.0) {
        last = Some(species as u8);
        if left < weight {
            return last;
        }
        left -= weight;
    }
    last
}

/// Why no tree can stand at a spot, apart from other trees.
fn obstacle(terrain: &Terrain, roads: &Roads, at: [f32; 2]) -> Option<&'static str> {
    let [x, z] = at;
    let [x0, z0, x1, z1] = terrain.extent();
    if !(x0..=x1).contains(&x) || !(z0..=z1).contains(&z) {
        return Some("Outside the city");
    }
    // Low ground that the sea does not reach can hold trees; the shore cannot.
    let sea = terrain.map().and_then(|map| map.sea_level);
    let y = terrain.height_at_world(x, z);
    if terrain.water_flow(x, z).is_some()
        || sea.is_some_and(|sea| y < sea + SHORE_M && (y >= sea || terrain.sea_mask().is_none()))
    {
        return Some("Trees cannot stand in water");
    }
    let half = |profile| roads.get_profile(profile).map_or(0.0, |p| p.width * 0.5);
    let reach = roads.profiles.iter().map(|p| p.width * 0.5).fold(0.0, f32::max) + ROAD_GAP_M;
    let near = roads.segment_ids_in_aabb([x - reach, z - reach], [x + reach, z + reach]);
    let on_road = near.into_iter().filter_map(|id| roads.get_segment(id)).any(|road| {
        let radius = half(road.profile_id) + ROAD_GAP_M;
        let covers = |edge: &[[f32; 2]]| Sweep { from: edge[0], to: edge[1], radius }.covers(at);
        road.samples.windows(2).any(covers)
    });
    if on_road {
        return Some("A road is in the way");
    }
    // Map roads, river banks and lake shores.
    let cell = Window {
        level: 0,
        x: (x * 0.5).round() as i32,
        z: (z * 0.5).round() as i32,
        cols: 1,
        rows: 1,
    };
    let mut control = [[0; 4]];
    terrain.paint(&cell, &mut control);
    if control[0][3] > CLEARED {
        return Some("No room beside the road or water");
    }
    let rise = |dx: f32, dz: f32| {
        terrain.height_at_world(x + dx, z + dz) - terrain.height_at_world(x - dx, z - dz)
    };
    (rise(1.0, 0.0).hypot(rise(0.0, 1.0)) * 0.5 > MAX_GRADE).then_some("Too steep for trees")
}

impl Forest {
    /// Areas changed since the last call: the trees themselves, and the
    /// distant forest.
    pub fn take_changes(&mut self) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        (std::mem::take(&mut self.changed), std::mem::take(&mut self.changed_far))
    }

    /// Everything until `finish_stroke` is undone in one step.
    pub fn begin_stroke(&mut self) {
        self.finish_stroke();
        self.stroke = Some(Stroke::default());
    }

    /// Token for `undo`, or `None` when the stroke changed nothing.
    pub fn finish_stroke(&mut self) -> Option<i64> {
        let stroke = self.stroke.take()?;
        self.changed_far.push(stroke.bounds?);
        self.next_token += 1;
        self.history.push_back((self.next_token, stroke));
        if self.history.len() > HISTORY {
            self.history.pop_front();
        }
        Some(self.next_token)
    }

    /// Takes a stroke back. Undo the newest first.
    pub fn undo(&mut self, token: i64) -> bool {
        self.replay(token, false)
    }

    pub fn redo(&mut self, token: i64) -> bool {
        self.replay(token, true)
    }

    fn replay(&mut self, token: i64, forward: bool) -> bool {
        let Some((_, stroke)) = self.history.iter().find(|(t, _)| *t == token) else {
            return false;
        };
        let stroke = stroke.clone();
        let Some(bounds) = stroke.bounds else {
            return false;
        };
        let (gone, back) = if forward {
            (stroke.removed, stroke.planted)
        } else {
            (stroke.planted, stroke.removed)
        };
        let gone: HashSet<u32> = gone.iter().map(|tree| tree.id).collect();
        if !gone.is_empty() {
            self.edits.take(bounds, |tree| gone.contains(&tree.id));
        }
        for tree in back {
            self.edits.insert(tree);
        }
        for (tile, stem) in stroke.felled {
            self.edits.set_felled(tile, stem, forward);
        }
        self.revision = self.revision.wrapping_add(1);
        self.changed.push(bounds);
        self.changed_far.push(bounds);
        true
    }

    /// Runs `edit` in the open stroke, or in one of its own.
    fn record(&mut self, edit: impl FnOnce(&mut Self, &mut Stroke) -> Option<[f32; 4]>) -> bool {
        let alone = self.stroke.is_none();
        let mut stroke = self.stroke.take().unwrap_or_default();
        let changed = edit(self, &mut stroke);
        if let Some(bounds) = changed {
            stroke.bounds = Some(joined(stroke.bounds, bounds));
            self.revision = self.revision.wrapping_add(1);
            self.changed.push(bounds);
        }
        self.stroke = Some(stroke);
        if alone {
            self.finish_stroke();
        }
        changed.is_some()
    }

    fn grow(&mut self, species: u8, at: [f32; 2], stem: Option<u16>) -> PlantedTree {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let mut tree = PlantedTree { id, species, at, height: 0.0, stem };
        let [low, high] = HEIGHTS_M[species as usize];
        tree.height = low + (high - low) * tree.roll(0);
        self.edits.insert(tree.clone());
        tree
    }

    /// Plants one tree, or says why it cannot stand there.
    pub fn plant_one(
        &mut self,
        terrain: &Terrain,
        roads: &Roads,
        at: [f32; 2],
        weights: &[f32; SPECIES],
    ) -> Result<(), &'static str> {
        let room = Sweep { from: at, to: at, radius: SINGLE_GAP_M };
        if !room.is_finite() {
            return Err("Outside the city");
        }
        let roll = unit_random(self.next_id as u64, 1, SEED);
        let species = pick_species(weights, roll).ok_or("Choose a kind of tree first")?;
        if let Some(reason) = obstacle(terrain, roads, at) {
            return Err(reason);
        }
        if self.edits.planted_near(room.bounds()).any(|tree| room.covers(tree.at)) {
            return Err("Too close to another tree");
        }
        self.record(|forest, stroke| {
            stroke.planted.push(forest.grow(species, at, None));
            Some(spot(at))
        });
        Ok(())
    }

    /// Fills the brush with trees up to `density` (0..1), leaving those that
    /// stand. False when there was nothing to add.
    pub fn plant(
        &mut self,
        terrain: &Terrain,
        roads: &Roads,
        brush: Sweep,
        density: f32,
        weights: &[f32; SPECIES],
    ) -> bool {
        if !brush.is_finite() || pick_species(weights, 0.0).is_none() {
            return false;
        }
        let near = Sweep { radius: brush.radius + BRUSH_GAP_M, ..brush };
        let (mut taken, mut single) = (HashSet::new(), Vec::new());
        for tree in self.edits.planted_near(near.bounds()).filter(|t| near.covers(t.at)) {
            match tree.stem {
                Some(stem) => _ = taken.insert((square_of(tree.at, PATTERN_M), stem)),
                None => single.push(tree.at),
            }
        }
        let room: Vec<_> = brush
            .stems()
            .filter(|&(tile, stem, at, rank)| {
                let crowded = |s: &[f32; 2]| (s[0] - at[0]).hypot(s[1] - at[1]) < BRUSH_GAP_M;
                rank < density
                    && !taken.contains(&(tile, stem))
                    && !single.iter().any(crowded)
                    && obstacle(terrain, roads, at).is_none()
            })
            .collect();
        self.record(|forest, stroke| {
            let mut bounds = None;
            for (_, stem, at, _) in room {
                let roll = unit_random(forest.next_id as u64, 1, SEED);
                let species = pick_species(weights, roll)?;
                stroke.planted.push(forest.grow(species, at, Some(stem)));
                bounds = Some(joined(bounds, spot(at)));
            }
            bounds
        })
    }

    /// Removes every planted and natural tree under the brush.
    pub fn fell(&mut self, terrain: &Terrain, brush: Sweep) -> bool {
        if !brush.is_finite() {
            return false;
        }
        let mask = terrain.map().and_then(|map| map.mask.as_ref());
        self.record(|forest, stroke| {
            let mut bounds = None;
            for tree in forest.edits.take(brush.bounds(), |tree| brush.covers(tree.at)) {
                bounds = Some(joined(bounds, spot(tree.at)));
                stroke.remove(tree);
            }
            let Some(mask) = mask else {
                return bounds;
            };
            for (tile, stem, at, _) in brush.stems() {
                if mask.sample(at[0], at[1])[0] >= BARE_COVER
                    && forest.edits.set_felled(tile, stem, true)
                {
                    stroke.felled.push((tile, stem));
                    bounds = Some(joined(bounds, spot(at)));
                }
            }
            bounds
        })
    }

    pub fn fell_planted(&mut self, id: u32, at: [f32; 2]) -> bool {
        self.record(|forest, stroke| {
            let tree = forest.edits.take(spot(at), |tree| tree.id == id).pop()?;
            stroke.remove(tree);
            Some(spot(at))
        })
    }

    pub fn fell_natural(&mut self, tile: Square, stem: u16) -> bool {
        let Some(place) = stems().get(stem as usize) else {
            return false;
        };
        let at = stem_place(tile, place);
        self.record(|forest, stroke| {
            forest.edits.set_felled(tile, stem, true).then(|| {
                stroke.felled.push((tile, stem));
                spot(at)
            })
        })
    }

    pub fn save_data(&self) -> ForestData {
        let mut out = ForestData { next_id: self.next_id, ..ForestData::default() };
        let mut trees: Vec<_> = self.edits.planted.values().flat_map(|t| t.iter()).collect();
        trees.sort_unstable_by_key(|tree| tree.id);
        for tree in trees {
            out.ids.push(tree.id);
            out.species.push(tree.species);
            out.xs.push(tree.at[0]);
            out.zs.push(tree.at[1]);
            out.heights.push(tree.height);
            out.stems.push(tree.stem.map_or(-1, i32::from));
        }
        let mut felled: Vec<_> = self.edits.felled.iter().collect();
        felled.sort_unstable_by_key(|(tile, _)| **tile);
        for (tile, bits) in felled {
            let stems = TreeEdits::felled_stems(bits).collect();
            out.felled.push(FelledTile { tile: *tile, stems });
        }
        out
    }

    pub fn from_save_data(data: ForestData) -> Result<Self, String> {
        let n = data.ids.len();
        let lengths = [
            data.species.len(),
            data.xs.len(),
            data.zs.len(),
            data.heights.len(),
            data.stems.len(),
        ];
        if lengths.iter().any(|&length| length != n) {
            return Err("planted tree columns mismatched".into());
        }
        let mut out = Forest { next_id: data.next_id, revision: 1, ..Forest::default() };
        let count = stems().len();
        for i in 0..n {
            let stem = usize::try_from(data.stems[i]).ok();
            let numbers = [data.xs[i], data.zs[i], data.heights[i]];
            if data.species[i] as usize >= SPECIES
                || stem.is_some_and(|stem| stem >= count)
                || !numbers.iter().all(|v| v.abs() < 1.0e6)
            {
                return Err(format!("planted tree {} is invalid", data.ids[i]));
            }
            out.edits.insert(PlantedTree {
                id: data.ids[i],
                species: data.species[i],
                at: [data.xs[i], data.zs[i]],
                height: data.heights[i],
                stem: stem.map(|stem| stem as u16),
            });
        }
        for FelledTile { tile, stems } in data.felled {
            for stem in stems {
                if stem as usize >= count {
                    return Err(format!("felled stem {stem} does not exist"));
                }
                out.edits.set_felled(tile, stem, true);
            }
        }
        Ok(out)
    }
}

#[derive(Serialize, Deserialize)]
pub struct FelledTile {
    tile: Square,
    stems: Vec<u16>,
}

/// `forest/data.json`: only what differs from the forest the map grows.
#[derive(Default, Serialize, Deserialize)]
pub struct ForestData {
    next_id: u32,
    ids: Vec<u32>,
    species: Vec<u8>,
    xs: Vec<f32>,
    zs: Vec<f32>,
    heights: Vec<f32>,
    /// -1 for trees set one by one.
    stems: Vec<i32>,
    felled: Vec<FelledTile>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sim;
    use crate::mapdata::{MapData, MapLayer, Raster};

    const SPRUCE: [f32; SPECIES] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];

    fn brush(x: f32, z: f32, radius: f32) -> Sweep {
        Sweep { from: [x, z], to: [x, z], radius }
    }

    fn places(forest: &Forest) -> Vec<[f32; 2]> {
        let trees = forest.edits.planted.values();
        trees.flat_map(|t| t.iter().map(|t| t.at)).collect()
    }

    /// Wooded level ground beside a sea west of x = -200.
    fn wooded() -> Terrain {
        let side = 129;
        let heights: Vec<f32> = (0..side * side)
            .map(|i| if (i % side) as f32 * 8.0 - 512.0 < -200.0 { 490.0 } else { 520.0 })
            .collect();
        let map = MapData {
            id: 9,
            layers: vec![MapLayer::from_metres([-512.0; 2], 8.0, side, side, &heights)],
            sea_level: Some(500.0),
            mask: Some(Raster {
                origin: [-512.0; 2],
                spacing: 64.0,
                side: 16,
                channels: 4,
                data: [255u8, 140, 0, 0].repeat(256),
            }),
            ..Default::default()
        };
        Terrain::from_map(256, 2.0, Arc::new(map))
    }

    #[test]
    fn holding_the_brush_fills_it_once_and_keeps_trees_apart() {
        let mut sim = Sim::new(7);
        let Sim { forest, terrain, roads, .. } = &mut sim;
        assert!(forest.plant(terrain, roads, brush(0.0, 100.0, 60.0), 0.5, &SPRUCE));
        let first = places(forest);
        assert!((120..220).contains(&first.len()), "{}", first.len());
        assert!(!forest.plant(terrain, roads, brush(0.0, 100.0, 60.0), 0.5, &SPRUCE));
        for (i, a) in first.iter().enumerate() {
            assert!(a[0].hypot(a[1] - 100.0) <= 60.0);
            for b in &first[..i] {
                assert!((a[0] - b[0]).hypot(a[1] - b[1]) > 3.0);
            }
        }
        // More density adds trees between them.
        assert!(forest.plant(terrain, roads, brush(0.0, 100.0, 60.0), 1.0, &SPRUCE));
        assert!(places(forest).len() > first.len() + 100);
    }

    #[test]
    fn species_follow_their_weights() {
        let mut sim = Sim::new(7);
        let Sim { forest, terrain, roads, .. } = &mut sim;
        let weights = [3.0, 0.0, 0.0, 1.0, 0.0, f32::NAN];
        forest.plant(terrain, roads, brush(0.0, 100.0, 120.0), 1.0, &weights);
        let mut counts = [0usize; SPECIES];
        for tree in forest.edits.planted.values().flat_map(|t| t.iter()) {
            counts[tree.species as usize] += 1;
        }
        let share = counts[0] as f32 / (counts[0] + counts[3]) as f32;
        assert!((0.68..0.82).contains(&share), "{counts:?}");
        assert_eq!(counts[1] + counts[2] + counts[4] + counts[5], 0);
        assert!(!forest.plant(terrain, roads, brush(0.0, 300.0, 50.0), 1.0, &[0.0; SPECIES]));
    }

    #[test]
    fn nothing_is_planted_on_roads_or_in_water() {
        let mut sim = Sim::new(7);
        let Sim { forest, terrain, roads, .. } = &mut sim;
        let z = roads.segments[0].samples[0][1];
        let half = roads.get_profile(roads.segments[0].profile_id).unwrap().width * 0.5;
        assert!(forest.plant_one(terrain, roads, [0.0, z], &SPRUCE).is_err());
        assert!(forest.plant(terrain, roads, brush(0.0, z, 40.0), 1.0, &SPRUCE));
        assert!(places(forest).iter().all(|at| (at[1] - z).abs() > half + 2.0));

        let (terrain, roads, mut forest) = (wooded(), Roads::default(), Forest::default());
        assert!(forest.plant_one(&terrain, &roads, [-240.0, 0.0], &SPRUCE).is_err());
        assert!(forest.plant(&terrain, &roads, brush(-200.0, 0.0, 50.0), 1.0, &SPRUCE));
        assert!(places(&forest).iter().all(|at| terrain.height_at_world(at[0], at[1]) > 501.0));
        for bad in [f32::NAN, f32::INFINITY, 1.0e9] {
            assert!(!forest.plant(&terrain, &roads, brush(bad, 0.0, 10.0), 1.0, &SPRUCE));
            assert!(!forest.fell(&terrain, brush(0.0, 0.0, bad)));
            assert!(forest.plant_one(&terrain, &roads, [bad, 0.0], &SPRUCE).is_err());
        }
    }

    #[test]
    fn one_stroke_is_one_step_and_undo_restores_everything() {
        let (terrain, roads, mut forest) = (wooded(), Roads::default(), Forest::default());
        forest.begin_stroke();
        for x in [0.0, 30.0, 60.0] {
            forest.plant(&terrain, &roads, brush(x, 0.0, 30.0), 0.8, &SPRUCE);
        }
        let planting = forest.finish_stroke().unwrap();
        let planted = forest.edits.planted_count();
        forest.begin_stroke();
        assert!(forest.fell(&terrain, Sweep { from: [0.0, 0.0], to: [40.0, 0.0], radius: 20.0 }));
        assert!(!forest.fell(&terrain, brush(20.0, 0.0, 10.0)));
        let felling = forest.finish_stroke().unwrap();
        let left = forest.edits.planted_count();
        assert!(left < planted && !forest.edits.felled.is_empty());
        let (near, far) = forest.take_changes();
        assert!(!near.is_empty() && far.len() == 2);

        assert!(forest.undo(felling) && forest.edits.felled.is_empty());
        assert_eq!(forest.edits.planted_count(), planted);
        assert!(forest.undo(planting) && forest.edits.planted_count() == 0);
        assert!(forest.redo(planting) && forest.redo(felling));
        assert_eq!(forest.edits.planted_count(), left);
        assert!(!forest.edits.felled.is_empty() && !forest.undo(999));
        forest.begin_stroke();
        assert!(forest.finish_stroke().is_none());
    }

    #[test]
    fn felled_ground_is_cleared_in_the_distance_until_replanted() {
        let (terrain, roads, mut forest) = (wooded(), Roads::default(), Forest::default());
        let window = Window { level: 3, x: -16, z: -16, cols: 32, rows: 32 };
        let cleared = |forest: &Forest| {
            let mut control = vec![[0; 4]; window.len()];
            forest.edits.paint_cleared(&window, &mut control);
            control[16 * 32 + 16][3]
        };
        assert_eq!(cleared(&forest), 0);
        forest.fell(&terrain, brush(0.0, 0.0, 60.0));
        assert!(cleared(&forest) > 200);
        forest.plant(&terrain, &roads, brush(0.0, 0.0, 60.0), 1.0, &SPRUCE);
        assert_eq!(cleared(&forest), 0);
    }

    #[test]
    fn any_prefix_is_an_even_thinning() {
        // Distance to the nearest neighbour stays close to an even grid's.
        for count in [200, 1_000, 4_000] {
            let set = &stems()[..count];
            let spacing = PATTERN_M / (count as f32).sqrt();
            let mean = set
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    set.iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i)
                        .map(|(_, b)| (a.x - b.x).hypot(a.z - b.z))
                        .fold(f32::INFINITY, f32::min)
                })
                .sum::<f32>()
                / count as f32;
            assert!(mean > spacing * 0.65, "{count}: {mean} of {spacing}");
        }
    }
}
