use crate::ids::{public_code, CitizenId, HouseholdId, IdKind, IdMap};
use crate::names;
use crate::random::stable_random;
use crate::roads::{RoadGrader, Roads};
use crate::terrain::Terrain;
use crate::tunables::Tunables;

mod inspect;
mod population;
mod road_edit;
mod routes;
mod tick;
pub use inspect::*;
pub use routes::*;
use population::*;

const EQ_STEP: f32 = 0.02;
const EVENT_INITIAL_EQ: u64 = 3;
const EVENT_EQ_TRIGGER: u64 = 4;
const EVENT_EQ_DRIFT: u64 = 5;
const EVENT_POP_GROWTH: u64 = 1;
const EVENT_POP_INTERVAL: u64 = 2;
const EVENT_DEATH_INTERVAL: u64 = 6;
const EVENT_DEATH_COUNT: u64 = 7;
const EVENT_DEATH_PICK: u64 = 8;
const EVENT_INITIAL_APTITUDE: u64 = 9;
const EVENT_GIVEN_NAME: u64 = 10;
const EVENT_SURNAME: u64 = 11;
const EVENT_GENDER: u64 = 12;
const EVENT_COUPLE_SHUFFLE: u64 = 13;
const EVENT_COUPLE_INTERVAL: u64 = 14;
const EVENT_INITIAL_POS_X: u64 = 17;
const EVENT_INITIAL_POS_Y: u64 = 18;
const EVENT_MOVE_KEY: u64 = 19;
// 20 is reserved: it was the event for picking a site.

pub const EVENT_SPAWN_AT_NODE: u64 = 21;
pub const EVENT_SPAWN_AT_NODE_END: u64 = 22;
pub const MAX_CIV_ID: u32 = 999_999_999;

/// A copy of the road graph taken before an edit.
pub struct RoadSnapshot(Roads);

pub struct Sim {
    pub world_seed: u64,
    pub tick_count: u64,

    pub food: i64,
    pub population_cap: u32,
    pub tunables: Tunables,

    pub civ_ids: Vec<CitizenId>,
    pub civ_eq: Vec<f32>,
    pub next_civ_id: u32,
    pub civ_native_born: Vec<bool>,
    pub civ_aptitude: Vec<f32>,
    pub civ_female: Vec<bool>,
    pub civ_surname_from: Vec<CitizenId>,
    pub civ_pos: Vec<[f32; 2]>,
    pub civ_base_eq: Vec<f32>,
    pub civ_household: Vec<HouseholdId>,
    pub household_ids: Vec<HouseholdId>,
    pub household_member_starts: Vec<u32>,
    pub household_member_ids: Vec<CitizenId>,
    pub next_household_id: u32,
    pub(crate) next_couple_tick: u64,
    pub(crate) next_growth_tick: u64,
    pub(crate) next_death_tick: u64,
    pub civ_target: Vec<[f32; 2]>,
    pub civ_route: Vec<CivRoute>,
    pub dead_civ_ids: Vec<CitizenId>,
    pub dead_civ_eq: Vec<f32>,
    pub dead_civ_death_tick: Vec<u64>,
    pub total_deaths: u64,
    /// Rows of the living, the dead and the households; see `rebuild_id_maps`.
    pub(crate) civ_rows: IdMap<CitizenId>,
    pub(crate) dead_rows: IdMap<CitizenId>,
    pub(crate) household_rows: IdMap<HouseholdId>,
    pub terrain: Terrain,
    pub roads: Roads,
    /// Trees the player planted or felled.
    pub forest: crate::forest::Forest,
    pub(crate) road_grader: RoadGrader,
}

impl Sim {
    pub fn new(world_seed: u64) -> Self {
        Self::new_with_tunables(world_seed, Tunables::default())
    }

    pub fn new_with_tunables(world_seed: u64, tunables: Tunables) -> Self {
        let mut sim = Self::new_world(world_seed, tunables, Terrain::default_world());

        let ext = sim.terrain.extent();
        let half_x = ((ext[2] - ext[0]) * 0.5).min(512.0);
        let half_z = ((ext[3] - ext[1]) * 0.5).min(512.0);
        let middle = [(ext[0] + ext[2]) * 0.5, (ext[1] + ext[3]) * 0.5];
        let road_z = middle[1] - half_z * 0.8;
        let entry = sim.roads.add_node([middle[0] - half_x + 20.0, road_z]);
        let exit = sim.roads.add_node([middle[0] + half_x - 20.0, road_z]);
        let _ = sim.roads.add_segment(entry, exit, 0);
        sim.sync_roads_terrain();

        for _ in 0..sim.tunables.starting_citizens {
            if sim.spawn_civ(false).is_none() {
                break;
            }
        }
        sim.bulk_form_couples(sim.tunables.initial_couple_percent);
        sim
    }

    /// An empty city on the given terrain: no roads and no citizens.
    pub fn new_world(world_seed: u64, tunables: Tunables, terrain: Terrain) -> Self {
        let mut sim = Sim {
            world_seed,
            tick_count: 0,
            food: tunables.starting_food,
            population_cap: tunables.default_cap,
            civ_ids: Vec::new(),
            civ_eq: Vec::new(),
            civ_native_born: Vec::new(),
            civ_aptitude: Vec::new(),
            civ_female: Vec::new(),
            civ_surname_from: Vec::new(),
            civ_base_eq: Vec::new(),
            next_civ_id: 0,
            next_growth_tick: 0,
            next_death_tick: 0,
            dead_civ_ids: Vec::new(),
            dead_civ_eq: Vec::new(),
            dead_civ_death_tick: Vec::new(),
            total_deaths: 0,
            civ_household: Vec::new(),
            civ_pos: Vec::new(),
            household_ids: Vec::new(),
            household_member_starts: vec![0],
            household_member_ids: Vec::new(),
            civ_target: Vec::new(),
            civ_route: Vec::new(),
            next_household_id: 0,
            next_couple_tick: 0,
            civ_rows: IdMap::default(),
            dead_rows: IdMap::default(),
            household_rows: IdMap::default(),
            terrain,
            roads: Roads::default(),
            forest: Default::default(),
            road_grader: RoadGrader::default(),
            tunables,
        };
        sim.next_growth_tick = sim.tick_count + sim.roll_growth_interval(sim.tick_count);
        sim.next_death_tick = sim.tick_count + sim.roll_death_interval(sim.tick_count);
        sim.next_couple_tick = sim.tick_count + sim.roll_couple_interval(sim.tick_count);
        sim.spawn_map_highways();
        sim
    }

    /// Row of a living citizen. Rows change when someone dies, so keep the id instead.
    pub fn row_of(&self, id: CitizenId) -> Option<usize> {
        self.civ_rows.get(id)
    }

    /// Makes the id maps again from the id columns, as after loading.
    pub fn rebuild_id_maps(&mut self) {
        self.civ_rows = IdMap::from_rows(&self.civ_ids);
        self.dead_rows = IdMap::from_rows(&self.dead_civ_ids);
        self.household_rows = IdMap::from_rows(&self.household_ids);
    }

    fn spawn_map_highways(&mut self) {
        let Some(map) = self.terrain.map().cloned() else {
            return;
        };
        let half = crate::highways::half_extent(&self.terrain);
        crate::highways::spawn(&mut self.roads, &map.roads, half);
        self.terrain.highways_built = self.roads.map_highways;
        if self.roads.map_highways {
            crate::highways::start::build(&mut self.roads, &mut self.terrain);
        }
        self.sync_roads_terrain();
    }
}

#[cfg(test)]
mod tests;
