//! The worker threads behind `WorldRender`. They always build from the newest
//! world snapshot; results that no longer match a request are dropped.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;

use sim::Terrain;
use sim::corridors::{Corridors, Strip};
use sim::forest::TreeEdits;

use super::clipmap::{self, LEVELS, Level, SIDE};
use super::map_roads::{self, RoadChunk};
use super::trees::{self, Chunk, Coast};
use super::water::{self, Lake, RiverChunk};
use super::{Rect, overlaps};

/// Strips of the built roads; their index is made by the first worker to need it.
pub struct LazyRoads {
    strips: Mutex<Vec<Strip>>,
    index: OnceLock<Corridors>,
}

impl LazyRoads {
    pub fn new(strips: Vec<Strip>) -> Self {
        LazyRoads {
            strips: Mutex::new(strips),
            index: OnceLock::new(),
        }
    }

    fn get(&self) -> &Corridors {
        self.index
            .get_or_init(|| Corridors::new(std::mem::take(&mut *lock(&self.strips))))
    }
}

/// Parts of a map that edits never change, built on first use.
#[derive(Default)]
pub struct Statics {
    coast: OnceLock<Coast>,
    rivers: OnceLock<Vec<RiverChunk>>,
    lakes: OnceLock<Vec<Lake>>,
    roads: OnceLock<Vec<RoadChunk>>,
}

/// An immutable picture of the city for the workers.
pub struct World {
    pub terrain: Terrain,
    pub built_roads: Arc<LazyRoads>,
    pub trees: TreeEdits,
    /// Starting patch `[x, z, radius]` without trees.
    pub start: Option<[f32; 3]>,
    pub statics: Arc<Statics>,
}

impl World {
    pub fn rivers(&self) -> &[RiverChunk] {
        self.statics.rivers.get_or_init(|| {
            self.terrain
                .ground()
                .map_or_else(Vec::new, |ground| water::rivers(ground))
        })
    }

    pub fn lakes(&self) -> &[Lake] {
        self.statics.lakes.get_or_init(|| {
            self.terrain
                .map()
                .map_or_else(Vec::new, |map| water::lakes(map))
        })
    }

    pub fn map_roads(&self) -> &[RoadChunk] {
        self.statics
            .roads
            .get_or_init(|| map_roads::chunks(&self.terrain))
    }

    /// What decides where trees stand.
    pub fn tree_site(&self) -> trees::Site<'_> {
        trees::Site {
            terrain: &self.terrain,
            built_roads: self.built_roads.get(),
            coast: self.coast(),
            edits: &self.trees,
            start: self.start,
        }
    }

    fn coast(&self) -> Option<&Coast> {
        let ground = self.terrain.ground()?;
        Some(self.statics.coast.get_or_init(|| Coast::new(ground)))
    }
}

#[derive(Clone, Copy)]
enum Job {
    Level(u32),
    Trees([i32; 2], f32),
    Rivers,
    Lakes,
    MapRoads,
}

#[derive(Default, Clone, Copy)]
struct LevelState {
    wanted: Option<[i32; 2]>,
    /// The wanted window has to be (re)built.
    stale: bool,
    building: bool,
}

struct TreeRequest {
    size: f32,
    /// Identifies the latest request, so older results can be told apart.
    serial: u64,
    building: bool,
}

#[derive(Default)]
struct State {
    world: Option<Arc<World>>,
    camera: [f32; 2],
    levels: [LevelState; LEVELS as usize],
    trees: HashMap<[i32; 2], TreeRequest>,
    statics: VecDeque<Job>,
    next_serial: u64,
    finished_levels: VecDeque<Level>,
    finished_trees: VecDeque<([i32; 2], Chunk)>,
    stopping: bool,
}

impl State {
    /// Takes the most urgent job: near terrain, the map's own meshes, then the
    /// closest forest.
    fn next_job(&mut self) -> Option<(Job, u64)> {
        for (level, state) in self.levels.iter_mut().enumerate() {
            if state.stale && !state.building && state.wanted.is_some() {
                (state.stale, state.building) = (false, true);
                return Some((Job::Level(level as u32), 0));
            }
        }
        if let Some(job) = self.statics.pop_front() {
            return Some((job, 0));
        }
        let camera = self.camera;
        let (chunk, request) = self
            .trees
            .iter_mut()
            .filter(|(_, request)| !request.building)
            .min_by(|a, b| {
                let distance = |(chunk, request): &(&[i32; 2], &mut TreeRequest)| {
                    let at = chunk.map(|c| (c as f32 + 0.5) * request.size);
                    (at[0] - camera[0]).hypot(at[1] - camera[1])
                };
                distance(a).total_cmp(&distance(b))
            })?;
        request.building = true;
        Some((Job::Trees(*chunk, request.size), request.serial))
    }
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Workers {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

impl Workers {
    pub fn new() -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            wake: Condvar::new(),
        });
        // A third of the hardware threads leaves the game and the driver room.
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        let threads = (0..(cores / 3).clamp(1, 4))
            .filter_map(|i| {
                let shared = Arc::clone(&shared);
                std::thread::Builder::new()
                    .name(format!("world-render-{i}"))
                    .spawn(move || run(&shared))
                    .ok()
            })
            .collect();
        Workers { shared, threads }
    }

    pub fn world(&self) -> Option<Arc<World>> {
        lock(&self.shared.state).world.clone()
    }

    /// Replaces the snapshot. `dirty` lists what changed; `None` means the
    /// whole world did, and drops everything still queued. `felled` are areas
    /// whose distant forest changed.
    pub fn publish(&self, world: World, dirty: Option<&[Rect]>, felled: &[Rect]) {
        let mut state = lock(&self.shared.state);
        state.world = Some(Arc::new(world));
        match dirty {
            Some(dirty) => {
                for (level, state) in state.levels.iter_mut().enumerate() {
                    let touched = state.wanted.is_some_and(|corner| {
                        // Normals read one texel past the window.
                        let bounds = clipmap::window(level as u32, corner).grown(1).bounds();
                        let far = level as u32 >= clipmap::FELLED_LEVEL;
                        let felled = if far { felled } else { &[] };
                        dirty.iter().chain(felled).any(|rect| overlaps(rect, &bounds))
                    });
                    state.stale |= touched;
                }
            }
            None => {
                for level in &mut state.levels {
                    level.stale = level.wanted.is_some();
                }
                state.trees.clear();
                state.finished_levels.clear();
                state.finished_trees.clear();
                state.statics = [Job::Rivers, Job::Lakes, Job::MapRoads].into();
            }
        }
        drop(state);
        self.shared.wake.notify_all();
    }

    pub fn recentre(&self, camera: [f32; 2], min_level: u32) {
        let mut state = lock(&self.shared.state);
        state.camera = camera;
        let mut changed = false;
        for level in min_level.min(LEVELS)..LEVELS {
            let slot = &mut state.levels[level as usize];
            if let Some(corner) = clipmap::recentred(level, camera, slot.wanted) {
                (slot.wanted, slot.stale) = (Some(corner), true);
                changed = true;
            }
        }
        drop(state);
        if changed {
            self.shared.wake.notify_all();
        }
    }

    pub fn request_trees(&self, chunk: [i32; 2], size: f32) {
        let mut state = lock(&self.shared.state);
        state.next_serial += 1;
        let serial = state.next_serial;
        // A build already running is answered by its successor instead.
        state
            .trees
            .entry(chunk)
            .and_modify(|request| (request.size, request.serial) = (size, serial))
            .or_insert(TreeRequest {
                size,
                serial,
                building: false,
            });
        drop(state);
        self.shared.wake.notify_one();
    }

    pub fn take_level(&self) -> Option<Level> {
        lock(&self.shared.state).finished_levels.pop_front()
    }

    /// Terrain windows still queued, being built or waiting to be taken.
    pub fn levels_pending(&self) -> usize {
        let state = lock(&self.shared.state);
        let building = state.levels.iter().filter(|l| l.stale || l.building);
        building.count() + state.finished_levels.len()
    }

    pub fn take_trees(&self) -> Option<([i32; 2], Chunk)> {
        lock(&self.shared.state).finished_trees.pop_front()
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        lock(&self.shared.state).stopping = true;
        self.shared.wake.notify_all();
        for thread in self.threads.drain(..) {
            // A worker that panicked has already reported it.
            let _ = thread.join();
        }
    }
}

fn run(shared: &Shared) {
    let mut state = lock(&shared.state);
    loop {
        if state.stopping {
            return;
        }
        let job = match state.world.clone() {
            Some(world) => state.next_job().map(|job| (world, job)),
            None => None,
        };
        let Some((world, (job, serial))) = job else {
            state = shared
                .wake
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
            continue;
        };
        match job {
            Job::Level(level) => {
                let corner = state.levels[level as usize]
                    .wanted
                    .expect("job has a window");
                drop(state);
                let roads = world.built_roads.get();
                let built =
                    clipmap::build(&world.terrain, roads, &world.trees, level, corner).wrapped();
                state = lock(&shared.state);
                finish_level(&mut state, &world, built);
            }
            Job::Trees(chunk, size) => {
                drop(state);
                let built = trees::build(&world.tree_site(), chunk, size);
                state = lock(&shared.state);
                finish_trees(&mut state, &world, chunk, serial, built);
            }
            Job::Rivers | Job::Lakes | Job::MapRoads => {
                drop(state);
                match job {
                    Job::Rivers => drop(world.rivers()),
                    Job::Lakes => {
                        world.lakes();
                        // Indexes the rivers now, so that no query has to.
                        world.terrain.ground().map(|ground| ground.flow());
                    }
                    _ => drop(world.map_roads()),
                }
                state = lock(&shared.state);
            }
        }
    }
}

fn same_map(state: &State, world: &World) -> bool {
    state
        .world
        .as_ref()
        .is_some_and(|now| Arc::ptr_eq(&now.statics, &world.statics))
}

fn finish_level(state: &mut State, world: &World, built: Level) {
    debug_assert_eq!(built.height.len(), SIDE * SIDE);
    let same_map = same_map(state, world);
    let slot = &mut state.levels[built.level as usize];
    slot.building = false;
    if !same_map || slot.wanted != Some(built.corner) {
        slot.stale = true;
        return;
    }
    // An edit may have arrived meanwhile. The window is still shown, since
    // under continuous edits no build would ever be up to date, and rebuilt.
    state
        .finished_levels
        .retain(|older| older.level != built.level);
    state.finished_levels.push_back(built);
}

fn finish_trees(state: &mut State, world: &World, chunk: [i32; 2], serial: u64, built: Chunk) {
    let same_map = same_map(state, world);
    let Some(request) = state.trees.get_mut(&chunk) else {
        return;
    };
    if !same_map || request.serial != serial {
        request.building = false;
        return;
    }
    state.trees.remove(&chunk);
    state.finished_trees.retain(|(older, _)| *older != chunk);
    state.finished_trees.push_back((chunk, built));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::test_world;
    use std::time::{Duration, Instant};

    fn world(terrain: Terrain, statics: Arc<Statics>) -> World {
        World {
            terrain,
            built_roads: Arc::new(LazyRoads::new(Vec::new())),
            trees: TreeEdits::default(),
            start: None,
            statics,
        }
    }

    fn wait_for<T>(mut poll: impl FnMut() -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(value) = poll() {
                return value;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "worker is stuck");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn edits_rebuild_only_the_windows_they_touch() {
        let workers = Workers::new();
        let mut terrain = test_world::terrain();
        let statics = Arc::new(Statics::default());
        workers.publish(world(terrain.snapshot(), Arc::clone(&statics)), None, &[]);
        workers.recentre([0.0, 0.0], 0);
        let mut seen = [0; LEVELS as usize];
        for _ in 0..LEVELS {
            seen[wait_for(|| workers.take_level()).level as usize] += 1;
        }
        assert_eq!(seen, [1; LEVELS as usize]);

        // 900 m out: beyond level 0, inside level 1 and everything coarser.
        terrain.apply_brush(
            sim::EditSource::PlayerBrush(1),
            [900.0, 0.0],
            20.0,
            4.0,
            sim::TerrainBrushMode::Raise,
            0.0,
        );
        let dirty = terrain.take_dirty_regions();
        workers.publish(world(terrain.snapshot(), Arc::clone(&statics)), Some(&dirty), &[]);
        for _ in 1..LEVELS {
            assert!(wait_for(|| workers.take_level()).level > 0);
        }
        std::thread::sleep(Duration::from_millis(50));
        assert!(workers.take_level().is_none());

        // Felling reaches only the levels that show it.
        let felled = [[-20.0, -20.0, 20.0, 20.0]];
        workers.publish(world(terrain.snapshot(), statics), Some(&[]), &felled);
        for _ in clipmap::FELLED_LEVEL..LEVELS {
            assert!(wait_for(|| workers.take_level()).level >= clipmap::FELLED_LEVEL);
        }
        std::thread::sleep(Duration::from_millis(50));
        assert!(workers.take_level().is_none());
    }

    #[test]
    fn repeated_tree_requests_give_one_current_answer() {
        let workers = Workers::new();
        let statics = Arc::new(Statics::default());
        workers.publish(world(test_world::terrain(), statics), None, &[]);
        for _ in 0..5 {
            workers.request_trees([-2, 1], 256.0);
        }
        let (chunk, trees) = wait_for(|| workers.take_trees());
        assert_eq!(chunk, [-2, 1]);
        assert!(trees.iter().any(|list| !list.is_empty()));
    }
}
