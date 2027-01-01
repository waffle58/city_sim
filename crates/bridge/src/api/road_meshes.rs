//! Streaming of road mesh chunks to their renderer.

use godot::prelude::*;

use crate::CityBridge;
use crate::road_mesh::{RoadMeshJob, road_mesh_data_to_dictionary};

#[godot_api(secondary)]
impl CityBridge {
    pub(super) fn current_road_mesh_revision(&self) -> u64 {
        if let Some(sim) = self.sim.as_ref() {
            let roads_revision = sim.roads.geometry_revision;
            let terrain_revision = sim.terrain.revision;
            if self.road_mesh_seen_roads_revision.get() != roads_revision
                || (self.terrain_stroke_id.is_none()
                    && self.road_mesh_seen_terrain_revision.get() != terrain_revision)
            {
                self.road_mesh_revision_serial
                    .set(self.road_mesh_revision_serial.get().wrapping_add(1));
                self.road_mesh_seen_roads_revision.set(roads_revision);
                if self.terrain_stroke_id.is_none() {
                    self.road_mesh_seen_terrain_revision.set(terrain_revision);
                }
            }
        }
        self.road_mesh_revision_serial.get()
    }

    #[func]
    fn get_road_geometry_revision(&self) -> i64 {
        self.current_road_mesh_revision() as i64
    }

    #[func]
    fn request_road_mesh_buffer(&mut self) {
        let _snapshot_scope = sim::ProfileScope::new("RustBridge/request_road_mesh_snapshot");
        let Some(sim) = self.sim.as_ref() else {
            return;
        };
        let revision = self.current_road_mesh_revision();
        if revision == self.road_mesh_requested_revision {
            return;
        }
        let job = RoadMeshJob {
            revision,
            roads: sim.roads.clone(),
            terrain: sim.terrain.snapshot(),
            known_signatures: self.road_mesh_chunk_signatures.clone(),
        };
        match self.road_mesh_request_tx.try_send(job) {
            Ok(()) => self.road_mesh_requested_revision = revision,
            Err(std::sync::mpsc::TrySendError::Full(_)) => {}
            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                godot_warn!("road mesh worker disconnected");
            }
        }
    }

    #[func]
    fn poll_road_mesh_buffer(&mut self) -> VarDictionary {
        let current_revision = if self.sim.is_some() {
            self.current_road_mesh_revision()
        } else {
            u64::MAX
        };
        if self
            .road_mesh_pending_result
            .as_ref()
            .is_some_and(|result| result.revision != current_revision)
        {
            self.road_mesh_pending_result = None;
        }
        if self.road_mesh_pending_result.is_none() {
            while let Ok(result) = self.road_mesh_result_rx.try_recv() {
                if result.revision == current_revision {
                    self.road_mesh_pending_result = Some(result);
                }
            }
        }
        let Some(mut result) = self.road_mesh_pending_result.take() else {
            return VarDictionary::new();
        };
        if result.revision != current_revision {
            return VarDictionary::new();
        }

        // Limit packed-array conversion on the main thread as well as the
        // subsequent MeshInstance upload. Large edits are streamed over frames.
        let mut budget = 2usize;
        let mut changed_chunks = Array::<VarDictionary>::new();
        let mut removed_chunks = Array::<VarDictionary>::new();
        while budget > 0 {
            if let Some(chunk) = result.chunks.pop() {
                let mut item = road_mesh_data_to_dictionary(chunk.data);
                item.set("chunk_x", chunk.x);
                item.set("chunk_z", chunk.z);
                item.set("chunk_signature", chunk.signature as i64);
                changed_chunks.push(&item);
                budget -= 1;
            } else if let Some((x, z)) = result.removed.pop() {
                let mut item = VarDictionary::new();
                item.set("chunk_x", x);
                item.set("chunk_z", z);
                removed_chunks.push(&item);
                budget -= 1;
            } else {
                break;
            }
        }
        let revision = result.revision;
        let duration_ms = result.duration_ms;
        if !result.chunks.is_empty() || !result.removed.is_empty() {
            self.road_mesh_pending_result = Some(result);
        }
        let mut out = VarDictionary::new();
        out.set("revision", revision as i64);
        out.set("worker_ms", duration_ms);
        out.set("chunks", &changed_chunks);
        out.set("removed_chunks", &removed_chunks);
        out
    }

    #[func]
    fn acknowledge_road_mesh_chunk(
        &mut self,
        revision: i64,
        chunk_x: i32,
        chunk_z: i32,
        signature: i64,
    ) {
        let current = if self.sim.is_some() {
            self.current_road_mesh_revision() as i64
        } else {
            0
        };
        if current != revision {
            return;
        }
        self.road_mesh_chunk_signatures
            .insert((chunk_x, chunk_z), signature as u64);
    }

    #[func]
    fn acknowledge_road_mesh_chunk_removed(&mut self, revision: i64, chunk_x: i32, chunk_z: i32) {
        let current = if self.sim.is_some() {
            self.current_road_mesh_revision() as i64
        } else {
            0
        };
        if current != revision {
            return;
        }
        self.road_mesh_chunk_signatures.remove(&(chunk_x, chunk_z));
    }
}
