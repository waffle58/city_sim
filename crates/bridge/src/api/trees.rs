//! Planting and felling trees. Species order: see docs/ARCHITECTURE.md.

use godot::prelude::*;
use sim::forest::{SPECIES, Sweep};
use sim::ground::Window;

use crate::CityBridge;

/// One weight per species; missing ones count as 0.
fn weights_of(weights: &PackedFloat32Array) -> [f32; SPECIES] {
    std::array::from_fn(|i| weights.get(i).unwrap_or(0.0))
}

fn sweep(from: Vector2, to: Vector2, radius: f32) -> Sweep {
    Sweep {
        from: [from.x, from.y],
        to: [to.x, to.y],
        radius: radius.clamp(0.0, 500.0),
    }
}

#[godot_api(secondary)]
impl CityBridge {
    /// Everything until `finish_tree_stroke` is undone in one step.
    #[func]
    fn begin_tree_stroke(&mut self) {
        if let Some(sim) = self.sim.as_mut() {
            sim.forest.begin_stroke();
        }
    }

    /// Token for `undo_tree_stroke`, or -1 when nothing changed.
    #[func]
    fn finish_tree_stroke(&mut self) -> i64 {
        let sim = self.sim.as_mut();
        sim.and_then(|sim| sim.forest.finish_stroke()).unwrap_or(-1)
    }

    #[func]
    fn undo_tree_stroke(&mut self, token: i64) -> bool {
        self.sim.as_mut().is_some_and(|sim| sim.forest.undo(token))
    }

    #[func]
    fn redo_tree_stroke(&mut self, token: i64) -> bool {
        self.sim.as_mut().is_some_and(|sim| sim.forest.redo(token))
    }

    /// Plants one tree. "" when it stands, otherwise why it cannot.
    #[func]
    fn plant_tree(&mut self, at: Vector2, weights: PackedFloat32Array) -> GString {
        let Some(sim) = self.sim.as_mut() else {
            return "No city is open".into();
        };
        let weights = weights_of(&weights);
        let planted = sim.forest.plant_one(&sim.terrain, &sim.roads, [at.x, at.y], &weights);
        planted.err().unwrap_or("").into()
    }

    /// Fills the brush, moved from one spot to another, with trees up to
    /// `density` (0..1). False when there was no room for more.
    #[func]
    fn plant_trees(
        &mut self,
        from: Vector2,
        to: Vector2,
        radius: f32,
        density: f32,
        weights: PackedFloat32Array,
    ) -> bool {
        let _profile_scope = sim::ProfileScope::new("RustBridge/plant_trees");
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        let (brush, weights) = (sweep(from, to, radius), weights_of(&weights));
        sim.forest.plant(&sim.terrain, &sim.roads, brush, density, &weights)
    }

    /// Removes every tree under the brush, planted or not.
    #[func]
    fn fell_trees(&mut self, from: Vector2, to: Vector2, radius: f32) -> bool {
        let _profile_scope = sim::ProfileScope::new("RustBridge/fell_trees");
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.forest.fell(&sim.terrain, sweep(from, to, radius))
    }

    /// Removes the tree `WorldRender.find_tree` described.
    #[func]
    fn fell_tree(&mut self, tree: VarDictionary) -> bool {
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        let number = |key: &str| tree.get(key).and_then(|v| v.try_to::<i64>().ok());
        let at = tree.get("at").and_then(|v| v.try_to::<Vector3>().ok());
        let tile = tree.get("tile").and_then(|v| v.try_to::<Vector2i>().ok());
        let (Some(planted), Some(stem), Some(at), Some(tile)) =
            (number("planted"), number("stem"), at, tile)
        else {
            return false;
        };
        match u32::try_from(planted) {
            Ok(id) => sim.forest.fell_planted(id, [at.x, at.z]),
            Err(_) => u16::try_from(stem)
                .is_ok_and(|stem| sim.forest.fell_natural([tile.x, tile.y], stem)),
        }
    }

    /// How far the forest floor of a square was cleared by felling: bytes for
    /// every 8 m, both edges included, or nothing where all trees still stand.
    /// `x`, `z` and `size` must be multiples of 8.
    #[func]
    fn get_cleared_ground(&self, x: i32, z: i32, size: i32) -> PackedByteArray {
        let Some(sim) = self.sim.as_ref().filter(|_| (1..=1024).contains(&size)) else {
            return PackedByteArray::new();
        };
        let mut window = Window { level: 2, x: 0, z: 0, cols: 0, rows: 0 };
        let texel = window.texel() as i32;
        (window.x, window.z) = (x.div_euclid(texel), z.div_euclid(texel));
        window.cols = (size / texel + 1) as usize;
        window.rows = window.cols;
        let mut control = vec![[0; 4]; window.len()];
        sim.forest.edits.paint_cleared(&window, &mut control);
        if control.iter().all(|texel| texel[3] == 0) {
            return PackedByteArray::new();
        }
        control.iter().map(|texel| texel[3]).collect()
    }

    /// Trees the player planted that still stand.
    #[func]
    fn get_planted_tree_count(&self) -> i64 {
        let sim = self.sim.as_ref();
        sim.map_or(0, |sim| sim.forest.edits.planted_count() as i64)
    }

    /// Changes whenever trees are planted or felled.
    #[func]
    fn get_forest_revision(&self) -> i64 {
        self.sim.as_ref().map_or(0, |sim| i64::from(sim.forest.revision))
    }
}
