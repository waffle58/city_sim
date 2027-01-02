//! Edit batches, brushes and reverting.

use super::*;

// ---------- Edits ----------

/// Who caused an edit. A player stroke reverts under one `PlayerBrush(id)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EditSource {
    PlayerBrush(u64),
    /// The bed of one of the player's rivers.
    River(u32),
    /// Only found in older saves; road grading is now derived, never recorded.
    RoadCarve(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainBrushMode {
    Raise,
    Lower,
    Smooth,
    Flatten,
    Level,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CellEdit {
    pub x: u32,
    pub y: u32,
    /// Fractional raw units; older saves hold whole ones.
    pub old: f32,
    pub new: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerrainEditBatch {
    pub source: EditSource,
    pub cells: Vec<CellEdit>,
}

pub(super) fn next_instance_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Terrain {
    /// Drop the matching edit batches and recompute only the vertices they
    /// touched, keeping road grading applied.
    pub(super) fn remove_batches(&mut self, remove: impl Fn(&TerrainEditBatch) -> bool) {
        let affected: std::collections::BTreeMap<(u32, u32), (f32, f32)> = self
            .edits
            .iter()
            .filter(|batch| remove(batch))
            .flat_map(|batch| &batch.cells)
            .map(|cell| ((cell.y, cell.x), self.vertex(cell.x, cell.y)))
            .collect();
        if affected.is_empty() {
            self.edits.retain(|batch| !remove(batch));
            return;
        }
        self.edits.retain(|batch| !remove(batch));

        let mut natural: HashMap<(u32, u32), f32> = affected
            .keys()
            .map(|&(y, x)| ((y, x), self.base_raw(x, y)))
            .collect();
        for cell in self.edits.iter_mut().flat_map(|batch| &mut batch.cells) {
            if let Some(value) = natural.get_mut(&(cell.y, cell.x)) {
                cell.old = *value;
                *value = cell.new;
            }
        }

        let mut touched = std::collections::BTreeSet::new();
        for (&(y, x), &(height, before)) in &affected {
            let after = natural[&(y, x)];
            let graded = height != before;
            let next = if graded { height } else { after };
            self.set_vertex(x, y, next, after);
            if after != before {
                self.mark_natural_change(x, y);
            }
            if next != height {
                touched.extend(self.chunk_indices_for_vertex(x, y));
            }
        }
        self.natural_revision = self.natural_revision.wrapping_add(1);
        if !touched.is_empty() {
            self.touch_chunks(touched);
            self.revision += 1;
        }
    }

    /// Direct cell write; does NOT record an edit. Returns false if out of range.
    /// Prefer `apply_edit` for anything revertable.
    pub fn set_raw(&mut self, x: u32, y: u32, value: u16) -> bool {
        let value = value as f32;
        if x >= self.cols || y >= self.rows {
            return false;
        }
        if self.vertex(x, y).0 == value {
            return true;
        }
        self.set_vertex(x, y, value, value);
        self.natural_revision = self.natural_revision.wrapping_add(1);
        self.mark_natural_change(x, y);
        self.revision += 1;
        self.touch_chunks(self.chunk_indices_for_vertex(x, y));
        true
    }

    /// Apply a batch of new heights under one source. Records old values for
    /// revert. Returns the number of cells actually changed.
    pub fn apply_edit(&mut self, source: EditSource, cells: &[(u32, u32, f32)]) -> usize {
        let mut changed: Vec<CellEdit> = Vec::with_capacity(cells.len());
        for &(x, y, new) in cells {
            if x >= self.cols || y >= self.rows {
                continue;
            }
            // History records natural ground, never a road's temporary grading.
            let (height, old) = self.vertex(x, y);
            if height == new {
                continue;
            }
            self.set_vertex(x, y, new, new);
            changed.push(CellEdit { x, y, old, new });
        }
        if changed.is_empty() {
            return 0;
        }
        self.natural_revision = self.natural_revision.wrapping_add(1);
        for c in &changed {
            self.mark_natural_change(c.x, c.y);
        }
        let mut touched = std::collections::HashSet::new();
        for c in &changed {
            touched.extend(self.chunk_indices_for_vertex(c.x, c.y));
        }
        self.touch_chunks(touched);
        self.revision += 1;
        let count = changed.len();
        if self
            .edits
            .last()
            .is_some_and(|batch| batch.source == source)
        {
            let mut previous = self.edits.pop().expect("last edit batch was checked");
            previous
                .cells
                .sort_by_key(|cell| self.index(cell.x, cell.y));
            changed.sort_by_key(|cell| self.index(cell.x, cell.y));
            let mut merged = Vec::with_capacity(previous.cells.len() + changed.len());
            let (mut old_idx, mut new_idx) = (0, 0);
            while old_idx < previous.cells.len() || new_idx < changed.len() {
                match (previous.cells.get(old_idx), changed.get(new_idx)) {
                    (Some(old), Some(new)) => {
                        let old_key = self.index(old.x, old.y);
                        let new_key = self.index(new.x, new.y);
                        if old_key == new_key {
                            if old.old != new.new {
                                merged.push(CellEdit {
                                    x: old.x,
                                    y: old.y,
                                    old: old.old,
                                    new: new.new,
                                });
                            }
                            old_idx += 1;
                            new_idx += 1;
                        } else if old_key < new_key {
                            merged.push(*old);
                            old_idx += 1;
                        } else {
                            merged.push(*new);
                            new_idx += 1;
                        }
                    }
                    (Some(old), None) => {
                        merged.push(*old);
                        old_idx += 1;
                    }
                    (None, Some(new)) => {
                        merged.push(*new);
                        new_idx += 1;
                    }
                    (None, None) => break,
                }
            }
            previous.cells = merged;
            if !previous.cells.is_empty() {
                self.edits.push(previous);
            }
        } else {
            changed.sort_by_key(|cell| self.index(cell.x, cell.y));
            self.edits.push(TerrainEditBatch {
                source,
                cells: changed,
            });
        }
        count
    }

    /// Undo every edit from a source while preserving later edits from others.
    pub fn revert_source(&mut self, source: EditSource) {
        self.remove_batches(|batch| batch.source == source);
    }

    /// Apply one localized brush dab. Strength is metres for raise/lower and a
    /// blend fraction for smooth/flatten/level.
    pub fn apply_brush(
        &mut self,
        source: EditSource,
        center: [f32; 2],
        radius_m: f32,
        strength: f32,
        mode: TerrainBrushMode,
        target_height_m: f32,
    ) -> usize {
        self.apply_brush_sweep(
            source,
            center,
            center,
            radius_m,
            strength,
            mode,
            target_height_m,
        )
    }

    /// Apply a single brush operation over the capsule swept between two
    /// cursor positions, evaluating each terrain vertex only once.
    pub fn apply_brush_sweep(
        &mut self,
        source: EditSource,
        start: [f32; 2],
        end: [f32; 2],
        radius_m: f32,
        strength: f32,
        mode: TerrainBrushMode,
        target_height_m: f32,
    ) -> usize {
        if start
            .iter()
            .chain(end.iter())
            .any(|value| !value.is_finite())
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !strength.is_finite()
            || strength <= 0.0
            || !target_height_m.is_finite()
            || !self.cell_size.is_finite()
            || self.cell_size <= 0.0
        {
            return 0;
        }

        let bounds = self.extent();
        if start[0].max(end[0]) + radius_m < bounds[0]
            || start[0].min(end[0]) - radius_m > bounds[2]
            || start[1].max(end[1]) + radius_m < bounds[1]
            || start[1].min(end[1]) - radius_m > bounds[3]
        {
            return 0;
        }
        let min_x = (((start[0].min(end[0]) - radius_m - self.origin[0]) / self.cell_size).floor()
            as i32)
            .clamp(0, self.cols as i32 - 1) as u32;
        let max_x = (((start[0].max(end[0]) + radius_m - self.origin[0]) / self.cell_size).ceil()
            as i32)
            .clamp(0, self.cols as i32 - 1) as u32;
        let min_y = (((start[1].min(end[1]) - radius_m - self.origin[1]) / self.cell_size).floor()
            as i32)
            .clamp(0, self.rows as i32 - 1) as u32;
        let max_y = (((start[1].max(end[1]) + radius_m - self.origin[1]) / self.cell_size).ceil()
            as i32)
            .clamp(0, self.rows as i32 - 1) as u32;

        let strength = if matches!(
            mode,
            TerrainBrushMode::Smooth | TerrainBrushMode::Flatten | TerrainBrushMode::Level
        ) {
            strength.min(1.0)
        } else {
            strength
        };
        let sweep = [end[0] - start[0], end[1] - start[1]];
        let sweep_length_squared = sweep[0] * sweep[0] + sweep[1] * sweep[1];
        let target_units = (target_height_m / HEIGHT_UNIT).clamp(0.0, u16::MAX as f32);
        // Map road meshes cannot move, so neither does the ground under them.
        let on_road = self.paved_map_roads(min_x, min_y, max_x, max_y);
        let mut cells = Vec::new();
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let world_x = self.origin[0] + x as f32 * self.cell_size;
                let world_y = self.origin[1] + y as f32 * self.cell_size;
                let along = if sweep_length_squared > 1e-8 {
                    (((world_x - start[0]) * sweep[0] + (world_y - start[1]) * sweep[1])
                        / sweep_length_squared)
                        .clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let nearest_x = start[0] + sweep[0] * along;
                let nearest_y = start[1] + sweep[1] * along;
                let distance = (world_x - nearest_x).hypot(world_y - nearest_y);
                let local = ((y - min_y) * (max_x - min_x + 1) + x - min_x) as usize;
                if distance > radius_m || on_road.get(local) == Some(&true) {
                    continue;
                }
                let t = (distance / radius_m).clamp(0.0, 1.0);
                let falloff = match mode {
                    TerrainBrushMode::Level if t <= 0.8 => 1.0,
                    TerrainBrushMode::Level => {
                        let edge = ((t - 0.8) / 0.2).clamp(0.0, 1.0);
                        1.0 - edge * edge * (3.0 - 2.0 * edge)
                    }
                    _ => 1.0 - t * t * (3.0 - 2.0 * t),
                };
                let old = self.vertex(x, y).0;
                let next = match mode {
                    TerrainBrushMode::Raise => old + strength * falloff / HEIGHT_UNIT,
                    TerrainBrushMode::Lower => old - strength * falloff / HEIGHT_UNIT,
                    TerrainBrushMode::Smooth => {
                        let kernel_step =
                            ((radius_m / self.cell_size) * 0.25).ceil().clamp(1.0, 32.0) as i32;
                        let weights = [1.0, 4.0, 6.0, 4.0, 1.0];
                        let mut weighted_sum = 0.0;
                        let mut total_weight = 0.0;
                        for offset_y in -2..=2 {
                            for offset_x in -2..=2 {
                                let weight = weights[(offset_x + 2) as usize]
                                    * weights[(offset_y + 2) as usize];
                                let sample = self.raw_at(
                                    x as i32 + offset_x * kernel_step,
                                    y as i32 + offset_y * kernel_step,
                                );
                                weighted_sum += sample * weight;
                                total_weight += weight;
                            }
                        }
                        let average = weighted_sum / total_weight;
                        old + (average - old) * strength * falloff
                    }
                    TerrainBrushMode::Flatten => old + (target_units - old) * strength * falloff,
                    TerrainBrushMode::Level => old + (target_units - old) * strength * falloff,
                }
                .clamp(0.0, u16::MAX as f32);
                if (next - old).abs() > 1e-3 {
                    cells.push((x, y, next));
                }
            }
        }
        self.apply_edit(source, &cells)
    }
}
