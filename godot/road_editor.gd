extends Node3D

@export var bridge_path: NodePath = "../CityBridge"
@export var snap_nodes_enabled := true
@export var snap_roads_enabled := true
@export var angle_snap_enabled := false
@export var angle_snap_step_deg := 15.0
@export var angle_snap_relative_to_parent := false
@export var grid_snap_enabled := false
@export var grid_snap_size := 1.0
@export var distance_snap_enabled := false
@export var distance_snap_increment := 5.0
@export var block_spacing_guides_enabled := true
@export var trajectory_snap_enabled := false
@export var trajectory_snap_reach_m := 220.0
@export var auto_intersect_enabled := true
@export var curve_snap_enabled := true
@export var tangent_snap_enabled := false

const NODE_SNAP_RADIUS := 8.0
const ROAD_SNAP_RADIUS := 5.0
const TRAJECTORY_SNAP_RADIUS := 8.0
const TRAJECTORY_PREVIEW_RADIUS := 14.0
const TANGENT_SNAP_SOFTNESS_DEG := 25.0
const TANGENT_SNAP_MAX_BIAS := 0.22

@onready var bridge: Node = get_node_or_null(bridge_path)

var is_active: bool = false
var curve_kind := 0  # 0=straight, 1=cubic, 2=quadratic, 3=circular arc
var selected_profile_id: int = 0
var last_node := -1
var pending_created_nodes: Array[int] = []

var curve_state := 0
var curve_a := -1
var curve_b := -1
var curve_ctrl_a := Vector2.ZERO

var _cursor_marker: MeshInstance3D
var _preview_line: MeshInstance3D
var _preview_road: MeshInstance3D
var _preview_cut: MeshInstance3D
var _intersection_preview: MeshInstance3D
var _measurement_line: MeshInstance3D
var _trajectory_intersection_marker: MeshInstance3D
var _preview_material: StandardMaterial3D
var _preview_road_material: StandardMaterial3D
var _preview_cut_material: StandardMaterial3D
var _trajectory_material: StandardMaterial3D
var _grid_material: StandardMaterial3D
var _measurement_material: StandardMaterial3D
var _trajectory_guide: MeshInstance3D
var _grid_preview: MeshInstance3D
var _distance_guides: MeshInstance3D
var _anchor_marker: MeshInstance3D
var _measurement_label: Label3D
var _last_preview_mouse_pos := Vector2(INF, INF)
var _last_preview_camera_transform := Transform3D.IDENTITY
var _last_preview_roads_revision := -1
var _last_preview_terrain_revision := -1
var _last_preview_state := ""
var _cached_nodes_revision := -1
var _cached_nodes_buffer := PackedFloat32Array()
var _cached_trajectory_revision := -1
var _cached_trajectory_rays := PackedFloat32Array()
var _hover_trajectory_intersection: Dictionary = {}

func _ready() -> void:
	_cursor_marker = _make_sphere(Color(1.0, 1.0, 0.0), 1.2)
	_cursor_marker.visible = false
	add_child(_cursor_marker)
	_anchor_marker = _make_sphere(Color(0.35, 0.8, 1.0, 0.38), 0.85)
	_anchor_marker.visible = false
	add_child(_anchor_marker)
	_preview_line = MeshInstance3D.new()
	add_child(_preview_line)
	_preview_road = MeshInstance3D.new()
	add_child(_preview_road)
	_preview_cut = MeshInstance3D.new()
	add_child(_preview_cut)
	_intersection_preview = MeshInstance3D.new()
	add_child(_intersection_preview)
	_trajectory_guide = MeshInstance3D.new()
	add_child(_trajectory_guide)
	_trajectory_intersection_marker = _make_sphere(Color(0.25, 1.0, 0.62, 0.88), 0.8)
	_trajectory_intersection_marker.visible = false
	add_child(_trajectory_intersection_marker)
	_grid_preview = MeshInstance3D.new()
	add_child(_grid_preview)
	_distance_guides = MeshInstance3D.new()
	add_child(_distance_guides)
	_measurement_line = MeshInstance3D.new()
	add_child(_measurement_line)
	_measurement_label = Label3D.new()
	_measurement_label.font_size = 46
	_measurement_label.pixel_size = 0.035
	_measurement_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	_measurement_label.outline_size = 8
	_measurement_label.no_depth_test = true
	_measurement_label.modulate = Color(1.0, 1.0, 1.0, 1.0)
	_measurement_label.visible = false
	add_child(_measurement_label)
	_preview_material = _line_mat()
	_preview_cut_material = StandardMaterial3D.new()
	_preview_cut_material.albedo_color = Color(0.95, 0.06, 0.025, 0.68)
	_preview_cut_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	_preview_cut_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_preview_cut_material.cull_mode = BaseMaterial3D.CULL_DISABLED
	_preview_cut_material.no_depth_test = true
	_trajectory_material = _make_overlay_line_material(Color(0.65, 0.42, 1.0, 0.64))
	_grid_material = _make_overlay_line_material(Color(0.28, 0.72, 0.95, 0.3))
	_measurement_material = _make_overlay_line_material(Color(0.025, 0.12, 0.28, 0.96))
	_measurement_material.cull_mode = BaseMaterial3D.CULL_DISABLED

func set_active(active: bool) -> void:
	if active == is_active: return
	is_active = active
	if not active:
		_reset_chain()
		if _cursor_marker: _cursor_marker.visible = false
		if _preview_line: _preview_line.mesh = null
		if _preview_road: _preview_road.mesh = null
		if _preview_cut: _preview_cut.mesh = null
		if _intersection_preview: _intersection_preview.mesh = null
		if _trajectory_guide: _trajectory_guide.mesh = null
		if _trajectory_intersection_marker: _trajectory_intersection_marker.visible = false
		_hover_trajectory_intersection.clear()
		if _grid_preview: _grid_preview.mesh = null
		if _distance_guides: _distance_guides.mesh = null
		if _measurement_line: _measurement_line.mesh = null
		if _anchor_marker: _anchor_marker.visible = false
		if _measurement_label: _measurement_label.visible = false
		_last_preview_mouse_pos = Vector2(INF, INF)
		_last_preview_roads_revision = -1
		_last_preview_terrain_revision = -1

func _make_sphere(color: Color, radius: float) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	sphere.radius = radius
	sphere.height = radius * 2.0
	sphere.radial_segments = 16
	sphere.rings = 8
	mi.mesh = sphere
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.emission_enabled = true
	mat.emission = color
	mat.emission_energy_multiplier = 3.0
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.no_depth_test = true
	mi.material_override = mat
	return mi

func _unhandled_input(event: InputEvent) -> void:
	if not is_active:
		return
	if event is InputEventKey and event.pressed:
		_handle_key(event)
		return
	if event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_LEFT or (event.button_index == MOUSE_BUTTON_RIGHT and event.shift_pressed):
			_handle_mouse(event)
			get_viewport().set_input_as_handled()
		elif event.button_index == MOUSE_BUTTON_RIGHT and not event.shift_pressed:
			_reset_chain()
			print("chain cancelled")
			get_viewport().set_input_as_handled()

func has_in_progress_action() -> bool:
	return last_node >= 0 or curve_state != 0 or not pending_created_nodes.is_empty()

func _handle_key(event: InputEventKey) -> void:
	if event.echo:
		return
	# Sub-tools use Alt+letter (so they don't clash with camera WASD or mode keys).
	if event.alt_pressed:
		match event.keycode:
			KEY_C:
				curve_kind = (curve_kind + 1) % 4
				_reset_chain()
				var names := ["straight", "cubic", "quadratic", "circular arc"]
				print("curve mode: ", names[curve_kind])
				get_viewport().set_input_as_handled()
			KEY_N:
				snap_nodes_enabled = not snap_nodes_enabled
				print("node snap: ", snap_nodes_enabled)
				get_viewport().set_input_as_handled()
			KEY_S:
				snap_roads_enabled = not snap_roads_enabled
				print("road snap: ", snap_roads_enabled)
				get_viewport().set_input_as_handled()
			KEY_G:
				angle_snap_enabled = not angle_snap_enabled
				print("angle snap: ", angle_snap_enabled)
				get_viewport().set_input_as_handled()
			KEY_J:
				angle_snap_relative_to_parent = not angle_snap_relative_to_parent
				print("parent-relative angle snap: ", angle_snap_relative_to_parent)
				get_viewport().set_input_as_handled()
			KEY_Y:
				grid_snap_enabled = not grid_snap_enabled
				print("grid snap: ", grid_snap_enabled)
				get_viewport().set_input_as_handled()
			KEY_T:
				trajectory_snap_enabled = not trajectory_snap_enabled
				print("road trajectory snap: ", trajectory_snap_enabled)
				get_viewport().set_input_as_handled()
			KEY_F:
				curve_snap_enabled = not curve_snap_enabled
				print("curve snap: ", curve_snap_enabled)
				get_viewport().set_input_as_handled()
			KEY_H:
				tangent_snap_enabled = not tangent_snap_enabled
				print("soft parent tangent snap: ", tangent_snap_enabled)
				get_viewport().set_input_as_handled()
			KEY_I:
				distance_snap_enabled = not distance_snap_enabled
				print("distance snap: ", distance_snap_enabled)
				get_viewport().set_input_as_handled()
			KEY_B:
				block_spacing_guides_enabled = not block_spacing_guides_enabled
				print("block spacing guides: ", block_spacing_guides_enabled)
				get_viewport().set_input_as_handled()
			KEY_X:
				auto_intersect_enabled = not auto_intersect_enabled
				print("auto-intersect: ", auto_intersect_enabled)
				get_viewport().set_input_as_handled()
		return
	if event.keycode == KEY_ESCAPE:
		_reset_chain()
		print("chain reset")
		get_viewport().set_input_as_handled()

func _reset_chain() -> void:
	_cancel_pending_nodes()
	if bridge != null:
		bridge.prune_orphan_road_nodes()
	last_node = -1
	curve_state = 0
	curve_a = -1
	curve_b = -1

func set_curve_kind(kind: int) -> void:
	if kind == curve_kind: return
	_reset_chain()
	curve_kind = kind

# Undoes placements from index `first` onwards, rejoining any roads they split.
func _cancel_pending_nodes(first: int = 0) -> void:
	if bridge != null and pending_created_nodes.size() > first:
		var ids := PackedInt32Array()
		for i in range(first, pending_created_nodes.size()):
			ids.append(pending_created_nodes[i])
		var removed: int = bridge.cancel_road_nodes(ids)
		if removed > 0:
			print("cleaned %d cancelled road node(s)" % removed)
	pending_created_nodes.resize(mini(first, pending_created_nodes.size()))

func _handle_mouse(event: InputEventMouseButton) -> void:
	if bridge == null: return
	if event.button_index == MOUSE_BUTTON_RIGHT and event.shift_pressed:
		_reset_chain()
		print("chain ended")
		return
	if event.button_index != MOUSE_BUTTON_LEFT:
		return
	var cam := get_viewport().get_camera_3d()
	if cam == null: return
	var hit = cam.pick_ground(event.position)
	if hit == null: return
	var sim_pos := Vector2(hit.x, hit.z)
	match curve_kind:
		0: _handle_straight_click(sim_pos)
		1: _handle_cubic_click(sim_pos)
		2: _handle_quadratic_click(sim_pos)
		3: _handle_arc_click(sim_pos)

func _resolve_snap_pos(pos: Vector2) -> Dictionary:
	var trajectory_candidate: Dictionary = {}
	if trajectory_snap_enabled:
		trajectory_candidate = find_trajectory_candidate(pos, TRAJECTORY_PREVIEW_RADIUS)
	_hover_trajectory_intersection = {}
	if _should_show_trajectory_intersections():
		_hover_trajectory_intersection = find_trajectory_intersection_candidate(pos)
	if snap_nodes_enabled:
		var node_info: Dictionary = bridge.pick_road_node(pos.x, pos.y, NODE_SNAP_RADIUS)
		if not node_info.is_empty():
			var snap_id: int = int(node_info["id"])
			var snap_pos := Vector2(float(node_info["x"]), float(node_info["y"]))
			return {"kind": "node", "pos": snap_pos, "node_id": snap_id, "seg_info": {}, "trajectory_guide": trajectory_candidate}
	if not _hover_trajectory_intersection.is_empty() \
		and bool(_hover_trajectory_intersection.get("snap", false)):
		return {
			"kind": "trajectory_intersection",
			"pos": _hover_trajectory_intersection["position"],
			"node_id": -1,
			"seg_info": {},
			"trajectory_guide": trajectory_candidate,
		}
	var anchor_id := _placement_anchor_node()
	var anchor := _node_position(anchor_id) if anchor_id >= 0 else Vector2.ZERO
	var angle_constrained := false
	var resolved_pos := pos
	var resolved_kind := "none"
	if tangent_snap_enabled and anchor_id >= 0:
		resolved_pos = _soft_parent_tangent_snap(anchor_id, anchor, resolved_pos)
		if resolved_pos.distance_squared_to(pos) > 0.0001:
			resolved_kind = "tangent"
			angle_constrained = true
	if angle_snap_enabled and anchor_id >= 0:
		resolved_pos = _apply_angle_snap(anchor, resolved_pos, anchor_id)
		if resolved_pos.distance_squared_to(pos) > 0.0001:
			resolved_kind = "angle" if resolved_kind == "none" else resolved_kind + "+angle"
			angle_constrained = true

	if not trajectory_candidate.is_empty() and bool(trajectory_candidate.get("snap", false)):
		return {
			"kind": "trajectory",
			"pos": trajectory_candidate["position"],
			"node_id": -1,
			"seg_info": trajectory_candidate.get("seg_info", {}),
			"trajectory_guide": trajectory_candidate,
		}

	if snap_roads_enabled:
		var seg_info: Dictionary = bridge.closest_road_segment(resolved_pos.x, resolved_pos.y, ROAD_SNAP_RADIUS)
		if not seg_info.is_empty():
			var wp := Vector2(seg_info["world_x"], seg_info["world_y"])
			return {"kind": "road", "pos": wp, "node_id": -1, "seg_info": seg_info, "trajectory_guide": trajectory_candidate}

	if distance_snap_enabled and anchor_id >= 0:
		var distance_snapped := _apply_distance_snap(resolved_pos, anchor)
		if distance_snapped.distance_squared_to(resolved_pos) > 0.0001:
			resolved_pos = distance_snapped
			resolved_kind = "distance" if resolved_kind == "none" else resolved_kind + "+distance"

	if grid_snap_enabled:
		resolved_pos = _apply_grid_snap(resolved_pos, anchor if angle_constrained else Vector2.ZERO, angle_constrained)
		resolved_kind = "grid" if resolved_kind == "none" else resolved_kind + "+grid"
	return {"kind": resolved_kind, "pos": resolved_pos, "node_id": -1, "seg_info": {}, "trajectory_guide": trajectory_candidate}

func _should_show_trajectory_intersections() -> bool:
	if trajectory_snap_enabled:
		return true
	if (angle_snap_enabled or tangent_snap_enabled) and _placement_anchor_node() >= 0:
		return true
	return curve_snap_enabled and curve_kind != 0 and curve_state > 0

func _placement_anchor_node() -> int:
	if curve_kind == 0:
		return last_node
	if curve_state == 1 and curve_a >= 0:
		return curve_a
	return -1

func _apply_angle_snap(anchor: Vector2, cursor: Vector2, anchor_id: int = -1) -> Vector2:
	var delta := cursor - anchor
	var delta_len := delta.length()
	if delta_len < 0.001: return cursor
	if angle_snap_relative_to_parent and anchor_id >= 0:
		var tangent := _closest_parent_tangent(anchor_id, delta)
		if tangent.length_squared() > 0.5:
			var base_angle := tangent.angle()
			var step := deg_to_rad(maxf(angle_snap_step_deg, 0.1))
			var relative_angle := _wrapped_angle_delta(base_angle, delta.angle())
			var snapped_angle: float = base_angle + round(relative_angle / step) * step
			var angular_error := _wrapped_angle_delta(snapped_angle, delta.angle())
			var softness := minf(step * 0.5, deg_to_rad(TANGENT_SNAP_SOFTNESS_DEG))
			if absf(angular_error) < softness:
				var influence := TANGENT_SNAP_MAX_BIAS * (1.0 - absf(angular_error) / softness)
				var adjusted_angle := delta.angle() - angular_error * influence
				return anchor + Vector2(cos(adjusted_angle), sin(adjusted_angle)) * delta_len
			return cursor
	var angle := atan2(delta.y, delta.x)
	var step := deg_to_rad(maxf(angle_snap_step_deg, 0.1))
	var snapped_angle: float = round(angle / step) * step
	return anchor + Vector2(cos(snapped_angle), sin(snapped_angle)) * delta_len

func _closest_parent_tangent(node_id: int, direction: Vector2) -> Vector2:
	if bridge == null or direction.length_squared() < 1e-6:
		return Vector2.ZERO
	var tangents: PackedVector2Array = bridge.get_road_tangents_at_node(node_id)
	var target_angle := direction.angle()
	var best := Vector2.ZERO
	var best_error := INF
	for tangent in tangents:
		var error := absf(_wrapped_angle_delta(tangent.angle(), target_angle))
		if error < best_error:
			best_error = error
			best = tangent
	return best

func _soft_parent_tangent_snap(node_id: int, anchor: Vector2, pos: Vector2) -> Vector2:
	var delta := pos - anchor
	var tangent := _closest_parent_tangent(node_id, delta)
	if tangent.length_squared() < 0.5 or delta.length_squared() < 1e-6:
		return pos
	var angular_error := _wrapped_angle_delta(tangent.angle(), delta.angle())
	var softness := deg_to_rad(TANGENT_SNAP_SOFTNESS_DEG)
	if absf(angular_error) >= softness:
		return pos
	var influence := TANGENT_SNAP_MAX_BIAS * (1.0 - absf(angular_error) / softness)
	var adjusted_angle := delta.angle() - angular_error * influence
	return anchor + Vector2(cos(adjusted_angle), sin(adjusted_angle)) * delta.length()

func _apply_distance_snap(pos: Vector2, anchor: Vector2) -> Vector2:
	var increment := maxf(distance_snap_increment, 0.1)
	var delta := pos - anchor
	var distance := delta.length()
	if distance < 1.0:
		return pos
	var snapped_distance: float = round(distance / increment) * increment
	var tolerance := minf(increment * 0.2, 1.0)
	if snapped_distance < 1.0 or absf(distance - snapped_distance) > tolerance:
		return pos
	return anchor + delta.normalized() * snapped_distance

func _trajectory_rays() -> PackedFloat32Array:
	var revision: int = bridge.get_roads_revision()
	if revision == _cached_trajectory_revision:
		return _cached_trajectory_rays
	_cached_trajectory_revision = revision
	_cached_trajectory_rays = PackedFloat32Array()
	var nodes := _road_nodes_buffer()
	for i in int(nodes.size() / 3.0):
		var node_id := int(nodes[i * 3 + 2])
		var tangents: PackedVector2Array = bridge.get_road_tangents_at_node(node_id)
		for tangent in tangents:
			_cached_trajectory_rays.append(nodes[i * 3])
			_cached_trajectory_rays.append(nodes[i * 3 + 1])
			_cached_trajectory_rays.append(tangent.x)
			_cached_trajectory_rays.append(tangent.y)
			_cached_trajectory_rays.append(float(node_id))
	return _cached_trajectory_rays

func find_trajectory_intersection_candidate(pos: Vector2, capture_radius: float = TRAJECTORY_PREVIEW_RADIUS) -> Dictionary:
	if bridge == null:
		return {}
	var rays := _trajectory_rays()
	var nearby_rays: Array[int] = []
	for index in range(0, rays.size(), 5):
		var origin := Vector2(rays[index], rays[index + 1])
		var direction := Vector2(rays[index + 2], rays[index + 3])
		var along := (pos - origin).dot(direction)
		if along < 0.0 or along > trajectory_snap_reach_m:
			continue
		var projection := origin + direction * along
		if pos.distance_squared_to(projection) <= capture_radius * capture_radius:
			nearby_rays.append(index)
	if nearby_rays.size() < 2:
		return {}

	var best_distance_sq := capture_radius * capture_radius
	var best: Dictionary = {}
	for first in range(nearby_rays.size() - 1):
		var first_index := nearby_rays[first]
		var first_node_id := int(rays[first_index + 4])
		var first_origin := Vector2(rays[first_index], rays[first_index + 1])
		var first_direction := Vector2(rays[first_index + 2], rays[first_index + 3])
		for second in range(first + 1, nearby_rays.size()):
			var second_index := nearby_rays[second]
			if int(rays[second_index + 4]) == first_node_id:
				continue
			var second_origin := Vector2(rays[second_index], rays[second_index + 1])
			var second_direction := Vector2(rays[second_index + 2], rays[second_index + 3])
			var denominator := first_direction.cross(second_direction)
			if absf(denominator) < 0.015:
				continue
			var between_origins := second_origin - first_origin
			var first_distance := between_origins.cross(second_direction) / denominator
			var second_distance := between_origins.cross(first_direction) / denominator
			if first_distance < 1.0 or second_distance < 1.0 \
				or first_distance > trajectory_snap_reach_m or second_distance > trajectory_snap_reach_m:
				continue
			var intersection := first_origin + first_direction * first_distance
			if intersection.distance_squared_to(first_origin) < 4.0 \
				or intersection.distance_squared_to(second_origin) < 4.0:
				continue
			if not bridge.pick_road_node(intersection.x, intersection.y, 1.5).is_empty():
				continue
			var distance_sq := pos.distance_squared_to(intersection)
			if distance_sq >= best_distance_sq:
				continue
			best_distance_sq = distance_sq
			best = {
				"position": intersection,
				"capture_distance": sqrt(distance_sq),
				"node_a": first_node_id,
				"node_b": int(rays[second_index + 4]),
				"snap": sqrt(distance_sq) <= TRAJECTORY_SNAP_RADIUS,
			}
	return best

func find_trajectory_candidate(pos: Vector2, capture_radius: float = TRAJECTORY_PREVIEW_RADIUS, excluded_node_id: int = -1) -> Dictionary:
	if bridge == null:
		return {}
	var best_distance_sq := capture_radius * capture_radius
	var best: Dictionary = {}
	var rays := _trajectory_rays()
	for i in range(0, rays.size(), 5):
		if int(rays[i + 4]) == excluded_node_id:
			continue
		var origin := Vector2(rays[i], rays[i + 1])
		var direction := Vector2(rays[i + 2], rays[i + 3])
		var along := (pos - origin).dot(direction)
		if along < 0.0 or along > trajectory_snap_reach_m:
			continue
		var projected := origin + direction * along
		var distance_sq := pos.distance_squared_to(projected)
		if distance_sq >= best_distance_sq:
			continue
		best_distance_sq = distance_sq
		best = {
			"origin": origin,
			"direction": direction,
			"distance": along,
			"position": projected,
			"capture_distance": sqrt(distance_sq),
			"node_id": int(rays[i + 4]),
			"snap": false,
			"seg_info": {},
		}
	if best.is_empty():
		return {}
	if float(best["capture_distance"]) <= TRAJECTORY_SNAP_RADIUS:
		var origin: Vector2 = best["origin"]
		var direction: Vector2 = best["direction"]
		var node_id: int = best["node_id"]
		var hit_info: Dictionary = bridge.ray_hit_road_from_node(
			node_id, direction.x, direction.y, minf(float(best["distance"]) + ROAD_SNAP_RADIUS, trajectory_snap_reach_m)
		)
		if not hit_info.is_empty():
			var hit_pos := Vector2(float(hit_info["world_x"]), float(hit_info["world_y"]))
			if hit_pos.distance_to(best["position"]) <= ROAD_SNAP_RADIUS:
				best["position"] = hit_pos
				best["seg_info"] = hit_info
		best["snap"] = true
	return best

func _wrapped_angle_delta(from_angle: float, to_angle: float) -> float:
	return wrapf(to_angle - from_angle + PI, 0.0, TAU) - PI

func _apply_grid_snap(pos: Vector2, anchor: Vector2, constrain_length: bool) -> Vector2:
	var step := maxf(grid_snap_size, 0.001)
	if constrain_length:
		var delta := pos - anchor
		var length: float = round(delta.length() / step) * step
		return anchor + delta.normalized() * length if delta.length_squared() > 1e-6 else anchor
	return Vector2(
		round((pos.x - anchor.x) / step) * step + anchor.x,
		round((pos.y - anchor.y) / step) * step + anchor.y
	)

func _handle_straight_click(pos: Vector2) -> void:
	var pending_mark := pending_created_nodes.size()
	var new_node := _new_node(pos)
	if last_node >= 0:
		var result: Dictionary = bridge.add_road_segment(last_node, new_node, auto_intersect_enabled, selected_profile_id)
		if not result.is_empty():
			var count: int = result.get("count", 0)
			if count > 1:
				print("road: %d segments (%d auto-intersections)" % [count, count - 1])
			else:
				print("road: segment %d (%d -> %d)" % [result.get("last_id", -1), last_node, new_node])
			pending_created_nodes.clear()
		else:
			print("road: segment failed (may already exist)")
			_cancel_pending_nodes(pending_mark)
			return
	last_node = new_node

func _handle_cubic_click(pos: Vector2) -> void:
	match curve_state:
		0:
			curve_a = _new_node(pos)
			curve_state = 1
			print("cubic: A=%d placed; click B" % curve_a)
		1:
			curve_b = _new_node(pos)
			curve_state = 2
			print("cubic: B=%d placed; click ctrl_a" % curve_b)
		2:
			curve_ctrl_a = _snap_ctrl(curve_a, pos)
			curve_state = 3
			print("cubic: ctrl_a=(%.1f, %.1f); click ctrl_b" % [curve_ctrl_a.x, curve_ctrl_a.y])
		3:
			var ctrl_b := _snap_ctrl(curve_b, pos)
			var result: Dictionary = bridge.add_road_segment_curved(
				curve_a, curve_b,
				curve_ctrl_a.x, curve_ctrl_a.y,
				ctrl_b.x, ctrl_b.y,
				auto_intersect_enabled, selected_profile_id,
			)
			if not result.is_empty():
				var count: int = result.get("count", 0)
				if count > 1:
					print("cubic: %d segments (%d auto-intersections)" % [count, count - 1])
				else:
					print("cubic: segment %d (A=%d B=%d)" % [result.get("last_id", -1), curve_a, curve_b])
				pending_created_nodes.clear()
			else:
				print("cubic: failed")
			_reset_chain()

func _handle_quadratic_click(pos: Vector2) -> void:
	match curve_state:
		0:
			curve_a = _new_node(pos)
			curve_state = 1
			print("quad: A=%d placed; click B" % curve_a)
		1:
			curve_b = _new_node(pos)
			curve_state = 2
			print("quad: B=%d placed; click ctrl" % curve_b)
		2:
			var control := _quadratic_control(pos)
			var result: Dictionary = bridge.add_road_segment_quadratic(
				curve_a, curve_b,
				control.x, control.y,
				auto_intersect_enabled, selected_profile_id,
			)
			if not result.is_empty():
				var count: int = result.get("count", 0)
				if count > 1:
					print("quad: %d segments (%d auto-intersections)" % [count, count - 1])
				else:
					print("quad: segment %d (A=%d B=%d)" % [result.get("last_id", -1), curve_a, curve_b])
				pending_created_nodes.clear()
			else:
				print("quad: failed")
			_reset_chain()

func _handle_arc_click(pos: Vector2) -> void:
	match curve_state:
		0:
			curve_a = _new_node(pos)
			curve_state = 1
			print("arc: A=%d placed; click B" % curve_a)
		1:
			curve_b = _new_node(pos)
			curve_state = 2
			print("arc: B=%d placed; click a point on the arc" % curve_b)
		2:
			var control_snap: Dictionary = _resolve_snap_pos(pos)
			var through: Vector2 = control_snap["pos"]
			var result: Dictionary = bridge.add_road_segment_arc(
				curve_a, curve_b, through.x, through.y,
				auto_intersect_enabled, selected_profile_id
			)
			if not result.is_empty():
				var count: int = result.get("count", 0)
				if count > 1:
					print("arc: %d segments (%d auto-intersections)" % [count, count - 1])
				else:
					print("arc: segment %d (A=%d B=%d)" % [result.get("last_id", -1), curve_a, curve_b])
				pending_created_nodes.clear()
			else:
				print("arc: invalid three-point arc or segment")
			_reset_chain()

func _snap_ctrl(node_id: int, pos: Vector2) -> Vector2:
	if not curve_snap_enabled or node_id < 0:
		return pos
	if not _hover_trajectory_intersection.is_empty() \
		and bool(_hover_trajectory_intersection.get("snap", false)):
		return _hover_trajectory_intersection["position"]
	var anchor := _node_position(node_id)
	var end_handle := node_id == curve_b
	var search_direction := anchor - pos if end_handle else pos - anchor
	var tangent := _closest_parent_tangent(node_id, search_direction)
	if tangent.length_squared() > 0.5:
		if end_handle:
			tangent = -tangent
		return anchor + tangent * anchor.distance_to(pos)
	return bridge.snap_curve_endpoint(node_id, pos.x, pos.y)

func _quadratic_control(cursor: Vector2) -> Vector2:
	if not curve_snap_enabled or curve_a < 0 or curve_b < 0:
		return cursor
	return bridge.quadratic_control_aligned_to_roads(
		curve_a, curve_b, cursor.x, cursor.y
	)

func _new_node(pos: Vector2) -> int:
	var resolved := _resolve_snap_pos(pos)
	var snap_kind: String = resolved["kind"]
	var placed_pos: Vector2 = resolved["pos"]
	if snap_kind == "node":
		var nid: int = resolved["node_id"]
		print("road: snap to node %d at (%.1f, %.1f)" % [nid, placed_pos.x, placed_pos.y])
		return nid
	if snap_kind == "road" or (snap_kind == "trajectory" and not resolved["seg_info"].is_empty()):
		var seg_info: Dictionary = resolved["seg_info"]
		var seg_id: int = seg_info.get("seg_id", -1)
		var d: float = seg_info.get("d", 0.0)
		var new_node: int = bridge.split_road_segment(seg_id, d)
		if new_node >= 0:
			pending_created_nodes.append(new_node)
			print("road: %s -> split seg %d at d=%.1f -> node %d at (%.1f, %.1f)" % [snap_kind, seg_id, d, new_node, placed_pos.x, placed_pos.y])
			return new_node
	var id: int = bridge.add_road_node(placed_pos.x, placed_pos.y)
	if id >= 0:
		pending_created_nodes.append(id)
	print("road: node %d at (%.1f, %.1f) [%s]" % [id, placed_pos.x, placed_pos.y, snap_kind])
	return id

func _find_snap_node(pos: Vector2) -> int:
	var buf := _road_nodes_buffer()
	var count := int(buf.size() / 3.0)
	var best_id := -1
	var best_sq := NODE_SNAP_RADIUS * NODE_SNAP_RADIUS
	for i in count:
		var nx := buf[i * 3 + 0]
		var ny := buf[i * 3 + 1]
		var nid := int(buf[i * 3 + 2])
		var dx := nx - pos.x
		var dy := ny - pos.y
		var sq := dx * dx + dy * dy
		if sq < best_sq:
			best_sq = sq
			best_id = nid
	return best_id

func _road_nodes_buffer() -> PackedFloat32Array:
	var revision: int = bridge.get_roads_revision()
	if revision != _cached_nodes_revision:
		_cached_nodes_buffer = bridge.get_road_nodes_buffer()
		_cached_nodes_revision = revision
	return _cached_nodes_buffer

func _node_position(node_id: int) -> Vector2:
	if node_id < 0: return Vector2.ZERO
	var buf := _road_nodes_buffer()
	for i in int(buf.size() / 3.0):
		if int(buf[i * 3 + 2]) == node_id:
			return Vector2(buf[i * 3 + 0], buf[i * 3 + 1])
	return Vector2.ZERO

func _process(_delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/road_editor._process")
	_process_profiled(_delta)
	PerformanceMonitor.end_scope("Godot/road_editor._process", profile_started)

func _process_profiled(_delta: float) -> void:
	if not is_active or bridge == null:
		return
	var cam := get_viewport().get_camera_3d()
	if cam == null:
		_cursor_marker.visible = false
		_trajectory_intersection_marker.visible = false
		return

	# Preview geometry, terrain picks, and snapping only depend on these inputs.
	# Do not repeat bridge calls and mesh construction while the scene is static.
	var mouse_pos := get_viewport().get_mouse_position()
	var camera_transform := cam.global_transform
	var roads_revision: int = bridge.get_roads_revision()
	var terrain_revision: int = bridge.get_terrain_revision()
	var state := "%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%s:%s:%s:%s" % [
		curve_kind, curve_state, last_node, int(auto_intersect_enabled),
		int(snap_nodes_enabled), int(snap_roads_enabled), int(angle_snap_enabled),
		int(angle_snap_relative_to_parent), int(grid_snap_enabled), int(trajectory_snap_enabled),
		int(curve_snap_enabled), int(tangent_snap_enabled), int(distance_snap_enabled),
		int(block_spacing_guides_enabled), selected_profile_id,
		str(angle_snap_step_deg), str(grid_snap_size), str(distance_snap_increment), str(trajectory_snap_reach_m)
	]
	if mouse_pos == _last_preview_mouse_pos \
		and camera_transform == _last_preview_camera_transform \
		and roads_revision == _last_preview_roads_revision \
		and terrain_revision == _last_preview_terrain_revision \
		and state == _last_preview_state:
		return
	_last_preview_mouse_pos = mouse_pos
	_last_preview_camera_transform = camera_transform
	_last_preview_roads_revision = roads_revision
	_last_preview_terrain_revision = terrain_revision
	_last_preview_state = state

	var hit = cam.pick_ground(mouse_pos)
	if hit == null:
		_cursor_marker.visible = false
		_preview_line.mesh = null
		_preview_road.mesh = null
		_preview_cut.mesh = null
		_intersection_preview.mesh = null
		_trajectory_guide.mesh = null
		_grid_preview.mesh = null
		_distance_guides.mesh = null
		_measurement_line.mesh = null
		_trajectory_intersection_marker.visible = false
		_hover_trajectory_intersection.clear()
		_anchor_marker.visible = false
		_measurement_label.visible = false
		return
	var pos := Vector2(hit.x, hit.z)
	var resolved := _resolve_snap_pos(pos)
	var snap_kind: String = resolved["kind"]
	var display_pos: Vector2 = resolved["pos"]
	var h: float = bridge.get_terrain_height(display_pos.x, display_pos.y) + 1.2
	_cursor_marker.position = Vector3(display_pos.x, h, display_pos.y)
	_cursor_marker.visible = true
	var mat := _cursor_marker.material_override as StandardMaterial3D
	var snap_color := Color(1.0, 1.0, 0.0)
	match snap_kind:
		"node":
			snap_color = Color(0.2, 1.0, 0.2)
		"road":
			snap_color = Color(0.2, 0.8, 1.0)
		"trajectory":
			snap_color = Color(0.6, 0.4, 1.0)
		"trajectory_intersection":
			snap_color = Color(0.2, 1.0, 0.6)
		"angle", "tangent":
			snap_color = Color(1.0, 0.5, 0.0)
		"grid", "angle+grid":
			snap_color = Color(1.0, 0.8, 0.2)
	mat.albedo_color = Color(snap_color.r, snap_color.g, snap_color.b, 0.58)
	mat.emission = Color(snap_color.r, snap_color.g, snap_color.b, 0.5)
	_update_preview_line(display_pos, h)
	_update_preview_road_ghost(display_pos)
	_update_intersection_preview(display_pos)
	_update_trajectory_guide(resolved.get("trajectory_guide", {}))
	_update_trajectory_intersection_marker(_hover_trajectory_intersection)
	_update_grid_preview(pos)
	_update_measurement(display_pos)

func _update_trajectory_guide(candidate: Dictionary) -> void:
	if not trajectory_snap_enabled or candidate.is_empty():
		_trajectory_guide.mesh = null
		return
	var origin: Vector2 = candidate["origin"]
	var direction: Vector2 = candidate["direction"]
	var along: float = float(candidate["distance"])
	var start_distance := 0.0
	var end_distance := minf(trajectory_snap_reach_m, maxf(along + trajectory_snap_reach_m * 0.35, 12.0))
	if end_distance <= start_distance:
		_trajectory_guide.mesh = null
		return
	var mesh := ImmediateMesh.new()
	mesh.surface_begin(Mesh.PRIMITIVE_LINES, _trajectory_material)
	var dash_start := start_distance
	while dash_start < end_distance:
		var dash_end := minf(dash_start + 2.0, end_distance)
		var a := origin + direction * dash_start
		var b := origin + direction * dash_end
		var ah: float = bridge.get_terrain_height(a.x, a.y) + 0.55
		var bh: float = bridge.get_terrain_height(b.x, b.y) + 0.55
		mesh.surface_add_vertex(Vector3(a.x, ah, a.y))
		mesh.surface_add_vertex(Vector3(b.x, bh, b.y))
		dash_start += 3.2
	mesh.surface_end()
	_trajectory_guide.mesh = mesh

func _update_trajectory_intersection_marker(candidate: Dictionary) -> void:
	if candidate.is_empty():
		_trajectory_intersection_marker.visible = false
		return
	var point: Vector2 = candidate["position"]
	var height: float = bridge.get_terrain_height(point.x, point.y) + 1.55
	_trajectory_intersection_marker.position = Vector3(point.x, height, point.y)
	_trajectory_intersection_marker.visible = true

func _update_grid_preview(cursor_pos: Vector2) -> void:
	if not grid_snap_enabled:
		_grid_preview.mesh = null
		return
	var snap_step := maxf(grid_snap_size, 0.1)
	var visual_step := snap_step * maxf(1.0, ceil(1.0 / snap_step))
	var radius := clampf(maxf(12.0, visual_step * 8.0), 12.0, 35.0)
	var count := clampi(ceili(radius / visual_step), 1, 12)
	var center := Vector2(round(cursor_pos.x / visual_step) * visual_step, round(cursor_pos.y / visual_step) * visual_step)
	var half_extent := float(count) * visual_step
	var height: float = bridge.get_terrain_height(cursor_pos.x, cursor_pos.y) + 0.42
	var mesh := ImmediateMesh.new()
	mesh.surface_begin(Mesh.PRIMITIVE_LINES, _grid_material)
	for index in range(-count, count + 1):
		var offset := float(index) * visual_step
		mesh.surface_add_vertex(Vector3(center.x + offset, height, center.y - half_extent))
		mesh.surface_add_vertex(Vector3(center.x + offset, height, center.y + half_extent))
		mesh.surface_add_vertex(Vector3(center.x - half_extent, height, center.y + offset))
		mesh.surface_add_vertex(Vector3(center.x + half_extent, height, center.y + offset))
	mesh.surface_end()
	_grid_preview.mesh = mesh

func _update_distance_guides(points: PackedVector2Array) -> void:
	if not distance_snap_enabled and not block_spacing_guides_enabled:
		_distance_guides.mesh = null
		return
	if points.size() < 2:
		_distance_guides.mesh = null
		return
	var cumulative := PackedFloat32Array()
	cumulative.append(0.0)
	for index in range(points.size() - 1):
		cumulative.append(cumulative[index] + points[index].distance_to(points[index + 1]))
	var total_distance := cumulative[cumulative.size() - 1]
	var increment := maxf(distance_snap_increment, 0.1)
	if total_distance < increment:
		_distance_guides.mesh = null
		return
	var last_tick := int(total_distance / increment)
	var first_tick := maxi(1, last_tick - 23)
	var mesh := ImmediateMesh.new()
	mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLES, _measurement_material)
	for index in range(first_tick, last_tick + 1):
		var target_distance := float(index) * increment
		var segment_index := 0
		while segment_index < cumulative.size() - 2 and cumulative[segment_index + 1] < target_distance:
			segment_index += 1
		var segment_length := cumulative[segment_index + 1] - cumulative[segment_index]
		if segment_length < 0.001:
			continue
		var ratio := (target_distance - cumulative[segment_index]) / segment_length
		var point := points[segment_index].lerp(points[segment_index + 1], ratio)
		var tangent := (points[segment_index + 1] - points[segment_index]).normalized()
		var side := Vector2(-tangent.y, tangent.x) * 0.8
		var height: float = bridge.get_terrain_height(point.x, point.y) + 0.75
		_append_ruler_strip(mesh, point - side, point + side, height, 0.08)
	mesh.surface_end()
	_distance_guides.mesh = mesh

func _append_ruler_strip(mesh: ImmediateMesh, start: Vector2, finish: Vector2, height: float, half_width: float) -> void:
	var direction := finish - start
	if direction.length_squared() < 0.000001:
		return
	var unit := direction.normalized()
	var side := Vector2(-unit.y, unit.x) * half_width
	var a := start - side
	var b := start + side
	var c := finish - side
	var d := finish + side
	mesh.surface_add_vertex(Vector3(a.x, height, a.y))
	mesh.surface_add_vertex(Vector3(b.x, height, b.y))
	mesh.surface_add_vertex(Vector3(c.x, height, c.y))
	mesh.surface_add_vertex(Vector3(c.x, height, c.y))
	mesh.surface_add_vertex(Vector3(b.x, height, b.y))
	mesh.surface_add_vertex(Vector3(d.x, height, d.y))

func _update_measurement(cursor_pos: Vector2) -> void:
	var points := _preview_centerline(cursor_pos)
	if points.size() < 2:
		_measurement_line.mesh = null
		_distance_guides.mesh = null
		_measurement_label.visible = false
		_anchor_marker.visible = false
		return
	_update_measurement_line(points)
	_update_distance_guides(points)
	var path_length := 0.0
	for index in range(points.size() - 1):
		path_length += points[index].distance_to(points[index + 1])
	var chord := points[points.size() - 1] - points[0]
	var bearing := fposmod(rad_to_deg(atan2(chord.y, chord.x)), 360.0)
	var label_text := "%.1f m  |  %.1f deg" % [path_length, bearing]
	if curve_kind == 3 and curve_state == 2 and curve_a >= 0 and curve_b >= 0:
		var start := _node_position(curve_a)
		var finish := _node_position(curve_b)
		var through := cursor_pos
		var area_twice := absf((finish - start).cross(through - start))
		var side_a := start.distance_to(finish)
		var side_b := finish.distance_to(through)
		var side_c := through.distance_to(start)
		if area_twice > 0.001:
			var radius := side_a * side_b * side_c / (2.0 * area_twice)
			label_text += "  R %.1f m / D %.1f m" % [radius, radius * 2.0]
	var midpoint := points[int(points.size() / 2)]
	_measurement_label.text = label_text
	_measurement_label.position = Vector3(midpoint.x, bridge.get_terrain_height(midpoint.x, midpoint.y) + 5.0, midpoint.y)
	_measurement_label.visible = true
	var anchor := points[0]
	_anchor_marker.position = Vector3(anchor.x, bridge.get_terrain_height(anchor.x, anchor.y) + 1.4, anchor.y)
	_anchor_marker.visible = true

func _update_measurement_line(points: PackedVector2Array) -> void:
	var mesh := ImmediateMesh.new()
	mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLES, _measurement_material)
	for index in range(points.size() - 1):
		var before := points[maxi(index - 1, 0)]
		var after := points[mini(index + 2, points.size() - 1)]
		var direction := (after - before).normalized()
		if direction.length_squared() < 0.000001:
			continue
		var side := Vector2(-direction.y, direction.x) * 0.12
		var start := points[index]
		var finish := points[index + 1]
		var a := start - side
		var b := start + side
		var c := finish - side
		var d := finish + side
		var start_h: float = bridge.get_terrain_height(start.x, start.y) + 0.72
		var finish_h: float = bridge.get_terrain_height(finish.x, finish.y) + 0.72
		mesh.surface_add_vertex(Vector3(a.x, start_h, a.y))
		mesh.surface_add_vertex(Vector3(b.x, start_h, b.y))
		mesh.surface_add_vertex(Vector3(c.x, finish_h, c.y))
		mesh.surface_add_vertex(Vector3(c.x, finish_h, c.y))
		mesh.surface_add_vertex(Vector3(b.x, start_h, b.y))
		mesh.surface_add_vertex(Vector3(d.x, finish_h, d.y))
	mesh.surface_end()
	_measurement_line.mesh = mesh

func _preview_centerline(cursor_pos: Vector2) -> PackedVector2Array:
	if curve_kind == 1 and curve_state == 3 and curve_a >= 0 and curve_b >= 0:
		var start := _node_position(curve_a)
		var finish := _node_position(curve_b)
		var second_control := _snap_ctrl(curve_b, cursor_pos)
		var cubic_points := PackedVector2Array()
		for i in 25:
			var t := i / 24.0
			var mt := 1.0 - t
			cubic_points.append(
				start * (mt * mt * mt)
				+ curve_ctrl_a * (3.0 * mt * mt * t)
				+ second_control * (3.0 * mt * t * t)
				+ finish * (t * t * t)
			)
		return cubic_points
	if curve_kind == 2 and curve_state == 2 and curve_a >= 0 and curve_b >= 0:
		var start := _node_position(curve_a)
		var finish := _node_position(curve_b)
		var control := _quadratic_control(cursor_pos)
		var quadratic_points := PackedVector2Array()
		for i in 25:
			var t := i / 24.0
			var mt := 1.0 - t
			quadratic_points.append(start * (mt * mt) + control * (2.0 * mt * t) + finish * (t * t))
		return quadratic_points
	if curve_kind == 3 and curve_state == 2 and curve_a >= 0 and curve_b >= 0:
		var start := _node_position(curve_a)
		var finish := _node_position(curve_b)
		return bridge.sample_circular_arc(
			start.x, start.y, finish.x, finish.y, cursor_pos.x, cursor_pos.y
		)
	var anchor_id := _placement_anchor_node()
	if curve_kind == 1:
		match curve_state:
			2: anchor_id = curve_b
			3: return PackedVector2Array([curve_ctrl_a, cursor_pos])
	elif curve_kind == 2 and curve_state == 2:
		anchor_id = curve_b
	if anchor_id < 0:
		return PackedVector2Array()
	return PackedVector2Array([_node_position(anchor_id), cursor_pos])

func _update_preview_road_ghost(cursor_pos: Vector2) -> void:
	var points := _preview_centerline(cursor_pos)
	if points.size() < 2:
		_preview_road.mesh = null
		_preview_cut.mesh = null
		return
	var width := 1.0
	var terrain_offset := 0.0
	for profile in bridge.get_road_profiles():
		if int(profile.get("id", -1)) == selected_profile_id:
			width = maxf(float(profile.get("width", 1.0)), 0.5)
			terrain_offset = float(profile.get("terrain_offset", 0.0))
			break
	if _preview_road_material == null:
		_preview_road_material = StandardMaterial3D.new()
		_preview_road_material.albedo_color = Color(0.18, 0.68, 0.95, 0.22)
		_preview_road_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		_preview_road_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		_preview_road_material.cull_mode = BaseMaterial3D.CULL_DISABLED
	var mesh := ImmediateMesh.new()
	mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLES, _preview_road_material)
	var cut_mesh := ImmediateMesh.new()
	cut_mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLES, _preview_cut_material)
	var left_edges: Array[Vector3] = []
	var right_edges: Array[Vector3] = []
	var left_ground: Array[float] = []
	var right_ground: Array[float] = []
	var road_heights: Array[float] = []
	for i in points.size() - 1:
		var before := points[maxi(i - 1, 0)]
		var after := points[mini(i + 1, points.size() - 1)]
		var tangent := (after - before).normalized()
		if tangent.length_squared() < 1e-6:
			continue
		var side := Vector2(-tangent.y, tangent.x) * (width * 0.5)
		var a := points[i] - side
		var b := points[i] + side
		var c := points[i + 1] - side
		var d := points[i + 1] + side
		var start_ground: float = bridge.get_terrain_height(points[i].x, points[i].y)
		var end_ground: float = bridge.get_terrain_height(points[i + 1].x, points[i + 1].y)
		var start_h: float = start_ground + terrain_offset + 0.35
		var end_h: float = end_ground + terrain_offset + 0.35
		mesh.surface_add_vertex(Vector3(a.x, start_h, a.y))
		mesh.surface_add_vertex(Vector3(b.x, start_h, b.y))
		mesh.surface_add_vertex(Vector3(c.x, end_h, c.y))
		mesh.surface_add_vertex(Vector3(c.x, end_h, c.y))
		mesh.surface_add_vertex(Vector3(b.x, start_h, b.y))
		mesh.surface_add_vertex(Vector3(d.x, end_h, d.y))
		left_edges.append(a)
		right_edges.append(b)
		left_ground.append(bridge.get_terrain_height(a.x, a.y))
		right_ground.append(bridge.get_terrain_height(b.x, b.y))
		road_heights.append(start_ground + terrain_offset)
		if i == points.size() - 2:
			left_edges.append(c)
			right_edges.append(d)
			left_ground.append(bridge.get_terrain_height(c.x, c.y))
			right_ground.append(bridge.get_terrain_height(d.x, d.y))
			road_heights.append(end_ground + terrain_offset)
	mesh.surface_end()
	for i in range(left_edges.size() - 1):
		for side_edges in [[left_edges, left_ground], [right_edges, right_ground]]:
			var edge_points: Array = side_edges[0]
			var ground_heights: Array = side_edges[1]
			var ground_a: float = ground_heights[i]
			var ground_b: float = ground_heights[i + 1]
			var road_a: float = road_heights[i] + 0.015
			var road_b: float = road_heights[i + 1] + 0.015
			if maxf(ground_a - road_a, ground_b - road_b) < 0.12:
				continue
			var edge_a: Vector3 = edge_points[i]
			var edge_b: Vector3 = edge_points[i + 1]
			var bottom_a := Vector3(edge_a.x, road_a, edge_a.y)
			var bottom_b := Vector3(edge_b.x, road_b, edge_b.y)
			var top_a := Vector3(edge_a.x, maxf(ground_a, road_a), edge_a.y)
			var top_b := Vector3(edge_b.x, maxf(ground_b, road_b), edge_b.y)
			cut_mesh.surface_add_vertex(bottom_a)
			cut_mesh.surface_add_vertex(top_a)
			cut_mesh.surface_add_vertex(bottom_b)
			cut_mesh.surface_add_vertex(top_a)
			cut_mesh.surface_add_vertex(top_b)
			cut_mesh.surface_add_vertex(bottom_b)
	cut_mesh.surface_end()
	_preview_road.mesh = mesh
	_preview_cut.mesh = cut_mesh

func _update_intersection_preview(cursor_pos: Vector2) -> void:
	if _intersection_preview == null:
		return
	if not auto_intersect_enabled or bridge == null:
		_intersection_preview.mesh = null
		return

	var start_id := -1
	var end_pos := cursor_pos
	var preview_kind := 0
	var ctrl_a := Vector2.ZERO
	var ctrl_b := Vector2.ZERO
	if curve_kind == 0 and last_node >= 0:
		start_id = last_node
	elif curve_kind == 1 and curve_state == 3 and curve_a >= 0 and curve_b >= 0:
		start_id = curve_a
		end_pos = _node_position(curve_b)
		preview_kind = 1
		ctrl_a = curve_ctrl_a
		ctrl_b = _snap_ctrl(curve_b, cursor_pos)
	elif curve_kind == 2 and curve_state == 2 and curve_a >= 0 and curve_b >= 0:
		start_id = curve_a
		end_pos = _node_position(curve_b)
		preview_kind = 2
		ctrl_a = _quadratic_control(cursor_pos)
	elif curve_kind == 3 and curve_state == 2 and curve_a >= 0 and curve_b >= 0:
		start_id = curve_a
		end_pos = _node_position(curve_b)
		preview_kind = 3
		ctrl_a = cursor_pos
	else:
		_intersection_preview.mesh = null
		return

	var points: PackedVector2Array = bridge.preview_road_intersections(
		start_id, end_pos.x, end_pos.y, preview_kind,
		ctrl_a.x, ctrl_a.y, ctrl_b.x, ctrl_b.y
	)
	if points.is_empty():
		_intersection_preview.mesh = null
		return
	var intersection_preview_mesh := ImmediateMesh.new()
	intersection_preview_mesh.surface_begin(Mesh.PRIMITIVE_LINES, _line_mat())
	for point in points:
		var h: float = bridge.get_terrain_height(point.x, point.y) + 0.65
		var arm := 1.1
		intersection_preview_mesh.surface_add_vertex(Vector3(point.x - arm, h, point.y))
		intersection_preview_mesh.surface_add_vertex(Vector3(point.x + arm, h, point.y))
		intersection_preview_mesh.surface_add_vertex(Vector3(point.x, h, point.y - arm))
		intersection_preview_mesh.surface_add_vertex(Vector3(point.x, h, point.y + arm))
	intersection_preview_mesh.surface_end()
	_intersection_preview.mesh = intersection_preview_mesh

func _update_preview_line(cursor_pos: Vector2, cursor_h: float) -> void:
	if curve_kind == 1 and curve_state == 3 and curve_a >= 0 and curve_b >= 0:
		var a_pos := _node_position(curve_a)
		var b_pos := _node_position(curve_b)
		var ctrl_b_snapped := _snap_ctrl(curve_b, cursor_pos)
		var a_h: float = bridge.get_terrain_height(a_pos.x, a_pos.y) + 0.15
		var b_h: float = bridge.get_terrain_height(b_pos.x, b_pos.y) + 0.15
		var ca_h: float = bridge.get_terrain_height(curve_ctrl_a.x, curve_ctrl_a.y) + 0.15
		var cb_h: float = bridge.get_terrain_height(ctrl_b_snapped.x, ctrl_b_snapped.y) + 0.15
		var steps := 24
		var cubic_preview_mesh := ImmediateMesh.new()
		cubic_preview_mesh.surface_begin(Mesh.PRIMITIVE_LINE_STRIP, _line_mat())
		for i in steps + 1:
			var t := i / float(steps)
			var mt := 1.0 - t
			var x := mt*mt*mt*a_pos.x + 3*mt*mt*t*curve_ctrl_a.x + 3*mt*t*t*ctrl_b_snapped.x + t*t*t*b_pos.x
			var y := mt*mt*mt*a_h + 3*mt*mt*t*ca_h + 3*mt*t*t*cb_h + t*t*t*b_h
			var z := mt*mt*mt*a_pos.y + 3*mt*mt*t*curve_ctrl_a.y + 3*mt*t*t*ctrl_b_snapped.y + t*t*t*b_pos.y
			cubic_preview_mesh.surface_add_vertex(Vector3(x, y, z))
		cubic_preview_mesh.surface_end()
		_preview_line.mesh = cubic_preview_mesh
		return
	if curve_kind == 2 and curve_state == 2 and curve_a >= 0 and curve_b >= 0:
		var a_pos := _node_position(curve_a)
		var b_pos := _node_position(curve_b)
		var control := _quadratic_control(cursor_pos)
		var a_h: float = bridge.get_terrain_height(a_pos.x, a_pos.y) + 0.15
		var b_h: float = bridge.get_terrain_height(b_pos.x, b_pos.y) + 0.15
		var c_h: float = bridge.get_terrain_height(control.x, control.y) + 0.15
		var steps := 24
		var quadratic_preview_mesh := ImmediateMesh.new()
		quadratic_preview_mesh.surface_begin(Mesh.PRIMITIVE_LINE_STRIP, _line_mat())
		for i in steps + 1:
			var t := i / float(steps)
			var mt := 1.0 - t
			var x := mt*mt*a_pos.x + 2*mt*t*control.x + t*t*b_pos.x
			var y := mt*mt*a_h + 2*mt*t*c_h + t*t*b_h
			var z := mt*mt*a_pos.y + 2*mt*t*control.y + t*t*b_pos.y
			quadratic_preview_mesh.surface_add_vertex(Vector3(x, y, z))
		quadratic_preview_mesh.surface_end()
		_preview_line.mesh = quadratic_preview_mesh
		return
	if curve_kind == 3 and curve_state == 2 and curve_a >= 0 and curve_b >= 0:
		var a_pos := _node_position(curve_a)
		var b_pos := _node_position(curve_b)
		var through: Vector2 = cursor_pos
		var points: PackedVector2Array = bridge.sample_circular_arc(
			a_pos.x, a_pos.y, b_pos.x, b_pos.y, through.x, through.y
		)
		if points.is_empty():
			_preview_line.mesh = null
			return
		var arc_preview_mesh := ImmediateMesh.new()
		arc_preview_mesh.surface_begin(Mesh.PRIMITIVE_LINE_STRIP, _line_mat())
		for point in points:
			var point_h: float = bridge.get_terrain_height(point.x, point.y) + 0.15
			arc_preview_mesh.surface_add_vertex(Vector3(point.x, point_h, point.y))
		arc_preview_mesh.surface_end()
		_preview_line.mesh = arc_preview_mesh
		return
	var anchor := Vector2.ZERO
	var has_anchor := false
	if curve_kind == 0:
		if last_node >= 0:
			anchor = _node_position(last_node); has_anchor = true
	elif curve_kind == 1:
		match curve_state:
			1: anchor = _node_position(curve_a); has_anchor = curve_a >= 0
			2: anchor = _node_position(curve_b); has_anchor = curve_b >= 0
			3: anchor = curve_ctrl_a; has_anchor = true
	elif curve_kind == 2:
		match curve_state:
			1: anchor = _node_position(curve_a); has_anchor = curve_a >= 0
			2: anchor = _node_position(curve_b); has_anchor = curve_b >= 0
	if not has_anchor:
		_preview_line.mesh = null
		return
	var anchor_h: float = bridge.get_terrain_height(anchor.x, anchor.y) + 1.2
	var line_preview_mesh := ImmediateMesh.new()
	line_preview_mesh.surface_begin(Mesh.PRIMITIVE_LINE_STRIP, _line_mat())
	line_preview_mesh.surface_add_vertex(Vector3(anchor.x, anchor_h, anchor.y))
	line_preview_mesh.surface_add_vertex(Vector3(cursor_pos.x, cursor_h, cursor_pos.y))
	line_preview_mesh.surface_end()
	_preview_line.mesh = line_preview_mesh

func _line_mat() -> StandardMaterial3D:
	if _preview_material != null:
		return _preview_material
	var mat := StandardMaterial3D.new()
	mat.albedo_color = Color(1.0, 1.0, 0.0, 0.82)
	mat.emission_enabled = true
	mat.emission = Color(1.0, 1.0, 0.0, 0.82)
	mat.emission_energy_multiplier = 5.0
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.no_depth_test = true
	_preview_material = mat
	return _preview_material

func _make_overlay_line_material(color: Color) -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.emission_enabled = true
	mat.emission = color
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.no_depth_test = true
	return mat
