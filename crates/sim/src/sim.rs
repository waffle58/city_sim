use crate::names;
use crate::random::stable_random;
use crate::roads::{RoadGrader, Roads};
use crate::terrain::Terrain;
//use crate::terrain::Terrain;
use crate::tunables::Tunables;
use serde::{Deserialize, Serialize};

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
const EVENT_PICK_SITE: u64 = 20;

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

    pub civ_ids: Vec<u32>,
    pub civ_eq: Vec<f32>,
    pub next_civ_id: u32,
    pub civ_native_born: Vec<bool>,
    pub civ_aptitude: Vec<f32>,
    pub civ_female: Vec<bool>,
    pub civ_surname_from: Vec<u32>,
    pub civ_pos: Vec<[f32; 2]>,
    pub civ_base_eq: Vec<f32>,
    pub civ_household: Vec<u32>,
    pub household_ids: Vec<u32>,
    pub household_member_starts: Vec<u32>,
    pub household_member_ids: Vec<u32>,
    pub next_household_id: u32,
    pub(crate) next_couple_tick: u64,
    pub(crate) next_growth_tick: u64,
    pub(crate) next_death_tick: u64,
    pub civ_target: Vec<[f32; 2]>,
    pub civ_route: Vec<CivRoute>,
    pub dead_civ_ids: Vec<u32>,
    pub dead_civ_eq: Vec<f32>,
    pub dead_civ_death_tick: Vec<u64>,
    pub total_deaths: u64,
    pub sites: Vec<Site>,
    pub next_site_id: u32,
    pub terrain: Terrain,
    pub roads: Roads,
    /// Trees the player planted or felled.
    pub forest: crate::forest::Forest,
    pub(crate) road_grader: RoadGrader,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Site {
    pub id: u32,
    pub pos: [f32; 2],
    pub kind: u8, // 0=residential, 1=commercial, 2=industrial, 3=service
}

fn quantize_eq(x: f32) -> f32 {
    (x * 100.0).round() / 100.0
}
fn triangular(u: f32, mode: f32) -> f32 {
    if u < mode {
        (u * mode).sqrt()
    } else {
        1.0 - ((1.0 - u) * (1.0 - mode)).sqrt()
    }
}

fn derive_gender(id: u32, seed: u64) -> bool {
    ((stable_random(id as u64, EVENT_GENDER, seed) >> 32) & 1) == 0
}

fn derive_given(id: u32, female: bool, seed: u64) -> &'static str {
    let list = if female {
        names::GIVEN_FEMALE
    } else {
        names::GIVEN_MALE
    };
    list[(stable_random(id as u64, EVENT_GIVEN_NAME, seed) as usize) % list.len()]
}

fn derive_surname(id: u32, seed: u64) -> &'static str {
    names::SURNAMES
        [(stable_random(id as u64, EVENT_SURNAME, seed) as usize) % names::SURNAMES.len()]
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
            sites: Vec::new(),
            next_site_id: 0,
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

    fn spawn_map_highways(&mut self) {
        let Some(map) = self.terrain.map().cloned() else {
            return;
        };
        let t = &self.terrain;
        let half = [t.cols, t.rows].map(|n| (n - 1) as f32 * t.cell_size * 0.5);
        crate::highways::spawn(&mut self.roads, &map.roads, half);
        self.terrain.highways_built = self.roads.map_highways;
        if self.roads.map_highways {
            crate::highways::start::build(&mut self.roads, &mut self.terrain);
        }
        self.sync_roads_terrain();
    }

    pub fn spawn_civ(&mut self, is_native: bool) -> Option<u32> {
        if self.next_civ_id > MAX_CIV_ID {
            return None;
        }
        let id = self.next_civ_id;
        self.next_civ_id += 1;

        // EQ floor 0.10; mode 0.35
        let r_eq = stable_random(id as u64, EVENT_INITIAL_EQ, self.world_seed);
        let raw_eq = (r_eq % 100) as f32 / 100.0;
        let eq = 0.10 + triangular(raw_eq, 0.35) * 0.90;

        // Aptitude mode 0.5
        let r_apt = stable_random(id as u64, EVENT_INITIAL_APTITUDE, self.world_seed);
        let raw_apt = (r_apt % 100) as f32 / 100.0;
        let aptitude = quantize_eq(triangular(raw_apt, 0.5));

        let eq_final = quantize_eq(eq);
        self.civ_eq.push(eq_final);
        self.civ_base_eq.push(eq_final);

        let female = derive_gender(id, self.world_seed);

        self.civ_ids.push(id);
        self.civ_native_born.push(is_native);
        self.civ_aptitude.push(aptitude);
        self.civ_female.push(female);
        let r_x = stable_random(id as u64, EVENT_INITIAL_POS_X, self.world_seed);
        let r_y = stable_random(id as u64, EVENT_INITIAL_POS_Y, self.world_seed);
        let px = (r_x % 20000) as f32 / 100.0 - 100.0;
        let py = (r_y % 20000) as f32 / 100.0 - 100.0;
        self.civ_pos.push([px, py]);
        self.civ_target.push([px, py]);
        self.civ_route.push(CivRoute::default());
        self.civ_surname_from.push(id);
        let h_id = self.create_household(id);
        self.civ_household.push(h_id);
        Some(id)
    }
    fn kill_civ(&mut self, idx: usize) {
        let civ_id = self.civ_ids[idx];
        let household_id = self.civ_household[idx];
        self.remove_member(household_id, civ_id);
        self.cull_household_if_empty(household_id);
        let id = self.civ_ids.swap_remove(idx);
        let eq = self.civ_eq.swap_remove(idx);
        self.civ_native_born.swap_remove(idx);
        self.civ_aptitude.swap_remove(idx);
        self.civ_female.swap_remove(idx);
        self.civ_household.swap_remove(idx); // was missing: desynced every column after a death
        self.dead_civ_ids.push(id);
        self.dead_civ_eq.push(eq);
        self.dead_civ_death_tick.push(self.tick_count);
        self.civ_base_eq.swap_remove(idx);
        self.civ_surname_from.swap_remove(idx);
        self.civ_pos.swap_remove(idx);
        self.civ_target.swap_remove(idx);
        self.civ_route.swap_remove(idx);
        self.total_deaths += 1;
        self.cull_dead();
    }
    fn move_civs(&mut self, dt: f32) {
        const SPEED: f32 = 8.0;
        const ARRIVE: f32 = 1.0;

        let n = self.civ_ids.len();
        for i in 0..n {
            // Route-following branch: precomputed path is active.
            if !self.civ_route[i].positions.is_empty() {
                let step = SPEED * dt;
                self.civ_route[i].progress += step;
                let total = *self.civ_route[i].cum_dist.last().unwrap_or(&0.0);
                if self.civ_route[i].progress >= total {
                    self.civ_route[i] = CivRoute::default();
                } else {
                    self.civ_pos[i] = self.interpolate_route_position(i);
                }
                continue;
            }

            // Straight-line branch: no route (off-road, or destination off-road).
            let pos = self.civ_pos[i];
            let target = self.civ_target[i];
            let dx = target[0] - pos[0];
            let dy = target[1] - pos[1];
            let dist = (dx * dx + dy * dy).sqrt();

            if dist < ARRIVE {
                // Pick new target.
                let key = stable_random(self.civ_ids[i] as u64, EVENT_MOVE_KEY, self.world_seed)
                    ^ self.tick_count;
                if !self.sites.is_empty() {
                    let r = stable_random(key, EVENT_PICK_SITE, self.world_seed);
                    self.civ_target[i] = self.sites[(r as usize) % self.sites.len()].pos;
                } else {
                    let r_x = stable_random(key, EVENT_INITIAL_POS_X, self.world_seed);
                    let r_y = stable_random(key, EVENT_INITIAL_POS_Y, self.world_seed);
                    self.civ_target[i] = [
                        (r_x % 20000) as f32 / 100.0 - 100.0,
                        (r_y % 20000) as f32 / 100.0 - 100.0,
                    ];
                }
                // Try to use the road network.
                self.assign_route(i);
            } else {
                let step = (SPEED * dt).min(dist);
                self.civ_pos[i] = [pos[0] + dx / dist * step, pos[1] + dy / dist * step];
            }
        }
    }
    pub fn civ_count(&self) -> u32 {
        self.civ_ids.len() as u32
    }
    fn cull_dead(&mut self) {
        let cap = self.tunables.max_dead_retained as usize;
        if cap == 0 || self.dead_civ_ids.len() <= cap {
            return;
        }
        let trim = (cap / 10).max(1);
        self.dead_civ_ids.drain(0..trim);
        self.dead_civ_eq.drain(0..trim);
        self.dead_civ_death_tick.drain(0..trim);
    }
    fn create_household(&mut self, civ_id: u32) -> u32 {
        let h_id = self.next_household_id;
        self.next_household_id += 1;
        self.household_ids.push(h_id);
        self.household_member_ids.push(civ_id);
        self.household_member_starts
            .push(self.household_member_ids.len() as u32);
        h_id
    }
    fn add_member(&mut self, household_id: u32, civ_id: u32) {
        let Some(h_idx) = self.household_ids.iter().position(|&h| h == household_id) else {
            return;
        };
        let insert_pos = self.household_member_starts[h_idx + 1] as usize;
        self.household_member_ids.insert(insert_pos, civ_id);
        for i in (h_idx + 1)..self.household_member_starts.len() {
            self.household_member_starts[i] += 1;
        }
    }
    fn remove_member(&mut self, household_id: u32, civ_id: u32) {
        let Some(h_idx) = self.household_ids.iter().position(|&h| h == household_id) else {
            return;
        };
        let start = self.household_member_starts[h_idx] as usize;
        let end = self.household_member_starts[h_idx + 1] as usize;
        let Some(offset) = self.household_member_ids[start..end]
            .iter()
            .position(|&x| x == civ_id)
        else {
            return;
        };
        self.household_member_ids.remove(start + offset);
        for i in (h_idx + 1)..self.household_member_starts.len() {
            self.household_member_starts[i] -= 1;
        }
    }
    fn cull_household_if_empty(&mut self, household_id: u32) {
        let Some(h_idx) = self.household_ids.iter().position(|&h| h == household_id) else {
            return;
        };
        if self.household_member_starts[h_idx + 1] > self.household_member_starts[h_idx] {
            return; // has members, keep
        }
        self.household_ids.remove(h_idx);
        self.household_member_starts.remove(h_idx);
    }
    fn roll_death_victim(&self, kill_idx: u32) -> Option<usize> {
        let n = self.civ_ids.len();
        if n == 0 {
            return None;
        }
        let key = (kill_idx as u64) ^ (self.tick_count << 8);
        let r = stable_random(key, EVENT_DEATH_PICK, self.world_seed);
        Some((r as usize) % n)
    }

    fn roll_growth_interval(&self, at_tick: u64) -> u64 {
        let r = stable_random(at_tick, EVENT_POP_INTERVAL, self.world_seed);
        let span = self
            .tunables
            .max_growth_interval
            .saturating_sub(self.tunables.min_growth_interval)
            .saturating_add(1)
            .max(1);
        self.tunables.min_growth_interval + r % span
    }

    fn roll_death_interval(&self, at_tick: u64) -> u64 {
        let r = stable_random(at_tick, EVENT_DEATH_INTERVAL, self.world_seed);
        let span = self
            .tunables
            .max_death_interval
            .saturating_sub(self.tunables.min_death_interval)
            .saturating_add(1)
            .max(1);
        self.tunables.min_death_interval + r % span
    }

    pub fn tick(&mut self) -> (u32, u32) {
        crate::profile_scope!("Rust/sim.tick");
        self.tick_count += 1;
        let mut died = 0u32;
        let dt = (1.0 / crate::TICKS_PER_SECOND) as f32;
        self.move_civs(dt);
        if self.tunables.sim_events_enabled == 0 {
            return (0, died);
        }

        for i in 0..self.civ_ids.len() {
            let key = (self.civ_ids[i] as u64) ^ (self.tick_count << 32);

            if stable_random(key, EVENT_EQ_TRIGGER, self.world_seed)
                % self.tunables.eq_drift_period.max(1)
                != 0
            {
                continue;
            }

            let roll = stable_random(key, EVENT_EQ_DRIFT, self.world_seed) % 3;
            let delta = match roll {
                0 => -EQ_STEP,
                1 => 0.0,
                _ => EQ_STEP,
            };

            // Pull toward baseline
            let pull = (self.civ_base_eq[i] - self.civ_eq[i]) * 0.05;
            self.civ_eq[i] = quantize_eq((self.civ_eq[i] + delta + pull).clamp(0.0, 1.0));
        }
        if self.tick_count >= self.next_couple_tick {
            self.next_couple_tick = self.tick_count + self.roll_couple_interval(self.tick_count);
            self.bulk_form_couples(self.tunables.couple_rate_percent);
        }
        if self.tick_count >= self.next_death_tick {
            self.next_death_tick = self.tick_count + self.roll_death_interval(self.tick_count);
            let r = stable_random(self.tick_count, EVENT_DEATH_COUNT, self.world_seed);
            let kills = (r % (self.tunables.max_death as u64 + 1)) as u32;
            for kill_idx in 0..kills {
                if let Some(victim) = self.roll_death_victim(kill_idx) {
                    self.kill_civ(victim);
                    died += 1;
                }
            }
        }

        if self.tick_count < self.next_growth_tick {
            return (0, died);
        }
        self.next_growth_tick = self.tick_count + self.roll_growth_interval(self.tick_count);

        let alive = self.civ_ids.len() as u32;
        if alive >= self.population_cap {
            return (0, died);
        }

        let r = stable_random(self.tick_count, EVENT_POP_GROWTH, self.world_seed);
        let wanted = (r % (self.tunables.max_growth as u64 + 1)) as u32;
        let room = self.population_cap - alive;
        let affordable = if self.food <= 0 || self.tunables.food_per_spawn <= 0 {
            0
        } else {
            (self.food / self.tunables.food_per_spawn) as u32
        };
        let actual = wanted.min(room).min(affordable);

        let mut spawned = 0;
        for _ in 0..actual {
            if self.spawn_civ(true).is_none() {
                break;
            }
            spawned += 1;
        }
        self.food -= (spawned as i64) * self.tunables.food_per_spawn;
        (spawned, died)
    }

    pub fn civs(&self) -> u32 {
        self.civ_ids.len() as u32
    }
    pub fn civ_pos_at(&self, i: usize) -> [f32; 2] {
        self.civ_pos[i]
    }
    pub fn dead_civs(&self) -> u32 {
        self.dead_civ_ids.len() as u32
    }
    pub fn female_count(&self) -> u32 {
        self.civ_female.iter().filter(|&&f| f).count() as u32
    }

    pub fn male_count(&self) -> u32 {
        self.civ_female.len() as u32 - self.female_count()
    }
    pub fn households(&self) -> u32 {
        self.household_ids.len() as u32
    }
    pub fn household_member_count(&self, household_id: u32) -> u32 {
        let Some(h_idx) = self.household_ids.iter().position(|&h| h == household_id) else {
            return 0;
        };
        self.household_member_starts[h_idx + 1] - self.household_member_starts[h_idx]
    }
    pub fn household_eq_mean(&self, household_id: u32) -> f32 {
        let Some(h_idx) = self.household_ids.iter().position(|&h| h == household_id) else {
            return 0.0;
        };
        let start = self.household_member_starts[h_idx] as usize;
        let end = self.household_member_starts[h_idx + 1] as usize;
        if end <= start {
            return 0.0;
        }
        let sum: f32 = self.household_member_ids[start..end]
            .iter()
            .map(|&civ_id| {
                self.civ_ids
                    .iter()
                    .position(|&c| c == civ_id)
                    .map(|i| self.civ_eq[i])
                    .unwrap_or(0.0)
            })
            .sum();
        sum / (end - start) as f32
    }
    pub fn civ_household_of(&self, civ_id: u32) -> Option<u32> {
        self.civ_ids
            .iter()
            .position(|&c| c == civ_id)
            .map(|i| self.civ_household[i])
    }
    pub fn household_members(&self, household_id: u32) -> Vec<u32> {
        let Some(h_idx) = self.household_ids.iter().position(|&h| h == household_id) else {
            return Vec::new();
        };
        let start = self.household_member_starts[h_idx] as usize;
        let end = self.household_member_starts[h_idx + 1] as usize;
        self.household_member_ids[start..end].to_vec()
    }
    pub fn check_invariants(&self) {
        let n = self.civ_ids.len();
        assert_eq!(self.civ_eq.len(), n, "civ_eq length");
        assert_eq!(self.civ_base_eq.len(), n, "civ_base_eq length");
        assert_eq!(self.civ_native_born.len(), n, "civ_native_born length");
        assert_eq!(self.civ_aptitude.len(), n, "civ_aptitude length");
        assert_eq!(self.civ_female.len(), n, "civ_female length");
        assert_eq!(self.civ_surname_from.len(), n, "civ_surname_from length");
        assert_eq!(self.civ_pos.len(), n, "civ_pos length");
        assert_eq!(self.civ_target.len(), n, "civ_target length");
        assert_eq!(self.civ_route.len(), n, "civ_route length");
        assert_eq!(self.civ_household.len(), n, "civ_household length");
        assert_eq!(
            self.dead_civ_ids.len(),
            self.dead_civ_eq.len(),
            "dead eq length"
        );
        assert_eq!(
            self.dead_civ_ids.len(),
            self.dead_civ_death_tick.len(),
            "dead tick length"
        );
        for i in 0..n {
            let h = self.civ_household[i];
            assert!(
                self.household_members(h).contains(&self.civ_ids[i]),
                "civ {} is not a member of its household {}",
                self.civ_ids[i],
                h
            );
        }
    }
    pub fn sync_roads_terrain(&mut self) {
        self.road_grader.sync(&self.roads, &mut self.terrain);
    }
    pub fn site_count(&self) -> u32 {
        self.sites.len() as u32
    }
    pub fn site(&self, i: usize) -> Site {
        self.sites[i]
    }

    fn roll_couple_interval(&self, at_tick: u64) -> u64 {
        let span = self
            .tunables
            .max_couple_interval
            .saturating_sub(self.tunables.min_couple_interval)
            .saturating_add(1)
            .max(1);
        let r = stable_random(at_tick, EVENT_COUPLE_INTERVAL, self.world_seed);
        self.tunables.min_couple_interval + r % span
    }
    fn form_couple(&mut self, male_id: u32, female_id: u32) {
        let Some(m_idx) = self.civ_ids.iter().position(|&c| c == male_id) else {
            return;
        };
        let Some(f_idx) = self.civ_ids.iter().position(|&c| c == female_id) else {
            return;
        };
        let male_h = self.civ_household[m_idx];
        let female_h = self.civ_household[f_idx];
        if male_h == female_h {
            return;
        } // already together
        self.remove_member(female_h, female_id);
        self.add_member(male_h, female_id);
        self.civ_household[f_idx] = male_h;
        self.cull_household_if_empty(female_h);
        let head_surname = self.civ_surname_from[m_idx];
        self.civ_surname_from[f_idx] = head_surname;
    }
    fn bulk_form_couples(&mut self, percent: u32) {
        if self.civ_ids.len() < 2 || percent == 0 {
            return;
        }
        let mut single_males: Vec<u32> = Vec::new();
        let mut single_females: Vec<u32> = Vec::new();
        for i in 0..self.civ_ids.len() {
            let h = self.civ_household[i];
            if self.household_member_count(h) != 1 {
                continue;
            }
            if self.civ_female[i] {
                single_females.push(self.civ_ids[i]);
            } else {
                single_males.push(self.civ_ids[i]);
            }
        }
        let possible = single_males.len().min(single_females.len());
        if possible == 0 {
            return;
        }
        let target = ((possible as f32) * percent as f32 / 100.0).ceil() as usize;
        if target == 0 {
            return;
        }
        single_males
            .sort_by_key(|&id| stable_random(id as u64, EVENT_COUPLE_SHUFFLE, self.world_seed));
        single_females
            .sort_by_key(|&id| stable_random(id as u64, EVENT_COUPLE_SHUFFLE, self.world_seed));
        for i in 0..target {
            self.form_couple(single_males[i], single_females[i]);
        }
    }
    pub fn total_deaths(&self) -> u64 {
        self.total_deaths
    }
    pub fn add_food(&mut self, amount: i64) {
        self.food += amount;
    }
    pub fn spawn_n(&mut self, n: u32) {
        for _ in 0..n {
            if self.spawn_civ(false).is_none() {
                break;
            }
        }
    }
    pub fn set_cap(&mut self, cap: u32) {
        self.population_cap = cap;
    }
    pub fn civ(&self, i: usize) -> Civ {
        Civ {
            id: self.civ_ids[i],
            eq: self.civ_eq[i],
        }
    }
    pub fn dead_civ(&self, i: usize) -> DeadCiv {
        DeadCiv {
            id: self.dead_civ_ids[i],
            eq: self.dead_civ_eq[i],
            death_tick: self.dead_civ_death_tick[i],
        }
    }
    pub fn civ_id_display(&self, i: usize) -> String {
        format!("{:09}", self.civ_ids[i])
    }
    pub fn dead_civ_id_display(&self, i: usize) -> String {
        format!("{:09}", self.dead_civ_ids[i])
    }
    pub fn find_by_id(&self, id: u32) -> Option<InspectView> {
        if let Some(i) = self.civ_ids.iter().position(|&c| c == id) {
            let female = self.civ_female[i];
            return Some(InspectView {
                id,
                alive: true,
                death_tick: None,
                female,
                native_born: self.civ_native_born[i],
                eq: self.civ_eq[i],
                aptitude: self.civ_aptitude[i],
                given_name: derive_given(id, female, self.world_seed),
                surname: derive_surname(self.civ_surname_from[i], self.world_seed),
                birth_surname: derive_surname(id, self.world_seed),
            });
        }
        if let Some(i) = self.dead_civ_ids.iter().position(|&c| c == id) {
            let female = derive_gender(id, self.world_seed);
            return Some(InspectView {
                id,
                alive: false,
                death_tick: Some(self.dead_civ_death_tick[i]),
                female,
                native_born: false,
                eq: self.dead_civ_eq[i],
                aptitude: f32::NAN,
                given_name: derive_given(id, female, self.world_seed),
                surname: derive_surname(id, self.world_seed),
                birth_surname: derive_surname(id, self.world_seed),
            });
        }
        None
    }
    pub fn population_stats(&self) -> PopStats {
        let n = self.civ_ids.len();
        if n == 0 {
            return PopStats {
                total: 0,
                female: 0,
                male: 0,
                eq_mean: 0.0,
                eq_min: 0.0,
                eq_max: 0.0,
                eq_mode: 0.0,
                aptitude_mean: 0.0,
                aptitude_min: 0.0,
                aptitude_max: 0.0,
                aptitude_mode: 0.0,
            };
        }

        let mut female: u32 = 0;
        let mut eq_sum: f64 = 0.0;
        let mut eq_min = f32::INFINITY;
        let mut eq_max = f32::NEG_INFINITY;
        let mut eq_buckets = [0u32; 101];

        let mut apt_sum: f64 = 0.0;
        let mut apt_min = f32::INFINITY;
        let mut apt_max = f32::NEG_INFINITY;
        let mut apt_buckets = [0u32; 101];

        for i in 0..n {
            if self.civ_female[i] {
                female += 1;
            }

            let eq = self.civ_eq[i];
            eq_sum += eq as f64;
            if eq < eq_min {
                eq_min = eq;
            }
            if eq > eq_max {
                eq_max = eq;
            }
            eq_buckets[((eq * 100.0).round() as usize).min(100)] += 1;

            let apt = self.civ_aptitude[i];
            apt_sum += apt as f64;
            if apt < apt_min {
                apt_min = apt;
            }
            if apt > apt_max {
                apt_max = apt;
            }
            apt_buckets[((apt * 100.0).round() as usize).min(100)] += 1;
        }

        let eq_mode_bucket = eq_buckets
            .iter()
            .enumerate()
            .max_by_key(|(_, &c)| c)
            .map(|(i, _)| i)
            .unwrap_or(0);
        let apt_mode_bucket = apt_buckets
            .iter()
            .enumerate()
            .max_by_key(|(_, &c)| c)
            .map(|(i, _)| i)
            .unwrap_or(0);

        PopStats {
            total: n as u32,
            female,
            male: n as u32 - female,
            eq_mean: (eq_sum / n as f64) as f32,
            eq_min,
            eq_max,
            eq_mode: eq_mode_bucket as f32 / 100.0,
            aptitude_mean: (apt_sum / n as f64) as f32,
            aptitude_min: apt_min,
            aptitude_max: apt_max,
            aptitude_mode: apt_mode_bucket as f32 / 100.0,
        }
    }
    /// Add a road node at sim position `pos`. Returns the new node id (== index).
    /// Cheap; no sync needed since nodes alone change no terrain.
    fn invalidate_road_routes(&mut self) {
        for route in &mut self.civ_route {
            *route = CivRoute::default();
        }
    }

    pub fn update_road_profile(
        &mut self,
        id: u32,
        profile: crate::roads::RoadProfile,
    ) -> Result<(), String> {
        self.roads.update_profile(id, profile)?;
        self.invalidate_road_routes();
        self.sync_roads_terrain();
        Ok(())
    }

    pub fn set_road_segment_profile(&mut self, segment_id: u32, profile_id: u32) -> bool {
        let changed = self.roads.set_segment_profile(segment_id, profile_id);
        if changed {
            self.invalidate_road_routes();
            self.sync_roads_terrain();
        }
        changed
    }

    /// The road graph as it is now, for undo.
    pub fn snapshot_roads(&self) -> RoadSnapshot {
        RoadSnapshot(self.roads.clone())
    }

    /// Put the road graph back. Road types made since the snapshot are kept.
    pub fn restore_roads(&mut self, snapshot: &RoadSnapshot) {
        self.roads.restore(&snapshot.0);
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
    }

    pub fn add_road_node(&mut self, pos: [f32; 2]) -> u32 {
        self.roads.add_node(pos)
    }

    /// Abandon a road placement: rejoin roads it split and drop unused nodes.
    pub fn cancel_road_nodes(&mut self, node_ids: &[u32]) -> u32 {
        let geometry_revision = self.roads.geometry_revision;
        let removed = self.roads.cancel_nodes(node_ids);
        if self.roads.geometry_revision != geometry_revision {
            for r in &mut self.civ_route {
                *r = CivRoute::default();
            }
            self.sync_roads_terrain();
        }
        removed
    }

    /// Add a straight road segment between two existing nodes.
    /// Calls `sync_roads_terrain` so Follow roads carve their terrain corridor.
    pub fn add_road_segment(&mut self, a: u32, b: u32, profile_id: u32) -> Result<u32, String> {
        let id = self.roads.add_segment(a, b, profile_id)?;
        self.sync_roads_terrain();
        Ok(id)
    }
    pub fn add_road_segment_auto(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
    ) -> Result<Vec<u32>, String> {
        let ids = self.roads.add_segment_auto_over(
            a,
            b,
            profile_id,
            None,
            crate::roads::ElevationMode::Follow, Some(&self.terrain),
        )?;
        self.sync_roads_terrain();
        Ok(ids)
    }

    /// A road at fixed heights (metres): a bridge or a raised road.
    pub fn add_elevated_road(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        curve: Option<crate::roads::CurveType>,
        heights: [f32; 2],
    ) -> Result<Vec<u32>, String> {
        let position = |id| self.roads.nodes.iter().find(|n| n.id == id).map(|n| n.pos);
        // The road graph reports unknown node ids itself.
        if let (Some(from), Some(to)) = (position(a), position(b)) {
            if let Some(reason) =
                self.road_refusal(from, to, profile_id, curve.as_ref(), Some(heights))
            {
                return Err(reason);
            }
        }
        let elevation = crate::roads::ElevationMode::Fixed {
            a: heights[0],
            b: heights[1],
        };
        let terrain = Some(&self.terrain);
        let ids = self
            .roads
            .add_segment_auto_over(a, b, profile_id, curve, elevation, terrain)?;
        self.sync_roads_terrain();
        Ok(ids)
    }

    /// Why the player may not build this road, if they may not. `heights` is
    /// `None` for a road that follows the ground. Default and map roads are
    /// not drawn by the player and skip this.
    pub fn road_refusal(
        &self,
        from: [f32; 2],
        to: [f32; 2],
        profile_id: u32,
        curve: Option<&crate::roads::CurveType>,
        heights: Option<[f32; 2]>,
    ) -> Option<String> {
        let profile = self.roads.get_profile(profile_id)?;
        if let Some(heights) = heights {
            if !heights.iter().all(|height| height.is_finite()) {
                return Some("The road has no valid height".into());
            }
            let length = crate::roads::path_length(from, to, curve);
            if (heights[1] - heights[0]).abs() > (profile.max_grade() + 0.002) * length {
                return Some(format!(
                    "Too steep for {}: {:.0} % at most",
                    profile.name,
                    profile.max_grade() * 100.0
                ));
            }
            if self.roads.steps_at_crossing(from, to, curve, heights, &self.terrain) {
                return Some(
                    "Too close to the raised road it crosses: raise the road to pass over, or end it there to join"
                        .into(),
                );
            }
        }
        self.roads
            .undercuts(from, to, profile, curve, heights, &self.terrain)
            .then(|| "Cannot pass under a road: build the lower road first, then bridge over it".into())
    }

    pub fn add_road_segment_curved_auto(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl_a: [f32; 2],
        ctrl_b: [f32; 2],
    ) -> Result<Vec<u32>, String> {
        let ids = self.roads.add_segment_auto_over(
            a,
            b,
            profile_id,
            Some(crate::roads::CurveType::CubicBezier { ctrl_a, ctrl_b }),
            crate::roads::ElevationMode::Follow, Some(&self.terrain),
        )?;
        self.sync_roads_terrain();
        Ok(ids)
    }

    pub fn add_road_segment_quadratic_auto(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl: [f32; 2],
    ) -> Result<Vec<u32>, String> {
        let ids = self.roads.add_segment_auto_over(
            a,
            b,
            profile_id,
            Some(crate::roads::CurveType::QuadraticBezier { ctrl }),
            crate::roads::ElevationMode::Follow, Some(&self.terrain),
        )?;
        self.sync_roads_terrain();
        Ok(ids)
    }
    pub fn add_road_segment_arc_auto(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        through: [f32; 2],
    ) -> Result<Vec<u32>, String> {
        let start = self
            .roads
            .get_node(a)
            .ok_or_else(|| format!("unknown node {}", a))?
            .pos;
        let end = self
            .roads
            .get_node(b)
            .ok_or_else(|| format!("unknown node {}", b))?
            .pos;
        let curve = crate::roads::Roads::circular_arc_curve(start, end, through)
            .ok_or_else(|| "arc control point must form a non-degenerate circle".to_string())?;
        let ids = self.roads.add_segment_auto_over(
            a,
            b,
            profile_id,
            Some(curve),
            crate::roads::ElevationMode::Follow, Some(&self.terrain),
        )?;
        self.sync_roads_terrain();
        Ok(ids)
    }
    /// Add a cubic-Bézier curved segment. Same sync contract as `add_road_segment`.
    pub fn add_road_segment_curved(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl_a: [f32; 2],
        ctrl_b: [f32; 2],
    ) -> Result<u32, String> {
        let id = self
            .roads
            .add_curved_segment(a, b, profile_id, ctrl_a, ctrl_b)?;
        self.sync_roads_terrain();
        Ok(id)
    }
    pub fn split_road_segment(&mut self, seg_id: u32, d: f32) -> Option<u32> {
        match self.roads.split_segment(seg_id, d) {
            Ok((new_node, _new_seg)) => {
                // Route invalidation: existing routes reference the old segment
                // as a direct edge between two nodes. After split, that edge
                // doesn't exist. Clear routes so citizens recompute on next arrival.
                for r in &mut self.civ_route {
                    *r = CivRoute::default();
                }
                self.sync_roads_terrain();
                Some(new_node)
            }
            Err(_) => None,
        }
    }
    fn nearest_road_node(&self, pos: [f32; 2]) -> Option<u32> {
        if self.roads.nodes.is_empty() {
            return None;
        }
        let mut best = None;
        let mut best_sq = f32::MAX;
        for node in &self.roads.nodes {
            let dx = node.pos[0] - pos[0];
            let dy = node.pos[1] - pos[1];
            let sq = dx * dx + dy * dy;
            if sq < best_sq {
                best_sq = sq;
                best = Some(node.id);
            }
        }
        best
    }

    fn seg_direction(&self, seg_id: u32, from_a: bool) -> [f32; 2] {
        let Some(seg) = self.roads.get_segment(seg_id) else {
            return [1.0, 0.0];
        };
        let Some(a) = self.roads.get_node(seg.a) else {
            return [1.0, 0.0];
        };
        let Some(b) = self.roads.get_node(seg.b) else {
            return [1.0, 0.0];
        };
        let pa = a.pos;
        let pb = b.pos;
        let dx = pb[0] - pa[0];
        let dy = pb[1] - pa[1];
        let l = (dx * dx + dy * dy).sqrt();
        let dir = if l > 1e-6 {
            [dx / l, dy / l]
        } else {
            [1.0, 0.0]
        };
        if from_a {
            dir
        } else {
            [-dir[0], -dir[1]]
        }
    }
    pub fn assign_route(&mut self, i: usize) {
        const ROAD_SNAP_RADIUS: f32 = 15.0;
        let pos = self.civ_pos[i];
        let target = self.civ_target[i];
        let Some(start_node) = self.nearest_road_node(pos) else {
            return;
        };
        let Some(start_pos) = self.roads.get_node(start_node).map(|node| node.pos) else {
            return;
        };
        let d2s = ((start_pos[0] - pos[0]).powi(2) + (start_pos[1] - pos[1]).powi(2)).sqrt();
        if d2s > ROAD_SNAP_RADIUS {
            return;
        }
        let Some(end_node) = self.nearest_road_node(target) else {
            return;
        };
        let Some(node_path) =
            crate::pathfinding::find_path(&self.roads, &self.terrain, start_node, end_node)
        else {
            return;
        };
        if node_path.len() < 2 {
            return;
        }

        let positions = self.sample_route(&node_path);
        if positions.len() < 2 {
            return;
        }

        let mut cum_dist = Vec::with_capacity(positions.len());
        cum_dist.push(0.0);
        for k in 1..positions.len() {
            let dx = positions[k][0] - positions[k - 1][0];
            let dy = positions[k][1] - positions[k - 1][1];
            cum_dist.push(cum_dist[k - 1] + (dx * dx + dy * dy).sqrt());
        }
        self.civ_route[i] = CivRoute {
            positions,
            cum_dist,
            progress: 0.0,
        };
    }
    /// Segment to use for routing between two adjacent nodes. When multiple
    /// segments connect the same pair (multiedge), pick the cheapest by
    /// `segment_cost` so rendering matches what pathfinding selected.
    fn route_segment(&self, a: u32, b: u32) -> Option<u32> {
        self.roads
            .neighbors(a)
            .into_iter()
            .filter(|&(node, segment)| node == b && self.roads.can_traverse(segment, a, b))
            .min_by_key(|&(_, segment)| {
                crate::pathfinding::segment_cost(segment, &self.roads, &self.terrain)
            })
            .map(|(_, segment)| segment)
    }

    /// Sample along a node sequence: sidewalk positions per segment, with cubic
    /// Bézier corner-cutting at each turn so pedestrians don't visually "V" at
    /// intersections.
    fn sample_route(&self, node_path: &[u32]) -> Vec<[f32; 2]> {
        const SAMPLE_STEP: f32 = 2.0;
        const TURN_SAMPLES: usize = 4;

        let mut positions: Vec<[f32; 2]> = Vec::new();
        let mut prev_seg_id: Option<u32> = None;
        let mut prev_from_a: bool = true;

        for i in 0..node_path.len() - 1 {
            let a = node_path[i];
            let b = node_path[i + 1];
            let Some(seg_id) = self.route_segment(a, b) else {
                continue;
            };
            let Some(seg) = self.roads.get_segment(seg_id) else {
                continue;
            };
            let from_a = seg.a == a;
            let side = self.roads.sidewalk_side_for_segment(seg_id, from_a);

            let n = ((seg.length / SAMPLE_STEP).ceil() as i32).max(1) as usize;
            let seg_samples: Vec<[f32; 2]> = (0..=n)
                .map(|j| {
                    let d_from_start = seg.length * (j as f32) / (n as f32);
                    let d_from_a = if from_a {
                        d_from_start
                    } else {
                        seg.length - d_from_start
                    };
                    self.roads.sidewalk_point(seg_id, side, d_from_a)
                })
                .collect();

            if positions.is_empty() {
                positions.extend(seg_samples);
            } else {
                let prev_end = *positions.last().unwrap();
                let next_start = seg_samples[0];
                let start_tangent = self.seg_direction(prev_seg_id.unwrap(), prev_from_a);
                let end_tangent = self.seg_direction(seg_id, from_a);
                let turn = self.bezier_turn_cubic(
                    prev_end,
                    start_tangent,
                    next_start,
                    end_tangent,
                    TURN_SAMPLES,
                );
                positions.extend(turn);
                positions.extend(seg_samples.iter().skip(1));
            }

            prev_seg_id = Some(seg_id);
            prev_from_a = from_a;
        }
        positions
    }

    /// Cubic Bézier with tangent-matched control points — C1 continuous with
    /// both adjacent segments, so no "V" at corners. Turn radius is 3 sim units.
    fn bezier_turn_cubic(
        &self,
        start: [f32; 2],
        start_tangent: [f32; 2],
        end: [f32; 2],
        end_tangent: [f32; 2],
        n: usize,
    ) -> Vec<[f32; 2]> {
        let d = 3.0;
        let p0 = start;
        let p1 = [
            start[0] + start_tangent[0] * d,
            start[1] + start_tangent[1] * d,
        ];
        let p2 = [end[0] - end_tangent[0] * d, end[1] - end_tangent[1] * d];
        let p3 = end;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let t = (i + 1) as f32 / (n + 1) as f32;
            let mt = 1.0 - t;
            let mt2 = mt * mt;
            let t2 = t * t;
            let mt3 = mt2 * mt;
            let t3 = t2 * t;
            let c = |a: f32, b: f32, c: f32, d: f32| -> f32 {
                mt3 * a + 3.0 * mt2 * t * b + 3.0 * mt * t2 * c + t3 * d
            };
            out.push([c(p0[0], p1[0], p2[0], p3[0]), c(p0[1], p1[1], p2[1], p3[1])]);
        }
        out
    }
    pub fn add_road_segment_quadratic(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl: [f32; 2],
    ) -> Result<u32, String> {
        let id = self.roads.add_quadratic_segment(a, b, profile_id, ctrl)?;
        self.sync_roads_terrain();
        Ok(id)
    }
    pub fn add_road_segment_arc(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        through: [f32; 2],
    ) -> Result<u32, String> {
        let id = self.roads.add_arc_segment(a, b, profile_id, through)?;
        self.sync_roads_terrain();
        Ok(id)
    }
    fn interpolate_route_position(&self, i: usize) -> [f32; 2] {
        let route = &self.civ_route[i];
        let p = route.progress;
        if route.positions.is_empty() {
            return self.civ_pos[i];
        }
        if route.positions.len() == 1 {
            return route.positions[0];
        }
        let idx = route.cum_dist.partition_point(|&d| d <= p);
        if idx == 0 {
            return route.positions[0];
        }
        if idx >= route.positions.len() {
            return *route.positions.last().unwrap();
        }
        let d0 = route.cum_dist[idx - 1];
        let d1 = route.cum_dist[idx];
        let t = if (d1 - d0).abs() > 1e-6 {
            (p - d0) / (d1 - d0)
        } else {
            0.0
        };
        let p0 = route.positions[idx - 1];
        let p1 = route.positions[idx];
        [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t]
    }
    pub fn delete_road_segment(&mut self, seg_id: u32) -> bool {
        if !self.roads.delete_segment(seg_id) {
            return false;
        }
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
        true
    }

    pub fn delete_road_node(&mut self, node_id: u32) -> bool {
        if !self.roads.delete_node(node_id) {
            return false;
        }
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
        true
    }

    pub fn move_road_node(&mut self, node_id: u32, new_pos: [f32; 2]) -> bool {
        if !self.roads.move_node(node_id, new_pos) {
            return false;
        }
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
        true
    }

    pub fn move_road_nodes(&mut self, moves: &[(u32, [f32; 2])]) -> u32 {
        let n = self.roads.move_nodes(moves);
        if n > 0 {
            for r in &mut self.civ_route {
                *r = CivRoute::default();
            }
            self.sync_roads_terrain();
        }
        n
    }

    pub fn drag_road_segment_to(&mut self, seg_id: u32, t0: f32, new_pos: [f32; 2]) -> bool {
        if !self.roads.drag_straight_segment_to(seg_id, t0, new_pos) {
            return false;
        }
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
        true
    }

    pub fn set_road_segment_curve_control(
        &mut self,
        seg_id: u32,
        control_index: usize,
        position: [f32; 2],
    ) -> bool {
        if !self
            .roads
            .set_segment_curve_control(seg_id, control_index, position)
        {
            return false;
        }
        for route in &mut self.civ_route {
            *route = CivRoute::default();
        }
        self.sync_roads_terrain();
        true
    }

    pub fn split_road_segment_at_pos(&mut self, pos: [f32; 2], radius: f32) -> Option<(u32, u32)> {
        let (seg_id, d, _) = self.roads.closest_segment(pos, radius)?;
        let result = self.roads.split_segment(seg_id, d).ok()?;
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
        Some(result)
    }
    /// Spawn a citizen at a specific road node's position. Returns the new civ's id.
    pub fn spawn_civ_at_node(&mut self, node_id: u32, is_native: bool) -> Option<u32> {
        // Road node IDs are persistent identifiers, not positions in the nodes vector.
        let pos = self.roads.get_node(node_id)?.pos;
        let id = self.spawn_civ(is_native)?;
        let idx = self.civ_ids.len() - 1;
        self.civ_pos[idx] = pos;
        self.civ_target[idx] = pos;
        Some(id)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Civ {
    pub id: u32,
    pub eq: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct DeadCiv {
    pub id: u32,
    pub eq: f32,
    pub death_tick: u64,
}
#[derive(Clone, Debug, Default)]
pub struct CivRoute {
    pub positions: Vec<[f32; 2]>,
    pub cum_dist: Vec<f32>,
    pub progress: f32,
}
pub struct InspectView {
    pub id: u32,
    pub alive: bool,
    pub death_tick: Option<u64>,
    pub female: bool,
    pub native_born: bool,
    pub eq: f32,
    pub aptitude: f32,
    pub given_name: &'static str,
    pub surname: &'static str,
    pub birth_surname: &'static str,
}
pub struct PopStats {
    pub total: u32,
    pub female: u32,
    pub male: u32,
    pub eq_mean: f32,
    pub eq_min: f32,
    pub eq_max: f32,
    pub eq_mode: f32,
    pub aptitude_mean: f32,
    pub aptitude_min: f32,
    pub aptitude_max: f32,
    pub aptitude_mode: f32,
}

#[cfg(test)]
mod road_grade_limit_tests {
    use super::*;

    #[test]
    fn underpasses_are_refused_but_bridging_over_works() {
        let mut sim = Sim::new(1);
        let nodes = [[-100.0, 0.0], [100.0, 0.0], [0.0, -100.0], [0.0, 100.0]]
            .map(|p| sim.add_road_node(p));
        let ground = sim.terrain.height_at(0.0, 0.0);
        sim.add_road_segment_auto(nodes[0], nodes[1], 0).unwrap();
        let low = [ground - 8.0; 2];
        let reason = sim.add_elevated_road(nodes[2], nodes[3], 0, None, low).unwrap_err();
        assert!(reason.contains("lower road first"), "{reason}");
        let high = [ground + 8.0; 2];
        sim.add_elevated_road(nodes[2], nodes[3], 0, None, high).unwrap();
    }

    #[test]
    fn raised_roads_only_join_where_their_heights_meet() {
        let cross = |old: Option<f32>, new: f32| {
            let mut sim = Sim::new(1);
            let nodes = [[-100.0, 0.0], [100.0, 0.0], [0.0, -100.0], [0.0, 100.0]]
                .map(|p| sim.add_road_node(p));
            let ground = sim.terrain.height_at(0.0, 0.0);
            match old {
                Some(lift) => sim.add_elevated_road(nodes[0], nodes[1], 0, None, [ground + lift; 2]),
                None => sim.add_road_segment_auto(nodes[0], nodes[1], 0),
            }
            .unwrap();
            sim.add_elevated_road(nodes[2], nodes[3], 0, None, [ground + new; 2])
                .map(|built| built.len())
        };
        for (old, new) in [(2.0, 4.0), (2.0, 6.0), (6.0, 2.0)] {
            let reason = cross(Some(old), new).unwrap_err();
            assert!(reason.contains("raise the road"), "{old} under {new}: {reason}");
        }
        assert_eq!(cross(Some(4.0), 4.0), Ok(2), "level roads join");
        assert_eq!(cross(Some(2.0), 8.0), Ok(1), "a high road passes over");
        assert_eq!(cross(None, 2.0), Ok(2), "a ground road ramps up to a raised one");
    }

    #[test]
    fn steep_raised_roads_are_refused_by_type() {
        let mut sim = Sim::new(1);
        let (a, b) = (sim.add_road_node([0.0, 0.0]), sim.add_road_node([100.0, 0.0]));
        let highway = sim.roads.profiles.iter().find(|p| p.name == "Highway").unwrap().id;
        let reason = sim.add_elevated_road(a, b, highway, None, [0.0, 12.0]).unwrap_err();
        assert!(reason.contains("Highway"), "{reason}");
        assert!(sim.add_elevated_road(a, b, 0, None, [0.0, f32::NAN]).is_err());
        let ground = sim.terrain.height_at(0.0, 0.0);
        let climb = [ground + 10.0, ground + 22.0];
        sim.add_elevated_road(a, b, 0, None, climb).unwrap();
    }
}

#[cfg(test)]
mod road_id_tests {
    use super::*;

    #[test]
    fn terrain_sync_reapplies_road_cuts_without_overwriting_brush_edits() {
        let mut sim = Sim::new(9);
        sim.roads.nodes.clear();
        sim.roads.segments.clear();
        sim.roads.rebuild_adjacency();
        sim.terrain = Terrain::flat(64, 64, 1.0, 0);
        sim.terrain.set_raw(32, 32, 200);
        let a = sim.add_road_node([-20.0, 0.0]);
        let b = sim.add_road_node([20.0, 0.0]);
        let segment = sim.add_road_segment(a, b, 0).unwrap();
        let initial_cut = sim.terrain.raw_at(32, 32);
        assert!(initial_cut < 200.0);

        sim.terrain.apply_edit(
            crate::terrain::EditSource::PlayerBrush(1),
            &[(32, 32, 300.0)],
        );
        sim.sync_roads_terrain();
        assert!(sim.terrain.raw_at(32, 32) < 300.0);
        assert!(sim.delete_road_segment(segment));
        assert_eq!(sim.terrain.raw_at(32, 32), 300.0);
    }

    #[test]
    fn changing_road_profile_invalidates_cached_routes() {
        let mut sim = Sim::new(7);
        sim.spawn_civ(false).unwrap();
        sim.civ_route[0] = CivRoute {
            positions: vec![[0.0, 0.0], [10.0, 0.0]],
            cum_dist: vec![0.0, 10.0],
            progress: 2.0,
        };
        let profile = sim.roads.get_profile(0).unwrap().clone();
        sim.update_road_profile(0, profile).unwrap();
        assert!(sim.civ_route[0].positions.is_empty());

        let a = sim.add_road_node([0.0, 0.0]);
        let b = sim.add_road_node([10.0, 0.0]);
        let segment = sim.add_road_segment(a, b, 0).unwrap();
        sim.civ_route[0] = CivRoute {
            positions: vec![[0.0, 0.0], [10.0, 0.0]],
            cum_dist: vec![0.0, 10.0],
            progress: 2.0,
        };
        assert!(sim.set_road_segment_profile(segment, 1));
        assert!(sim.civ_route[0].positions.is_empty());
    }

    #[test]
    fn spawn_civ_at_node_resolves_persistent_id_after_compaction() {
        let mut sim = Sim::new(1234);

        // Keep node 1 alive while deleting node 0: the default graph only has
        // one segment, and deleting it would orphan and remove both endpoints.
        let retained_node_id = 1;
        let extra_node_id = sim.add_road_node([200.0, 200.0]);
        sim.add_road_segment(retained_node_id, extra_node_id, 0)
            .expect("connect the retained node so orphan cleanup preserves it");

        // Deleting node 0 cascades its original segment. Node 1 remains attached
        // to the extra segment, so the node vector compacts without losing it.
        assert!(sim.delete_road_node(0));
        assert_eq!(sim.roads.nodes.len(), 2);
        assert_eq!(sim.roads.nodes[0].id, retained_node_id);

        let node_id = sim.add_road_node([321.0, -123.0]);
        assert_eq!(node_id, 3);
        assert_eq!(sim.roads.nodes[2].id, node_id);

        let civ_id = sim
            .spawn_civ_at_node(node_id, false)
            .expect("valid persistent node ID");
        let civ_idx = sim.civ_ids.iter().position(|&id| id == civ_id).unwrap();
        assert_eq!(sim.civ_pos[civ_idx], [321.0, -123.0]);
        assert_eq!(sim.civ_target[civ_idx], [321.0, -123.0]);
    }

    #[test]
    fn routes_never_take_a_shorter_parallel_road_against_its_direction() {
        let mut sim = Sim::new(11);
        let a = sim.add_road_node([500.0, 500.0]);
        let b = sim.add_road_node([600.0, 500.0]);
        let mut one_way = sim.roads.get_profile(0).unwrap().clone();
        one_way.name = "One way".into();
        one_way.direction = crate::roads::RoadDirection::OneWayAToB;
        one_way.left_lanes = Some(0);
        one_way.right_lanes = Some(1);
        one_way.lanes = 1;
        let one_way = sim.roads.add_profile(one_way).unwrap();
        let direct = sim.roads.add_segment(a, b, one_way).unwrap();
        let detour = sim
            .roads
            .add_curved_segment(a, b, 0, [500.0, 600.0], [600.0, 600.0])
            .unwrap();

        assert_eq!(sim.route_segment(a, b), Some(direct));
        assert_eq!(sim.route_segment(b, a), Some(detour));
    }

    #[test]
    fn spawn_civ_at_node_rejects_unknown_id_without_spawning() {
        let mut sim = Sim::new(5678);
        let before = sim.civ_count();

        assert!(sim.spawn_civ_at_node(u32::MAX, false).is_none());
        assert_eq!(sim.civ_count(), before);
    }
}
