//! Citizens and households: spawning, deaths, couples and counts.

use super::*;

pub(super) fn quantize_eq(x: f32) -> f32 {
    (x * 100.0).round() / 100.0
}

pub(super) fn triangular(u: f32, mode: f32) -> f32 {
    if u < mode {
        (u * mode).sqrt()
    } else {
        1.0 - ((1.0 - u) * (1.0 - mode)).sqrt()
    }
}

pub(super) fn derive_gender(id: CitizenId, seed: u64) -> bool {
    ((stable_random(id.0 as u64, EVENT_GENDER, seed) >> 32) & 1) == 0
}

pub(super) fn derive_given(id: CitizenId, female: bool, seed: u64) -> &'static str {
    let list = if female {
        names::GIVEN_FEMALE
    } else {
        names::GIVEN_MALE
    };
    list[(stable_random(id.0 as u64, EVENT_GIVEN_NAME, seed) as usize) % list.len()]
}

pub(super) fn derive_surname(id: CitizenId, seed: u64) -> &'static str {
    names::SURNAMES
        [(stable_random(id.0 as u64, EVENT_SURNAME, seed) as usize) % names::SURNAMES.len()]
}

impl Sim {
    pub fn spawn_civ(&mut self, is_native: bool) -> Option<CitizenId> {
        if self.next_civ_id > MAX_CIV_ID {
            return None;
        }
        let id = CitizenId(self.next_civ_id);
        self.next_civ_id += 1;

        // EQ floor 0.10; mode 0.35
        let r_eq = stable_random(id.0 as u64, EVENT_INITIAL_EQ, self.world_seed);
        let raw_eq = (r_eq % 100) as f32 / 100.0;
        let eq = 0.10 + triangular(raw_eq, 0.35) * 0.90;

        // Aptitude mode 0.5
        let r_apt = stable_random(id.0 as u64, EVENT_INITIAL_APTITUDE, self.world_seed);
        let raw_apt = (r_apt % 100) as f32 / 100.0;
        let aptitude = quantize_eq(triangular(raw_apt, 0.5));

        let eq_final = quantize_eq(eq);
        self.civ_eq.push(eq_final);
        self.civ_base_eq.push(eq_final);

        let female = derive_gender(id, self.world_seed);

        self.civ_rows.set(id, self.civ_ids.len());
        self.civ_ids.push(id);
        self.civ_native_born.push(is_native);
        self.civ_aptitude.push(aptitude);
        self.civ_female.push(female);
        let r_x = stable_random(id.0 as u64, EVENT_INITIAL_POS_X, self.world_seed);
        let r_y = stable_random(id.0 as u64, EVENT_INITIAL_POS_Y, self.world_seed);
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
    pub(super) fn kill_civ(&mut self, idx: usize) {
        let civ_id = self.civ_ids[idx];
        let household_id = self.civ_household[idx];
        self.remove_member(household_id, civ_id);
        self.cull_household_if_empty(household_id);
        let id = self.civ_ids.swap_remove(idx);
        self.civ_rows.remove(id);
        if let Some(&moved) = self.civ_ids.get(idx) {
            self.civ_rows.set(moved, idx);
        }
        let eq = self.civ_eq.swap_remove(idx);
        self.civ_native_born.swap_remove(idx);
        self.civ_aptitude.swap_remove(idx);
        self.civ_female.swap_remove(idx);
        self.civ_household.swap_remove(idx); // was missing: desynced every column after a death
        self.dead_rows.set(id, self.dead_civ_ids.len());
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
    pub fn civ_count(&self) -> u32 {
        self.civ_ids.len() as u32
    }
    pub(super) fn cull_dead(&mut self) {
        let cap = self.tunables.max_dead_retained as usize;
        if cap == 0 || self.dead_civ_ids.len() <= cap {
            return;
        }
        let trim = (cap / 10).max(1);
        self.dead_civ_ids.drain(0..trim);
        self.dead_civ_eq.drain(0..trim);
        self.dead_civ_death_tick.drain(0..trim);
        self.dead_rows = IdMap::from_rows(&self.dead_civ_ids);
    }
    fn create_household(&mut self, civ_id: CitizenId) -> HouseholdId {
        let h_id = HouseholdId(self.next_household_id);
        self.next_household_id += 1;
        self.household_rows.set(h_id, self.household_ids.len());
        self.household_ids.push(h_id);
        self.household_member_ids.push(civ_id);
        self.household_member_starts
            .push(self.household_member_ids.len() as u32);
        h_id
    }
    fn add_member(&mut self, household_id: HouseholdId, civ_id: CitizenId) {
        let Some(h_idx) = self.household_rows.get(household_id) else {
            return;
        };
        let insert_pos = self.household_member_starts[h_idx + 1] as usize;
        self.household_member_ids.insert(insert_pos, civ_id);
        for i in (h_idx + 1)..self.household_member_starts.len() {
            self.household_member_starts[i] += 1;
        }
    }
    fn remove_member(&mut self, household_id: HouseholdId, civ_id: CitizenId) {
        let Some(h_idx) = self.household_rows.get(household_id) else {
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
    fn cull_household_if_empty(&mut self, household_id: HouseholdId) {
        let Some(h_idx) = self.household_rows.get(household_id) else {
            return;
        };
        if self.household_member_starts[h_idx + 1] > self.household_member_starts[h_idx] {
            return; // has members, keep
        }
        self.household_ids.remove(h_idx);
        self.household_member_starts.remove(h_idx);
        self.household_rows.remove(household_id);
        for (row, &id) in self.household_ids.iter().enumerate().skip(h_idx) {
            self.household_rows.set(id, row);
        }
    }
    /// Drops every empty household in one pass; the rest keep their order.
    fn cull_empty_households(&mut self) {
        let starts = &self.household_member_starts;
        let kept: Vec<usize> = (0..self.household_ids.len())
            .filter(|&h| starts[h + 1] > starts[h])
            .collect();
        if kept.len() == self.household_ids.len() {
            return;
        }
        // An empty household ends where it starts, so the ends of the kept ones still fit.
        let ends = kept.iter().map(|&h| starts[h + 1]);
        self.household_member_starts = std::iter::once(0).chain(ends).collect();
        self.household_ids = kept.iter().map(|&h| self.household_ids[h]).collect();
        self.household_rows = IdMap::from_rows(&self.household_ids);
    }
    pub(super) fn roll_death_victim(&self, kill_idx: u32) -> Option<usize> {
        let n = self.civ_ids.len();
        if n == 0 {
            return None;
        }
        let key = (kill_idx as u64) ^ (self.tick_count << 8);
        let r = stable_random(key, EVENT_DEATH_PICK, self.world_seed);
        Some((r as usize) % n)
    }

    pub(super) fn roll_growth_interval(&self, at_tick: u64) -> u64 {
        let r = stable_random(at_tick, EVENT_POP_INTERVAL, self.world_seed);
        let span = self
            .tunables
            .max_growth_interval
            .saturating_sub(self.tunables.min_growth_interval)
            .saturating_add(1)
            .max(1);
        self.tunables.min_growth_interval + r % span
    }

    pub(super) fn roll_death_interval(&self, at_tick: u64) -> u64 {
        let r = stable_random(at_tick, EVENT_DEATH_INTERVAL, self.world_seed);
        let span = self
            .tunables
            .max_death_interval
            .saturating_sub(self.tunables.min_death_interval)
            .saturating_add(1)
            .max(1);
        self.tunables.min_death_interval + r % span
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
    pub fn household_member_count(&self, household_id: HouseholdId) -> u32 {
        let Some(h_idx) = self.household_rows.get(household_id) else {
            return 0;
        };
        self.household_member_starts[h_idx + 1] - self.household_member_starts[h_idx]
    }
    pub fn household_eq_mean(&self, household_id: HouseholdId) -> f32 {
        let Some(h_idx) = self.household_rows.get(household_id) else {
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
                self.row_of(civ_id).map_or(0.0, |i| self.civ_eq[i])
            })
            .sum();
        sum / (end - start) as f32
    }
    pub fn civ_household_of(&self, civ_id: CitizenId) -> Option<HouseholdId> {
        self.row_of(civ_id).map(|i| self.civ_household[i])
    }
    pub fn household_members(&self, household_id: HouseholdId) -> Vec<CitizenId> {
        let Some(h_idx) = self.household_rows.get(household_id) else {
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
        assert_eq!(self.civ_rows.len(), n, "civ_rows length");
        assert_eq!(self.dead_rows.len(), self.dead_civ_ids.len(), "dead_rows length");
        assert_eq!(
            self.household_rows.len(),
            self.household_ids.len(),
            "household_rows length"
        );
        for i in 0..n {
            assert_eq!(self.row_of(self.civ_ids[i]), Some(i), "row of civ {}", self.civ_ids[i]);
            let h = self.civ_household[i];
            assert!(
                self.household_members(h).contains(&self.civ_ids[i]),
                "civ {} is not a member of its household {}",
                self.civ_ids[i],
                h
            );
        }
    }

    pub(super) fn roll_couple_interval(&self, at_tick: u64) -> u64 {
        let span = self
            .tunables
            .max_couple_interval
            .saturating_sub(self.tunables.min_couple_interval)
            .saturating_add(1)
            .max(1);
        let r = stable_random(at_tick, EVENT_COUPLE_INTERVAL, self.world_seed);
        self.tunables.min_couple_interval + r % span
    }
    /// May leave an empty household behind; the caller culls them together.
    fn form_couple(&mut self, male_id: CitizenId, female_id: CitizenId) {
        let Some(m_idx) = self.row_of(male_id) else {
            return;
        };
        let Some(f_idx) = self.row_of(female_id) else {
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
        let head_surname = self.civ_surname_from[m_idx];
        self.civ_surname_from[f_idx] = head_surname;
    }
    pub(super) fn bulk_form_couples(&mut self, percent: u32) {
        if self.civ_ids.len() < 2 || percent == 0 {
            return;
        }
        let mut single_males: Vec<CitizenId> = Vec::new();
        let mut single_females: Vec<CitizenId> = Vec::new();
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
            .sort_by_key(|&id| stable_random(id.0 as u64, EVENT_COUPLE_SHUFFLE, self.world_seed));
        single_females
            .sort_by_key(|&id| stable_random(id.0 as u64, EVENT_COUPLE_SHUFFLE, self.world_seed));
        for i in 0..target {
            self.form_couple(single_males[i], single_females[i]);
        }
        self.cull_empty_households();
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
}
