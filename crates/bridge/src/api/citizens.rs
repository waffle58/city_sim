//! Citizens, sites and their routes.

use godot::prelude::*;

use sim::RoadDirection;
use std::collections::HashSet;

use crate::CityBridge;

fn push_debug_path(lines: &mut Vec<Vector3>, points: &[[f32; 3]], lift: f32) {
    for pair in points.windows(2) {
        for p in pair {
            lines.push(Vector3::new(p[0], p[1] + lift, p[2]));
        }
    }
}

#[godot_api(secondary)]
impl CityBridge {
    #[func]
    fn get_render_buffer(&self) -> PackedFloat32Array {
        let _profile_scope = sim::ProfileScope::new("RustBridge/get_render_buffer");
        let Some(s) = &self.sim else {
            return PackedFloat32Array::new();
        };
        let n = s.civs() as usize;
        let mut buf = Vec::with_capacity(n * 12);
        for i in 0..n {
            let pos = s.civ_pos_at(i);
            let oy = s.terrain.height_at(pos[0], pos[1]) + 0.5;
            buf.extend_from_slice(&[
                1.0, 0.0, 0.0, pos[0], 0.0, 1.0, 0.0, oy, 0.0, 0.0, 1.0, pos[1],
            ]);
        }
        PackedFloat32Array::from(buf.as_slice())
    }

    #[func]
    fn get_sites_buffer(&self) -> PackedFloat32Array {
        let _profile_scope = sim::ProfileScope::new("RustBridge/get_sites_buffer");
        let Some(s) = &self.sim else {
            return PackedFloat32Array::new();
        };
        let n = s.site_count() as usize;
        // 13 floats per site: 12 transform + 1 kind
        let mut buf = Vec::with_capacity(n * 13);
        for i in 0..n {
            let site = s.site(i);
            let x = site.pos[0];
            let z = site.pos[1];
            buf.extend_from_slice(&[
                1.0,
                0.0,
                0.0,
                x,
                0.0,
                1.0,
                0.0,
                3.0,
                0.0,
                0.0,
                1.0,
                z,
                site.kind as f32,
            ]);
        }
        PackedFloat32Array::from(buf.as_slice())
    }

    #[func]
    fn get_site_count(&self) -> u32 {
        self.sim.as_ref().map(|s| s.site_count()).unwrap_or(0)
    }

    #[func]
    fn spawn_civs(&mut self, n: i32) -> i32 {
        if n <= 0 {
            return 0;
        }
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        let mut added = 0;
        for _ in 0..n {
            if sim.spawn_civ(false).is_none() {
                break;
            }
            added += 1;
        }
        added
    }

    #[func]
    fn get_civ_count(&self) -> i32 {
        self.sim.as_ref().map(|s| s.civ_count() as i32).unwrap_or(0)
    }

    #[func]
    fn inspect_civ(&self, civ_id: u32) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let Some(view) = sim.find_by_id(civ_id) else {
            return VarDictionary::new();
        };
        let mut out = VarDictionary::new();
        out.set("id", view.id as i32);
        out.set("alive", view.alive);
        out.set("female", view.female);
        out.set("native_born", view.native_born);
        out.set("eq", view.eq);
        out.set("aptitude", view.aptitude);
        out.set("given_name", view.given_name);
        out.set("surname", view.surname);
        out.set("birth_surname", view.birth_surname);
        if let Some(dt) = view.death_tick {
            out.set("death_tick", dt as i64);
        }
        out
    }

    #[func]
    fn get_civ_route_buffer(&self, civ_id: u32) -> PackedVector3Array {
        let Some(sim) = &self.sim else {
            return PackedVector3Array::new();
        };
        let Some(idx) = sim.civ_ids.iter().position(|&c| c == civ_id) else {
            return PackedVector3Array::new();
        };
        let route = &sim.civ_route[idx];
        if route.positions.is_empty() {
            return PackedVector3Array::new();
        }

        let p = route.progress;
        let start_idx = route.cum_dist.partition_point(|&d| d <= p);

        let mut out: Vec<Vector3> = Vec::new();
        if start_idx == 0 {
            for pos in &route.positions {
                let h = sim.terrain.height_at(pos[0], pos[1]) + 0.2;
                out.push(Vector3::new(pos[0], h, pos[1]));
            }
        } else if start_idx >= route.positions.len() {
            let pos = *route.positions.last().unwrap();
            let h = sim.terrain.height_at(pos[0], pos[1]) + 0.2;
            out.push(Vector3::new(pos[0], h, pos[1]));
        } else {
            let d0 = route.cum_dist[start_idx - 1];
            let d1 = route.cum_dist[start_idx];
            let t = if (d1 - d0).abs() > 1e-6 {
                (p - d0) / (d1 - d0)
            } else {
                0.0
            };
            let pos0 = route.positions[start_idx - 1];
            let pos1 = route.positions[start_idx];
            let cur = [
                pos0[0] + (pos1[0] - pos0[0]) * t,
                pos0[1] + (pos1[1] - pos0[1]) * t,
            ];
            let h = sim.terrain.height_at(cur[0], cur[1]) + 0.2;
            out.push(Vector3::new(cur[0], h, cur[1]));
            for k in start_idx..route.positions.len() {
                let pos = route.positions[k];
                let h = sim.terrain.height_at(pos[0], pos[1]) + 0.2;
                out.push(Vector3::new(pos[0], h, pos[1]));
            }
        }

        PackedVector3Array::from(out.as_slice())
    }

    #[func]
    fn pick_civ_at(&self, x: f32, y: f32, radius: f32) -> i32 {
        let Some(sim) = &self.sim else {
            return -1;
        };
        let mut best_id = -1i32;
        let mut best_sq = radius * radius;
        for i in 0..sim.civ_ids.len() {
            let pos = sim.civ_pos[i];
            let dx = pos[0] - x;
            let dy = pos[1] - y;
            let sq = dx * dx + dy * dy;
            if sq < best_sq {
                best_sq = sq;
                best_id = sim.civ_ids[i] as i32;
            }
        }
        best_id
    }

    #[func]
    fn spawn_civs_at_road(&mut self, n: i32) -> i32 {
        if n <= 0 {
            return 0;
        }
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        let node_count = sim.roads.nodes.len();
        if node_count < 2 {
            return 0;
        }
        let mut added = 0;
        for _ in 0..n {
            let key = sim.next_civ_id as u64;
            let r = sim::stable_random(key, sim::EVENT_SPAWN_AT_NODE, sim.world_seed);
            let start_idx = (r as usize) % node_count;
            let r2 = sim::stable_random(key, sim::EVENT_SPAWN_AT_NODE_END, sim.world_seed);
            let mut end_idx = (r2 as usize) % node_count;
            if end_idx == start_idx {
                end_idx = (end_idx + 1) % node_count;
            }
            // The random choices above are vector positions; convert them to
            // persistent IDs before crossing the simulation API boundary.
            let start_node_id = sim.roads.nodes[start_idx].id;
            let end_node_id = sim.roads.nodes[end_idx].id;
            let Some(end_pos) = sim.roads.get_node(end_node_id).map(|node| node.pos) else {
                continue;
            };
            let Some(id) = sim.spawn_civ_at_node(start_node_id, false) else {
                break;
            };
            if let Some(idx) = sim.civ_ids.iter().position(|&c| c == id) {
                sim.civ_target[idx] = end_pos;
                sim.assign_route(idx);
            }
            added += 1;
        }
        added
    }

    #[func]
    fn get_debug_paths_buffer(&self) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let terrain = &sim.terrain;
        let roads = &sim.roads;
        let mut lane_lines: Vec<Vector3> = Vec::new();
        let mut sidewalk_lines: Vec<Vector3> = Vec::new();
        let mut one_way_arrows: Vec<Vector3> = Vec::new();
        let mut road_trim_nodes = HashSet::new();
        let mut sidewalk_trim_nodes = HashSet::new();
        let mut lane_connections = Vec::new();
        let mut sidewalk_corners = Vec::new();
        const STEP: f32 = 4.0;
        const H_OFF: f32 = 0.15;

        // Debug geometry follows the same successfully-built junctions as the
        // road renderer: stop approach vectors at the mouth, then draw explicit
        // lane and sidewalk connections through the junction.
        for node in &roads.nodes {
            if let Some(triangles) = roads.junction_triangles(node.id, terrain) {
                if !triangles.is_empty() {
                    road_trim_nodes.insert(node.id);
                    lane_connections.extend(roads.lane_connections(node.id, terrain));
                }
            }
            if let Some(corners) = roads.junction_corners(node.id, terrain) {
                sidewalk_trim_nodes.insert(node.id);
                sidewalk_corners.extend(corners);
            }
        }

        for seg in &roads.segments {
            let Some(profile) = roads.get_profile(seg.profile_id) else {
                continue;
            };
            let length = seg.length;
            if length <= 0.0 {
                continue;
            }
            let road_start = if road_trim_nodes.contains(&seg.a) {
                roads.junction_trim_distance(seg.a, seg.id).unwrap_or(0.0)
            } else {
                0.0
            };
            let road_end = if road_trim_nodes.contains(&seg.b) {
                (length - roads.junction_trim_distance(seg.b, seg.id).unwrap_or(0.0))
                    .max(road_start)
            } else {
                length
            };
            let n = (((road_end - road_start) / STEP).ceil() as usize).max(1);
            for side in 0..2u8 {
                let lane_count = profile.lane_count_on(side);
                for lane in 0..lane_count {
                    let mut prev: Option<Vector3> = None;
                    for i in 0..=n {
                        let d = road_start + (road_end - road_start) * i as f32 / n as f32;
                        let p = roads.lane_point_on_side(seg.id, side, lane, d);
                        let h = roads.height_at_distance(seg.id, d, terrain) + H_OFF;
                        let point = Vector3::new(p[0], h, p[1]);
                        if let Some(previous) = prev {
                            lane_lines.push(previous);
                            lane_lines.push(point);
                        }
                        prev = Some(point);
                    }
                }
                if profile.sidewalk_width_on(side) > 0.01 {
                    let sidewalk_start = if sidewalk_trim_nodes.contains(&seg.a) {
                        roads
                            .junction_sidewalk_trim_distance(seg.a, seg.id, side)
                            .unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    let sidewalk_end = if sidewalk_trim_nodes.contains(&seg.b) {
                        (length
                            - roads
                                .junction_sidewalk_trim_distance(seg.b, seg.id, side)
                                .unwrap_or(0.0))
                        .max(sidewalk_start)
                    } else {
                        length
                    };
                    let sidewalk_steps =
                        (((sidewalk_end - sidewalk_start) / STEP).ceil() as usize).max(1);
                    let mut prev: Option<Vector3> = None;
                    for i in 0..=sidewalk_steps {
                        let d = sidewalk_start
                            + (sidewalk_end - sidewalk_start) * i as f32 / sidewalk_steps as f32;
                        let p = roads.sidewalk_point(seg.id, side, d);
                        let h = roads.height_at_distance(seg.id, d, terrain) + H_OFF;
                        let point = Vector3::new(p[0], h, p[1]);
                        if let Some(previous) = prev {
                            sidewalk_lines.push(previous);
                            sidewalk_lines.push(point);
                        }
                        prev = Some(point);
                    }
                }
            }

            // Only one-way roads receive direction arrows. Keep arrows outside
            // the trimmed junction footprint as well.
            let arrow_side = match profile.effective_direction() {
                RoadDirection::OneWayAToB => Some((sim::RoadProfile::travel_side(true), 1.0f32)),
                RoadDirection::OneWayBToA => Some((sim::RoadProfile::travel_side(false), -1.0f32)),
                RoadDirection::TwoWay => None,
            };
            if let Some((side, direction_sign)) = arrow_side {
                if profile.lane_count_on(side) > 0 {
                    let lateral = if side == 0 {
                        profile.carriageway_width_on(0) * 0.5
                    } else {
                        -profile.carriageway_width_on(1) * 0.5
                    };
                    let mut d = (road_start + 10.0).max(10.0);
                    while d < road_end - 4.0 {
                        let (center, tangent) = roads.centerline_at(seg.id, d);
                        let dir = [tangent[0] * direction_sign, tangent[1] * direction_sign];
                        let road_left = [-tangent[1], tangent[0]];
                        let side_vec = [-dir[1], dir[0]];
                        let origin = [
                            center[0] + road_left[0] * lateral,
                            center[1] + road_left[1] * lateral,
                        ];
                        let h = roads.height_at_distance(seg.id, d, terrain) + 0.28;
                        let tip = [origin[0] + dir[0] * 1.1, origin[1] + dir[1] * 1.1];
                        let stem = [origin[0] - dir[0] * 0.65, origin[1] - dir[1] * 0.65];
                        let wing_base = [origin[0] + dir[0] * 0.45, origin[1] + dir[1] * 0.45];
                        let wing = 0.42;
                        let left = [
                            wing_base[0] + side_vec[0] * wing,
                            wing_base[1] + side_vec[1] * wing,
                        ];
                        let right = [
                            wing_base[0] - side_vec[0] * wing,
                            wing_base[1] - side_vec[1] * wing,
                        ];
                        one_way_arrows.push(Vector3::new(stem[0], h, stem[1]));
                        one_way_arrows.push(Vector3::new(tip[0], h, tip[1]));
                        one_way_arrows.push(Vector3::new(tip[0], h, tip[1]));
                        one_way_arrows.push(Vector3::new(left[0], h, left[1]));
                        one_way_arrows.push(Vector3::new(tip[0], h, tip[1]));
                        one_way_arrows.push(Vector3::new(right[0], h, right[1]));
                        d += 22.0;
                    }
                }
            }
        }

        // Lane connectors are real solver output, not straight extensions of
        // the approach lanes. Keep each connector as a separate line segment.
        for connection in lane_connections {
            for pair in connection.points.windows(2) {
                let a = pair[0];
                let b = pair[1];
                lane_lines.push(Vector3::new(a[0], a[1] + H_OFF, a[2]));
                lane_lines.push(Vector3::new(b[0], b[1] + H_OFF, b[2]));
            }
        }
        for corner in sidewalk_corners {
            // The sidewalk debug path represents the pedestrian centerline,
            // not both edges of the paved strip.
            let centerline: Vec<[f32; 3]> = corner
                .walk_inner
                .iter()
                .zip(corner.walk_outer.iter())
                .map(|(inner, outer)| {
                    [
                        (inner[0] + outer[0]) * 0.5,
                        (inner[1] + outer[1]) * 0.5,
                        (inner[2] + outer[2]) * 0.5,
                    ]
                })
                .collect();
            for pair in centerline.windows(2) {
                let a = pair[0];
                let b = pair[1];
                sidewalk_lines.push(Vector3::new(a[0], a[1] + H_OFF, a[2]));
                sidewalk_lines.push(Vector3::new(b[0], b[1] + H_OFF, b[2]));
            }
        }

        for node in &sim.roads.nodes {
            for connection in sim.roads.dead_end_lane_connections(node.id, &sim.terrain) {
                push_debug_path(&mut lane_lines, &connection.points, H_OFF);
            }
            if let Some(points) = sim.roads.dead_end_sidewalk_loop(node.id, &sim.terrain) {
                push_debug_path(&mut sidewalk_lines, &points, H_OFF);
            }
        }

        let mut out = VarDictionary::new();
        out.set(
            "lane_lines",
            &PackedVector3Array::from(lane_lines.as_slice()),
        );
        out.set(
            "sidewalk_lines",
            &PackedVector3Array::from(sidewalk_lines.as_slice()),
        );
        out.set(
            "one_way_arrows",
            &PackedVector3Array::from(one_way_arrows.as_slice()),
        );
        out
    }
}
