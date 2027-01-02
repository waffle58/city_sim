//! Road editing, profiles and picking.

use godot::prelude::*;
use sim::{CurveType, RoadDirection, RoadProfile};

use crate::CityBridge;
use crate::road_mesh::{build_road_mesh_data, road_mesh_data_to_dictionary};

#[godot_api(secondary)]
impl CityBridge {
    /// Levelled starting ground as x, z, radius; zero when the city has none.
    #[func]
    fn get_start_area(&self) -> Vector3 {
        let area = self.sim.as_ref().and_then(|s| s.roads.start_area);
        area.map_or(Vector3::ZERO, |[x, z, r]| Vector3::new(x, z, r))
    }

    /// Roads that leave the city: id, node, route, position, direction
    /// (outward), lanes_in and lanes_out.
    #[func]
    fn get_outside_connections(&self) -> Array<VarDictionary> {
        let Some(sim) = &self.sim else {
            return Array::new();
        };
        sim.roads
            .outside_connections()
            .map(|c| {
                let mut out = VarDictionary::new();
                out.set("id", c.id as i64);
                out.set("node", c.node_id as i64);
                out.set("route", c.route);
                out.set("position", Vector3::from_array(c.position));
                out.set("direction", Vector2::from_array(c.direction));
                out.set("lanes_in", c.lanes_in as i64);
                out.set("lanes_out", c.lanes_out as i64);
                out
            })
            .collect()
    }

    #[func]
    fn get_roads_revision(&self) -> u32 {
        self.sim.as_ref().map(|s| s.roads.revision).unwrap_or(0)
    }

    #[func]
    fn add_road_node(&mut self, x: f32, y: f32) -> i32 {
        let Some(sim) = self.sim.as_mut() else {
            return -1;
        };
        sim.add_road_node([x, y]) as i32
    }

    /// Preview proposed auto-intersections without changing the graph.
    /// Height of the deck at a node: a fixed road's own, else the ground.
    #[func]
    fn get_road_node_height(&self, node: i32) -> f32 {
        let Some(sim) = &self.sim else {
            return 0.0;
        };
        let Some(at) = sim.roads.get_node(node.max(0) as u32) else {
            return 0.0;
        };
        sim.roads
            .neighbors(at.id)
            .iter()
            .find_map(|&(_, id)| {
                let segment = sim.roads.get_segment(id)?;
                match segment.elevation {
                    sim::ElevationMode::Fixed { a, b } => {
                        Some(if segment.a == at.id { a } else { b })
                    }
                    sim::ElevationMode::Follow => None,
                }
            })
            .unwrap_or_else(|| sim.terrain.height_at_world(at.pos[0], at.pos[1]))
    }

    /// Junctions a road at these end heights would make.
    #[func]
    fn preview_elevated_crossings(
        &self,
        start_node: i32,
        end: Vector2,
        curve_kind: i32,
        ctrl_a: Vector2,
        ctrl_b: Vector2,
        heights: Vector2,
    ) -> PackedVector2Array {
        let Some(sim) = self.sim.as_ref().filter(|_| start_node >= 0) else {
            return PackedVector2Array::new();
        };
        let elevation = sim::ElevationMode::Fixed {
            a: heights.x,
            b: heights.y,
        };
        sim.roads
            .preview_crossings_over(
                start_node as u32,
                [end.x, end.y],
                tool_curve(curve_kind, ctrl_a, ctrl_b),
                elevation,
                &sim.terrain,
            )
            .iter()
            .map(|p| Vector2::new(p[0], p[1]))
            .collect()
    }

    /// Deck height `distance` metres along a road.
    #[func]
    fn get_road_height_at(&self, seg_id: i32, distance: f32) -> f32 {
        self.sim.as_ref().filter(|_| seg_id >= 0).map_or(0.0, |sim| {
            sim.roads
                .height_at_distance(seg_id as u32, distance, &sim.terrain)
        })
    }

    /// Curve kinds as in `preview_road_intersections` (0, 1, 2).
    #[func]
    fn add_elevated_road(
        &mut self,
        a: i32,
        b: i32,
        profile_id: i32,
        curve_kind: i32,
        ctrl_a: Vector2,
        ctrl_b: Vector2,
        heights: Vector2,
    ) -> VarDictionary {
        let mut out = VarDictionary::new();
        let Some(sim) = self.sim.as_mut().filter(|_| a >= 0 && b >= 0 && profile_id >= 0) else {
            return out;
        };
        let curve = tool_curve(curve_kind, ctrl_a, ctrl_b);
        let heights = [heights.x, heights.y];
        match sim.add_elevated_road(a as u32, b as u32, profile_id as u32, curve, heights) {
            Ok(ids) => {
                out.set("count", ids.len() as i32);
                out.set("last_id", *ids.last().unwrap_or(&0) as i32);
            }
            Err(e) => {
                godot_warn!("add_elevated_road failed: {}", e);
                out.set("reason", e.as_str());
            }
        }
        out
    }

    /// Why the player may not build this road, or "". Curve kinds as in
    /// `preview_road_intersections`; `heights` only counts for a raised road.
    #[func]
    fn get_road_refusal(
        &self,
        from: Vector2,
        to: Vector2,
        profile_id: i32,
        curve_kind: i32,
        ctrl_a: Vector2,
        ctrl_b: Vector2,
        raised: bool,
        heights: Vector2,
    ) -> GString {
        let reason = self.sim.as_ref().zip(u32::try_from(profile_id).ok()).and_then(|(sim, id)| {
            let curve = tool_curve(curve_kind, ctrl_a, ctrl_b);
            let heights = raised.then_some([heights.x, heights.y]);
            sim.road_refusal([from.x, from.y], [to.x, to.y], id, curve.as_ref(), heights)
        });
        GString::from(reason.unwrap_or_default().as_str())
    }

    /// Fixed-height road centrelines with their half widths, for the piers and
    /// banks under them. Map bridges bring their own.
    #[func]
    fn get_elevated_spans(&self) -> Array<VarDictionary> {
        let mut out = Array::new();
        let Some(sim) = &self.sim else {
            return out;
        };
        let bridges: Vec<&[[f32; 3]]> = sim
            .terrain
            .map()
            .map(|map| {
                map.roads
                    .iter()
                    .filter(|r| r.is_bridge)
                    .map(|r| r.points.as_slice())
                    .collect()
            })
            .unwrap_or_default();
        for segment in &sim.roads.segments {
            let sim::ElevationMode::Fixed { .. } = segment.elevation else {
                continue;
            };
            let Some(profile) = sim.roads.get_profile(segment.profile_id) else {
                continue;
            };
            // The whole segment must follow the bridge: one crossing it keeps its piers.
            if [0.1, 0.5, 0.9].iter().all(|f| {
                let at = sim.roads.centerline_at(segment.id, segment.length * f).0;
                bridges.iter().any(|line| near_line(line, at, 12.0))
            }) {
                continue;
            }
            let count = (segment.length / 4.0).ceil().max(1.0) as usize;
            let points: PackedVector3Array = (0..=count)
                .map(|i| {
                    let d = segment.length * i as f32 / count as f32;
                    let at = sim.roads.centerline_at(segment.id, d).0;
                    let y = sim.roads.height_at_distance(segment.id, d, &sim.terrain);
                    Vector3::new(at[0], y, at[1])
                })
                .collect();
            let outer = [0, 1]
                .map(|side| profile.cross_section_on(side).sidewalk_outer.abs())
                .into_iter()
                .fold(profile.width * 0.5, f32::max);
            let mut span = VarDictionary::new();
            span.set("points", &points);
            span.set("half_width", outer);
            out.push(&span);
        }
        out
    }

    /// The same Roads intersection query is used when the segment is committed.
    #[func]
    fn preview_road_intersections(
        &self,
        start_node: i32,
        end_x: f32,
        end_y: f32,
        curve_kind: i32,
        ctrl_a_x: f32,
        ctrl_a_y: f32,
        ctrl_b_x: f32,
        ctrl_b_y: f32,
    ) -> PackedVector2Array {
        if start_node < 0 {
            return PackedVector2Array::new();
        }
        let Some(sim) = &self.sim else {
            return PackedVector2Array::new();
        };
        let curve = match curve_kind {
            1 => Some(CurveType::CubicBezier {
                ctrl_a: [ctrl_a_x, ctrl_a_y],
                ctrl_b: [ctrl_b_x, ctrl_b_y],
            }),
            2 => Some(CurveType::QuadraticBezier {
                ctrl: [ctrl_a_x, ctrl_a_y],
            }),
            3 => {
                let Some(start) = sim.roads.get_node(start_node as u32) else {
                    return PackedVector2Array::new();
                };
                let Some(curve) =
                    sim::Roads::circular_arc_curve(start.pos, [end_x, end_y], [ctrl_a_x, ctrl_a_y])
                else {
                    return PackedVector2Array::new();
                };
                Some(curve)
            }
            _ => None,
        };
        let points = sim.roads.preview_crossings_over(
            start_node as u32,
            [end_x, end_y],
            curve,
            sim::ElevationMode::Follow,
            &sim.terrain,
        );
        let converted: Vec<Vector2> = points.iter().map(|p| Vector2::new(p[0], p[1])).collect();
        PackedVector2Array::from(converted.as_slice())
    }

    #[func]
    fn add_road_segment(
        &mut self,
        a: i32,
        b: i32,
        auto_intersect: bool,
        profile_id: i32,
    ) -> VarDictionary {
        if a < 0 || b < 0 || profile_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = self.sim.as_mut() else {
            return VarDictionary::new();
        };
        let result = if auto_intersect {
            sim.add_road_segment_auto(a as u32, b as u32, profile_id as u32)
        } else {
            sim.add_road_segment(a as u32, b as u32, profile_id as u32)
                .map(|id| vec![id])
        };
        match result {
            Ok(ids) => {
                let mut out = VarDictionary::new();
                out.set("count", ids.len() as i32);
                out.set("last_id", *ids.last().unwrap_or(&0) as i32);
                out
            }
            Err(e) => {
                godot_warn!("add_road_segment failed: {}", e);
                VarDictionary::new()
            }
        }
    }

    #[func]
    fn add_road_segment_curved(
        &mut self,
        a: i32,
        b: i32,
        ctrl_a_x: f32,
        ctrl_a_y: f32,
        ctrl_b_x: f32,
        ctrl_b_y: f32,
        auto_intersect: bool,
        profile_id: i32,
    ) -> VarDictionary {
        if a < 0 || b < 0 || profile_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = self.sim.as_mut() else {
            return VarDictionary::new();
        };
        let result = if auto_intersect {
            sim.add_road_segment_curved_auto(
                a as u32,
                b as u32,
                profile_id as u32,
                [ctrl_a_x, ctrl_a_y],
                [ctrl_b_x, ctrl_b_y],
            )
        } else {
            sim.add_road_segment_curved(
                a as u32,
                b as u32,
                profile_id as u32,
                [ctrl_a_x, ctrl_a_y],
                [ctrl_b_x, ctrl_b_y],
            )
            .map(|id| vec![id])
        };
        match result {
            Ok(ids) => {
                let mut out = VarDictionary::new();
                out.set("count", ids.len() as i32);
                out.set("last_id", *ids.last().unwrap_or(&0) as i32);
                out
            }
            Err(e) => {
                godot_warn!("add_road_segment_curved failed: {}", e);
                VarDictionary::new()
            }
        }
    }

    #[func]
    fn add_road_segment_quadratic(
        &mut self,
        a: i32,
        b: i32,
        ctrl_x: f32,
        ctrl_y: f32,
        auto_intersect: bool,
        profile_id: i32,
    ) -> VarDictionary {
        if a < 0 || b < 0 || profile_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = self.sim.as_mut() else {
            return VarDictionary::new();
        };
        let result = if auto_intersect {
            sim.add_road_segment_quadratic_auto(
                a as u32,
                b as u32,
                profile_id as u32,
                [ctrl_x, ctrl_y],
            )
        } else {
            sim.add_road_segment_quadratic(a as u32, b as u32, profile_id as u32, [ctrl_x, ctrl_y])
                .map(|id| vec![id])
        };
        match result {
            Ok(ids) => {
                let mut out = VarDictionary::new();
                out.set("count", ids.len() as i32);
                out.set("last_id", *ids.last().unwrap_or(&0) as i32);
                out
            }
            Err(e) => {
                godot_warn!("add_road_segment_quadratic failed: {}", e);
                VarDictionary::new()
            }
        }
    }

    #[func]
    fn add_road_segment_arc(
        &mut self,
        a: i32,
        b: i32,
        through_x: f32,
        through_y: f32,
        auto_intersect: bool,
        profile_id: i32,
    ) -> VarDictionary {
        if a < 0 || b < 0 || profile_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = self.sim.as_mut() else {
            return VarDictionary::new();
        };
        let through = [through_x, through_y];
        let result = if auto_intersect {
            sim.add_road_segment_arc_auto(a as u32, b as u32, profile_id as u32, through)
        } else {
            sim.add_road_segment_arc(a as u32, b as u32, profile_id as u32, through)
                .map(|id| vec![id])
        };
        match result {
            Ok(ids) => {
                let mut out = VarDictionary::new();
                out.set("count", ids.len() as i32);
                out.set("last_id", *ids.last().unwrap_or(&0) as i32);
                out
            }
            Err(error) => {
                godot_warn!("add_road_segment_arc failed: {}", error);
                VarDictionary::new()
            }
        }
    }

    #[func]
    fn sample_circular_arc(
        &self,
        start_x: f32,
        start_y: f32,
        end_x: f32,
        end_y: f32,
        through_x: f32,
        through_y: f32,
    ) -> PackedVector2Array {
        let Some(points) = sim::Roads::sample_circular_arc(
            [start_x, start_y],
            [end_x, end_y],
            [through_x, through_y],
            32,
        ) else {
            return PackedVector2Array::new();
        };
        let converted: Vec<Vector2> = points
            .into_iter()
            .map(|point| Vector2::new(point[0], point[1]))
            .collect();
        PackedVector2Array::from(converted.as_slice())
    }

    /// 4 floats per intersection node: x, y, id, degree. Only includes nodes with
    /// degree >= 3 (T-junctions and crosses).
    #[func]
    fn get_intersection_nodes_buffer(&self) -> PackedFloat32Array {
        let Some(sim) = &self.sim else {
            return PackedFloat32Array::new();
        };
        let mut buf = Vec::new();
        for node in &sim.roads.nodes {
            let degree = sim.roads.neighbors(node.id).len();
            if degree >= 3 {
                buf.extend_from_slice(&[node.pos[0], node.pos[1], node.id as f32, degree as f32]);
            }
        }
        PackedFloat32Array::from(buf.as_slice())
    }

    #[func]
    fn snap_curve_endpoint(&self, node_id: i32, ctrl_x: f32, ctrl_y: f32) -> Vector2 {
        if node_id < 0 {
            return Vector2::new(ctrl_x, ctrl_y);
        }
        let Some(sim) = &self.sim else {
            return Vector2::new(ctrl_x, ctrl_y);
        };
        let snapped = sim
            .roads
            .snap_curve_endpoint(node_id as u32, [ctrl_x, ctrl_y]);
        Vector2::new(snapped[0], snapped[1])
    }

    #[func]
    fn quadratic_control_aligned_to_roads(
        &self,
        start_node: i32,
        end_node: i32,
        cursor_x: f32,
        cursor_y: f32,
    ) -> Vector2 {
        if start_node < 0 || end_node < 0 {
            return Vector2::new(cursor_x, cursor_y);
        }
        let Some(sim) = &self.sim else {
            return Vector2::new(cursor_x, cursor_y);
        };
        let control = sim
            .roads
            .quadratic_control_aligned_to_node_tangents(
                start_node as u32,
                end_node as u32,
                [cursor_x, cursor_y],
            )
            .unwrap_or([cursor_x, cursor_y]);
        Vector2::new(control[0], control[1])
    }

    #[func]
    fn get_road_node_count(&self) -> u32 {
        self.sim
            .as_ref()
            .map(|s| s.roads.nodes.len() as u32)
            .unwrap_or(0)
    }

    #[func]
    fn get_road_profiles(&self) -> Array<VarDictionary> {
        let mut out = Array::<VarDictionary>::new();
        let Some(sim) = &self.sim else {
            return out;
        };
        for profile in &sim.roads.profiles {
            let mut item = VarDictionary::new();
            item.set("id", profile.id as i64);
            item.set("name", profile.name.clone());
            item.set("category", profile.category.clone());
            item.set("width", profile.width);
            item.set(
                "lanes",
                (profile.lane_count_on(0) + profile.lane_count_on(1)) as i32,
            );
            item.set("left_lanes", profile.lane_count_on(1) as i32);
            item.set("right_lanes", profile.lane_count_on(0) as i32);
            item.set(
                "direction",
                match profile.effective_direction() {
                    RoadDirection::TwoWay => "two_way",
                    RoadDirection::OneWayAToB => "one_way_a_to_b",
                    RoadDirection::OneWayBToA => "one_way_b_to_a",
                },
            );
            item.set("speed_limit", profile.speed_limit);
            item.set("surface", profile.surface.clone());
            item.set("sidewalk_width", profile.sidewalk_width);
            item.set("shoulder_width", profile.shoulder_width);
            item.set("left_sidewalk_width", profile.sidewalk_width_on(1));
            item.set("right_sidewalk_width", profile.sidewalk_width_on(0));
            item.set("left_shoulder_width", profile.shoulder_width_on(1));
            item.set("right_shoulder_width", profile.shoulder_width_on(0));
            item.set("median_width", profile.median_width);
            item.set("terrain_blend_width", profile.terrain_blend_width);
            item.set("terrain_offset", profile.terrain_offset);
            item.set("carriageway_width", profile.carriageway_width());
            item.set("lane_width", profile.lane_width());
            item.set("center_marking_style", profile.center_marking_style.clone());
            item.set("center_marking_color", profile.center_marking_color.clone());
            item.set("lane_marking_style", profile.lane_marking_style.clone());
            item.set("lane_marking_color", profile.lane_marking_color.clone());
            item.set("edge_marking_color", profile.edge_marking_color.clone());
            item.set("curb_height", profile.curb_height);
            item.set("curb_width", profile.curb_width);
            out.push(&item);
        }
        out
    }

    #[func]
    fn create_road_profile(
        &mut self,
        name: GString,
        category: GString,
        width: f32,
        left_lanes: i32,
        right_lanes: i32,
        direction: GString,
        speed_limit: f32,
        surface: GString,
        sidewalks: Vector2,
        shoulders: Vector2,
        markings: PackedStringArray,
        curb: Vector2,
        terrain_adjustments: Vector2,
    ) -> i64 {
        let [
            center_style,
            center_color,
            lane_style,
            lane_color,
            edge_color,
        ] = markings.as_slice()
        else {
            godot_warn!(
                "create_road_profile: expected 5 marking values, got {}",
                markings.len()
            );
            return -1;
        };
        let Some(sim) = self.sim.as_mut() else {
            return -1;
        };
        let direction = match direction.to_string().as_str() {
            "one_way_a_to_b" => RoadDirection::OneWayAToB,
            "one_way_b_to_a" => RoadDirection::OneWayBToA,
            _ => RoadDirection::TwoWay,
        };
        let left = left_lanes.clamp(0, 32) as u8;
        let right = right_lanes.clamp(0, 32) as u8;
        let profile = RoadProfile {
            id: 0,
            name: name.to_string(),
            category: category.to_string(),
            width,
            lanes: (left as u16 + right as u16).min(32) as u8,
            left_lanes: Some(left),
            right_lanes: Some(right),
            direction,
            speed_limit,
            surface: surface.to_string(),
            sidewalk_width: (sidewalks.x + sidewalks.y) * 0.5,
            shoulder_width: (shoulders.x + shoulders.y) * 0.5,
            left_sidewalk_width: Some(sidewalks.x),
            right_sidewalk_width: Some(sidewalks.y),
            left_shoulder_width: Some(shoulders.x),
            right_shoulder_width: Some(shoulders.y),
            median_width: 0.0,
            terrain_blend_width: terrain_adjustments.x,
            terrain_offset: terrain_adjustments.y,
            center_marking_style: center_style.to_string(),
            center_marking_color: center_color.to_string(),
            lane_marking_style: lane_style.to_string(),
            lane_marking_color: lane_color.to_string(),
            edge_marking_color: edge_color.to_string(),
            curb_height: curb.x,
            curb_width: curb.y,
        };
        match sim.roads.add_profile(profile) {
            Ok(id) => id as i64,
            Err(error) => {
                godot_warn!("create_road_profile failed: {}", error);
                -1
            }
        }
    }

    #[func]
    fn update_road_profile(
        &mut self,
        id: i64,
        name: GString,
        category: GString,
        width: f32,
        left_lanes: i32,
        right_lanes: i32,
        direction: GString,
        speed_limit: f32,
        surface: GString,
        sidewalks: Vector2,
        shoulders: Vector2,
        markings: PackedStringArray,
        curb: Vector2,
        terrain_adjustments: Vector2,
    ) -> bool {
        if id < 0 {
            return false;
        }
        let [
            center_style,
            center_color,
            lane_style,
            lane_color,
            edge_color,
        ] = markings.as_slice()
        else {
            godot_warn!(
                "update_road_profile: expected 5 marking values, got {}",
                markings.len()
            );
            return false;
        };
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        let direction = match direction.to_string().as_str() {
            "one_way_a_to_b" => RoadDirection::OneWayAToB,
            "one_way_b_to_a" => RoadDirection::OneWayBToA,
            _ => RoadDirection::TwoWay,
        };
        let Some(mut profile) = sim.roads.get_profile(id as u32).cloned() else {
            return false;
        };
        let left = left_lanes.clamp(0, 32) as u8;
        let right = right_lanes.clamp(0, 32) as u8;
        profile.name = name.to_string();
        profile.category = category.to_string();
        profile.width = width;
        profile.lanes = (left as u16 + right as u16).min(32) as u8;
        profile.left_lanes = Some(left);
        profile.right_lanes = Some(right);
        profile.direction = direction;
        profile.speed_limit = speed_limit;
        profile.surface = surface.to_string();
        profile.sidewalk_width = (sidewalks.x + sidewalks.y) * 0.5;
        profile.shoulder_width = (shoulders.x + shoulders.y) * 0.5;
        profile.left_sidewalk_width = Some(sidewalks.x);
        profile.right_sidewalk_width = Some(sidewalks.y);
        profile.left_shoulder_width = Some(shoulders.x);
        profile.right_shoulder_width = Some(shoulders.y);
        profile.terrain_blend_width = terrain_adjustments.x;
        profile.terrain_offset = terrain_adjustments.y;
        profile.center_marking_style = center_style.to_string();
        profile.center_marking_color = center_color.to_string();
        profile.lane_marking_style = lane_style.to_string();
        profile.lane_marking_color = lane_color.to_string();
        profile.edge_marking_color = edge_color.to_string();
        profile.curb_height = curb.x;
        profile.curb_width = curb.y;
        match sim.update_road_profile(id as u32, profile) {
            Ok(()) => true,
            Err(error) => {
                godot_warn!("update_road_profile failed: {}", error);
                false
            }
        }
    }

    #[func]
    fn delete_road_profile(&mut self, id: i64) -> bool {
        if id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        match sim.roads.delete_profile(id as u32) {
            Ok(()) => true,
            Err(error) => {
                godot_warn!("delete_road_profile failed: {}", error);
                false
            }
        }
    }

    /// Number of segments using a road type.
    #[func]
    fn get_road_profile_usage(&self, id: i64) -> i32 {
        self.sim.as_ref().map_or(0, |s| {
            let used = s.roads.segments.iter();
            used.filter(|seg| i64::from(seg.profile_id) == id).count() as i32
        })
    }

    #[func]
    fn set_road_segment_profile(&mut self, segment_id: i64, profile_id: i64) -> bool {
        if segment_id < 0 || profile_id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.set_road_segment_profile(segment_id as u32, profile_id as u32)
    }

    #[func]
    fn get_road_segment_count(&self) -> u32 {
        self.sim
            .as_ref()
            .map(|s| s.roads.segments.len() as u32)
            .unwrap_or(0)
    }

    #[func]
    fn cancel_road_nodes(&mut self, node_ids: PackedInt32Array) -> i32 {
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        let ids: Vec<u32> = (0..node_ids.len())
            .filter_map(|index| {
                let id = node_ids[index];
                (id >= 0).then_some(id as u32)
            })
            .collect();
        sim.cancel_road_nodes(&ids) as i32
    }

    #[func]
    fn prune_orphan_road_nodes(&mut self) -> i32 {
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        sim.roads.prune_orphan_nodes() as i32
    }

    /// 3 floats per node: x, y, id. For debug rendering / picking.
    /// id as f32 is exact up to 16M — more than enough.
    #[func]
    fn get_road_nodes_buffer(&self) -> PackedFloat32Array {
        let Some(s) = &self.sim else {
            return PackedFloat32Array::new();
        };
        let mut buf = Vec::with_capacity(s.roads.nodes.len() * 3);
        for n in &s.roads.nodes {
            buf.extend_from_slice(&[n.pos[0], n.pos[1], n.id as f32]);
        }
        PackedFloat32Array::from(buf.as_slice())
    }

    #[func]
    fn get_road_tangents_at_node(&self, node_id: i64) -> PackedVector2Array {
        if node_id < 0 {
            return PackedVector2Array::new();
        }
        let Some(sim) = &self.sim else {
            return PackedVector2Array::new();
        };
        let tangents: Vec<Vector2> = sim
            .roads
            .road_tangents_at_node(node_id as u32)
            .into_iter()
            .map(|tangent| Vector2::new(tangent[0], tangent[1]))
            .collect();
        PackedVector2Array::from(tangents.as_slice())
    }

    #[func]
    fn get_road_segments_buffer(&self) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        road_mesh_data_to_dictionary(build_road_mesh_data(&sim.roads, &sim.terrain, None))
    }

    #[func]
    fn split_road_segment(&mut self, seg_id: i32, d: f32) -> i32 {
        if seg_id < 0 {
            return -1;
        }
        let Some(sim) = self.sim.as_mut() else {
            return -1;
        };
        match sim.split_road_segment(seg_id as u32, d) {
            Some(node_id) => node_id as i32,
            None => {
                godot_warn!("split_road_segment failed (seg={}, d={})", seg_id, d);
                -1
            }
        }
    }

    #[func]
    fn closest_road_segment(&self, x: f32, y: f32, radius: f32) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let Some((seg_id, d, wp)) = sim.roads.closest_segment([x, y], radius) else {
            return VarDictionary::new();
        };
        let mut out = VarDictionary::new();
        let Some(seg) = sim.roads.get_segment(seg_id) else {
            return VarDictionary::new();
        };
        let t = if seg.length > 0.0 {
            (d / seg.length).clamp(0.01, 0.99)
        } else {
            0.5
        };
        out.set("seg_id", seg_id as i32);
        out.set("d", d);
        out.set("t", t);
        out.set("world_x", wp[0]);
        out.set("world_y", wp[1]);
        out
    }

    #[func]
    fn ray_hit_road(
        &self,
        origin_x: f32,
        origin_y: f32,
        dir_x: f32,
        dir_y: f32,
        max_range: f32,
    ) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        match sim
            .roads
            .ray_hit_road([origin_x, origin_y], [dir_x, dir_y], max_range)
        {
            Some((seg_id, d, wp)) => {
                let mut out = VarDictionary::new();
                out.set("seg_id", seg_id as i32);
                out.set("d", d);
                out.set("world_x", wp[0]);
                out.set("world_y", wp[1]);
                out
            }
            None => VarDictionary::new(),
        }
    }

    #[func]
    fn ray_hit_road_from_node(
        &self,
        node_id: i64,
        dir_x: f32,
        dir_y: f32,
        max_range: f32,
    ) -> VarDictionary {
        if node_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        match sim
            .roads
            .ray_hit_road_from_node(node_id as u32, [dir_x, dir_y], max_range)
        {
            Some((seg_id, d, wp)) => {
                let mut out = VarDictionary::new();
                out.set("seg_id", seg_id as i32);
                out.set("d", d);
                out.set("world_x", wp[0]);
                out.set("world_y", wp[1]);
                out
            }
            None => VarDictionary::new(),
        }
    }

    #[func]
    fn pick_road_node(&self, x: f32, y: f32, radius: f32) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let Some(id) = sim.roads.pick_node([x, y], radius) else {
            return VarDictionary::new();
        };
        let pos = sim.roads.get_node(id).map(|n| n.pos).unwrap_or([0.0, 0.0]);
        let mut out = VarDictionary::new();
        out.set("id", id as i32);
        out.set("x", pos[0]);
        out.set("y", pos[1]);
        out
    }

    /// Remember the road graph before an edit; the token restores it.
    #[func]
    fn snapshot_roads(&mut self) -> i64 {
        let Some(sim) = self.sim.as_ref() else {
            return -1;
        };
        self.road_undo_serial += 1;
        let snapshot = (self.road_undo_serial, sim.snapshot_roads());
        self.road_undo.push_back(snapshot);
        // One more than the tool manager's undo list holds.
        if self.road_undo.len() > 65 {
            self.road_undo.pop_front();
        }
        self.road_undo_serial
    }

    /// Restore and forget a snapshot. False when the token is not held.
    #[func]
    fn restore_roads(&mut self, token: i64) -> bool {
        let Some(index) = self.road_undo.iter().position(|(t, _)| *t == token) else {
            return false;
        };
        let (Some(sim), Some((_, snapshot))) = (self.sim.as_mut(), self.road_undo.remove(index))
        else {
            return false;
        };
        sim.restore_roads(&snapshot);
        true
    }

    /// Forget a snapshot of an edit that changed nothing.
    #[func]
    fn drop_road_snapshot(&mut self, token: i64) {
        self.road_undo.retain(|(t, _)| *t != token);
    }

    #[func]
    fn delete_road_segment(&mut self, seg_id: i32) -> bool {
        if seg_id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.delete_road_segment(seg_id as u32)
    }

    #[func]
    fn delete_road_node(&mut self, node_id: i32) -> bool {
        if node_id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.delete_road_node(node_id as u32)
    }

    #[func]
    fn move_road_node(&mut self, node_id: i32, x: f32, y: f32) -> bool {
        if node_id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.move_road_node(node_id as u32, [x, y])
    }

    #[func]
    fn move_road_nodes(
        &mut self,
        ids: PackedInt32Array,
        xs: PackedFloat32Array,
        ys: PackedFloat32Array,
    ) -> i32 {
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        let n = ids.len().min(xs.len()).min(ys.len());
        let mut moves: Vec<(u32, [f32; 2])> = Vec::with_capacity(n);
        for i in 0..n {
            if ids[i] < 0 {
                continue;
            }
            moves.push((ids[i] as u32, [xs[i], ys[i]]));
        }
        sim.move_road_nodes(&moves) as i32
    }

    #[func]
    fn drag_road_segment(&mut self, seg_id: i32, t0: f32, x: f32, y: f32) -> bool {
        if seg_id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.drag_road_segment_to(seg_id as u32, t0.clamp(0.01, 0.99), [x, y])
    }

    #[func]
    fn get_road_segment_curve_controls(&self, seg_id: i32) -> PackedVector2Array {
        if seg_id < 0 {
            return PackedVector2Array::new();
        }
        let Some(sim) = &self.sim else {
            return PackedVector2Array::new();
        };
        let controls: Vec<Vector2> = sim
            .roads
            .segment_curve_controls(seg_id as u32)
            .into_iter()
            .map(|point| Vector2::new(point[0], point[1]))
            .collect();
        PackedVector2Array::from(controls.as_slice())
    }

    #[func]
    fn get_road_segment_endpoints(&self, seg_id: i32) -> PackedVector2Array {
        if seg_id < 0 {
            return PackedVector2Array::new();
        }
        let Some(sim) = &self.sim else {
            return PackedVector2Array::new();
        };
        let Some(segment) = sim.roads.get_segment(seg_id as u32) else {
            return PackedVector2Array::new();
        };
        let (Some(a), Some(b)) = (sim.roads.get_node(segment.a), sim.roads.get_node(segment.b))
        else {
            return PackedVector2Array::new();
        };
        PackedVector2Array::from(&[
            Vector2::new(a.pos[0], a.pos[1]),
            Vector2::new(b.pos[0], b.pos[1]),
        ])
    }

    #[func]
    fn set_road_segment_curve_control(
        &mut self,
        seg_id: i32,
        control_index: i32,
        x: f32,
        y: f32,
    ) -> bool {
        if seg_id < 0 || control_index < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.set_road_segment_curve_control(seg_id as u32, control_index as usize, [x, y])
    }

    #[func]
    fn split_road_segment_at(&mut self, x: f32, y: f32, radius: f32) -> VarDictionary {
        let Some(sim) = self.sim.as_mut() else {
            return VarDictionary::new();
        };
        let Some((new_node, new_seg)) = sim.split_road_segment_at_pos([x, y], radius) else {
            return VarDictionary::new();
        };
        let mut out = VarDictionary::new();
        out.set("new_node_id", new_node as i32);
        out.set("new_seg_id", new_seg as i32);
        out
    }

    /// Highlight ribbon for a single segment — slightly wider + slightly higher
    /// than the road ribbon. Used by select_editor and destruction_editor for
    /// hover/selected tints. Only top surface (no thickness).
    #[func]
    fn get_segment_highlight_mesh(&self, seg_id: i32) -> VarDictionary {
        if seg_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let Some(seg) = sim.roads.get_segment(seg_id as u32) else {
            return VarDictionary::new();
        };
        let Some(rt) = sim.roads.get_profile(seg.profile_id) else {
            return VarDictionary::new();
        };
        let half_width = rt.width * 0.5 + 0.8;
        let length = seg.length;
        if length <= 0.0 {
            return VarDictionary::new();
        }

        const STEP: f32 = 0.5;
        const OFFSET_Y: f32 = 0.12;
        let n = ((length / STEP).ceil() as i32).max(1) as usize;

        let mut positions: Vec<Vector3> = Vec::new();
        let mut indices: Vec<i32> = Vec::new();

        for i in 0..=n {
            let d = length * (i as f32) / (n as f32);
            let (center, tangent) = sim.roads.centerline_at(seg_id as u32, d);
            let left = [-tangent[1], tangent[0]];
            let h = sim.roads.height_at_distance(seg_id as u32, d, &sim.terrain) + OFFSET_Y;
            let lx = center[0] + left[0] * half_width;
            let lz = center[1] + left[1] * half_width;
            let rx = center[0] - left[0] * half_width;
            let rz = center[1] - left[1] * half_width;
            positions.push(Vector3::new(lx, h, lz));
            positions.push(Vector3::new(rx, h, rz));
        }

        for i in 0..n {
            let a = (i as i32) * 2;
            let b = a + 1;
            let c = a + 2;
            let d_idx = a + 3;
            indices.extend_from_slice(&[a, b, c, b, d_idx, c]);
        }

        let mut out = VarDictionary::new();
        out.set("positions", &PackedVector3Array::from(positions.as_slice()));
        out.set("indices", &PackedInt32Array::from(indices.as_slice()));
        out
    }
}

fn tool_curve(kind: i32, a: Vector2, b: Vector2) -> Option<CurveType> {
    match kind {
        1 => Some(CurveType::CubicBezier {
            ctrl_a: [a.x, a.y],
            ctrl_b: [b.x, b.y],
        }),
        2 => Some(CurveType::QuadraticBezier { ctrl: [a.x, a.y] }),
        _ => None,
    }
}

/// Whether a plan-view point lies within `reach` of a 3D polyline.
fn near_line(line: &[[f32; 3]], at: [f32; 2], reach: f32) -> bool {
    line.windows(2).any(|w| {
        let (dx, dz) = (w[1][0] - w[0][0], w[1][2] - w[0][2]);
        let t = ((at[0] - w[0][0]) * dx + (at[1] - w[0][2]) * dz) / (dx * dx + dz * dz).max(1e-6);
        let t = t.clamp(0.0, 1.0);
        (w[0][0] + dx * t - at[0]).hypot(w[0][2] + dz * t - at[1]) < reach
    })
}
