//! The simulation tick and citizen movement.

use super::*;

impl Sim {
    pub(super) fn move_civs(&mut self, dt: f32) {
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
                let key = stable_random(self.civ_ids[i].0 as u64, EVENT_MOVE_KEY, self.world_seed)
                    ^ self.tick_count;
                let r_x = stable_random(key, EVENT_INITIAL_POS_X, self.world_seed);
                let r_y = stable_random(key, EVENT_INITIAL_POS_Y, self.world_seed);
                self.civ_target[i] = [
                    (r_x % 20000) as f32 / 100.0 - 100.0,
                    (r_y % 20000) as f32 / 100.0 - 100.0,
                ];
                // Try to use the road network.
                self.assign_route(i);
            } else {
                let step = (SPEED * dt).min(dist);
                self.civ_pos[i] = [pos[0] + dx / dist * step, pos[1] + dy / dist * step];
            }
        }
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
            let key = (self.civ_ids[i].0 as u64) ^ (self.tick_count << 32);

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
}
