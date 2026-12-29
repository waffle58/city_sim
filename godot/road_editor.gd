extends Node3D

@export var bridge_path: NodePath = "../CityBridge"
@export var snap_nodes_enabled := true
@export var angle_snap_enabled := false
@export var angle_snap_step_deg := 15.0
@export var auto_intersect_enabled := true
@export var curve_snap_enabled := true
@export var tangent_snap_enabled := false

const NODE_SNAP_RADIUS := 8.0
const ROAD_SNAP_RADIUS := 5.0

@onready var bridge: Node = get_node_or_null(bridge_path)

var is_active: bool = false
var curve_kind := 0  # 0=straight, 1=cubic, 2=quadratic
var selected_profile_id: int = 0
var last_node := -1

var curve_state := 0
var curve_a := -1
var curve_b := -1
var curve_ctrl_a := Vector2.ZERO

var _cursor_marker: MeshInstance3D
var _preview_line: MeshInstance3D
var _intersection_preview: MeshInstance3D
var _preview_material: StandardMaterial3D
var _last_preview_mouse_pos := Vector2(INF, INF)
var _last_preview_camera_transform := Transform3D.IDENTITY
var _last_preview_roads_revision := -1
var _last_preview_terrain_revision := -1
var _last_preview_state := ""
var _cached_nodes_revision := -1
var _cached_nodes_buffer := PackedFloat32Array()

func _ready() -> void:
	_cursor_marker = _make_sphere(Color(1.0, 1.0, 0.0), 1.2)
	_cursor_marker.visible = false
	add_child(_cursor_marker)
	_preview_line = MeshInstance3D.new()
	add_child(_preview_line)
	_intersection_preview = MeshInstance3D.new()
	add_child(_intersection_preview)
	_preview_material = _line_mat()

func set_active(active: bool) -> void:
	if active == is_active: return
	is_active = active
	if not active:
		_reset_chain()
		if _cursor_marker: _cursor_marker.visible = false
		if _preview_line: _preview_line.mesh = null
		if _intersection_preview: _intersection_preview.mesh = null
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
	return last_node >= 0 or curve_state != 0

func _handle_key(event: InputEventKey) -> void:
	if event.echo:
		return
	# Sub-tools use Alt+letter (so they don't clash with camera WASD or mode keys).
	if event.alt_pressed:
		match event.keycode:
			KEY_C:
				curve_kind = (curve_kind + 1) % 3
				_reset_chain()
				var names := ["straight", "cubic", "quadratic"]
				print("curve mode: ", names[curve_kind])
				get_viewport().set_input_as_handled()
			KEY_N:
				snap_nodes_enabled = not snap_nodes_enabled
				print("node snap: ", snap_nodes_enabled)
				get_viewport().set_input_as_handled()
			KEY_G:
				angle_snap_enabled = not angle_snap_enabled
				print("angle snap: ", angle_snap_enabled)
				get_viewport().set_input_as_handled()
			KEY_F:
				curve_snap_enabled = not curve_snap_enabled
				print("curve snap: ", curve_snap_enabled)
				get_viewport().set_input_as_handled()
			KEY_H:
				tangent_snap_enabled = not tangent_snap_enabled
				print("tangent snap: ", tangent_snap_enabled, " (not implemented yet — Step 3)")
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
	if bridge != null:
		var removed: int = bridge.remove_trailing_orphan_nodes()
		if removed > 0:
			print("cleaned %d orphan node(s)" % removed)
	last_node = -1
	curve_state = 0
	curve_a = -1
	curve_b = -1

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

func _resolve_snap_pos(pos: Vector2) -> Dictionary:
	if snap_nodes_enabled:
		var node_info: Dictionary = bridge.pick_road_node(pos.x, pos.y, NODE_SNAP_RADIUS)
		if not node_info.is_empty():
			var snap_id: int = int(node_info["id"])
			var snap_pos := Vector2(float(node_info["x"]), float(node_info["y"]))
			return {"kind": "node", "pos": snap_pos, "node_id": snap_id, "seg_info": {}}
	if angle_snap_enabled and last_node >= 0 and curve_kind == 0:
		var anchor := _node_position(last_node)
		var snapped_pos := _apply_angle_snap(anchor, pos)
		var ray_dir := snapped_pos - anchor
		var ray_len := ray_dir.length()
		if ray_len > 0.001:
			var max_range := ray_len + ROAD_SNAP_RADIUS
			var hit_info: Dictionary = bridge.ray_hit_road(anchor.x, anchor.y, ray_dir.x / ray_len, ray_dir.y / ray_len, max_range)
			if not hit_info.is_empty():
				var wp := Vector2(hit_info["world_x"], hit_info["world_y"])
				return {"kind": "angle+road", "pos": wp, "node_id": -1, "seg_info": hit_info}
		return {"kind": "angle", "pos": snapped_pos, "node_id": -1, "seg_info": {}}
	if snap_nodes_enabled:
		var seg_info: Dictionary = bridge.closest_road_segment(pos.x, pos.y, ROAD_SNAP_RADIUS)
		if not seg_info.is_empty():
			var wp := Vector2(seg_info["world_x"], seg_info["world_y"])
			return {"kind": "road", "pos": wp, "node_id": -1, "seg_info": seg_info}
	return {"kind": "none", "pos": pos, "node_id": -1, "seg_info": {}}

func _apply_angle_snap(anchor: Vector2, cursor: Vector2) -> Vector2:
	var delta := cursor - anchor
	var delta_len := delta.length()
	if delta_len < 0.001: return cursor
	var angle := atan2(delta.y, delta.x)
	var step := deg_to_rad(angle_snap_step_deg)
	var snapped_angle: float = round(angle / step) * step
	return anchor + Vector2(cos(snapped_angle), sin(snapped_angle)) * delta_len

func _handle_straight_click(pos: Vector2) -> void:
	var new_node := _new_node(pos)
	if last_node >= 0:
		var result: Dictionary = bridge.add_road_segment(last_node, new_node, auto_intersect_enabled, selected_profile_id)
		if not result.is_empty():
			var count: int = result.get("count", 0)
			if count > 1:
				print("road: %d segments (%d auto-intersections)" % [count, count - 1])
			else:
				print("road: segment %d (%d -> %d)" % [result.get("last_id", -1), last_node, new_node])
		else:
			print("road: segment failed (may already exist)")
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
			else:
				print("cubic: failed")
			curve_state = 0
			curve_a = -1
			curve_b = -1
			last_node = -1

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
			var result: Dictionary = bridge.add_road_segment_quadratic(
				curve_a, curve_b,
				pos.x, pos.y,
				auto_intersect_enabled, selected_profile_id,
			)
			if not result.is_empty():
				var count: int = result.get("count", 0)
				if count > 1:
					print("quad: %d segments (%d auto-intersections)" % [count, count - 1])
				else:
					print("quad: segment %d (A=%d B=%d)" % [result.get("last_id", -1), curve_a, curve_b])
			else:
				print("quad: failed")
			curve_state = 0
			curve_a = -1
			curve_b = -1
			last_node = -1

func _snap_ctrl(node_id: int, pos: Vector2) -> Vector2:
	if not curve_snap_enabled or node_id < 0:
		return pos
	return bridge.snap_curve_endpoint(node_id, pos.x, pos.y)

func _new_node(pos: Vector2) -> int:
	var resolved := _resolve_snap_pos(pos)
	var snap_kind: String = resolved["kind"]
	var placed_pos: Vector2 = resolved["pos"]
	if snap_kind == "node":
		var nid: int = resolved["node_id"]
		print("road: snap to node %d at (%.1f, %.1f)" % [nid, placed_pos.x, placed_pos.y])
		return nid
	if snap_kind == "road" or snap_kind == "angle+road":
		var seg_info: Dictionary = resolved["seg_info"]
		var seg_id: int = seg_info.get("seg_id", -1)
		var d: float = seg_info.get("d", 0.0)
		var new_node: int = bridge.split_road_segment(seg_id, d)
		if new_node >= 0:
			print("road: %s -> split seg %d at d=%.1f -> node %d at (%.1f, %.1f)" % [snap_kind, seg_id, d, new_node, placed_pos.x, placed_pos.y])
			return new_node
	var id: int = bridge.add_road_node(placed_pos.x, placed_pos.y)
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
		return

	# Preview geometry, terrain picks, and snapping only depend on these inputs.
	# Do not repeat bridge calls and mesh construction while the scene is static.
	var mouse_pos := get_viewport().get_mouse_position()
	var camera_transform := cam.global_transform
	var roads_revision: int = bridge.get_roads_revision()
	var terrain_revision: int = bridge.get_terrain_revision()
	var state := "%d:%d:%d:%d:%d:%d:%d:%d:%s" % [
		curve_kind, curve_state, last_node, int(auto_intersect_enabled),
		int(snap_nodes_enabled), int(angle_snap_enabled), int(curve_snap_enabled),
		int(tangent_snap_enabled), str(angle_snap_step_deg)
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
		_intersection_preview.mesh = null
		return
	var pos := Vector2(hit.x, hit.z)
	var resolved := _resolve_snap_pos(pos)
	var snap_kind: String = resolved["kind"]
	var display_pos: Vector2 = resolved["pos"]
	var h: float = bridge.get_terrain_height(display_pos.x, display_pos.y) + 1.2
	_cursor_marker.position = Vector3(display_pos.x, h, display_pos.y)
	_cursor_marker.visible = true
	var mat := _cursor_marker.material_override as StandardMaterial3D
	match snap_kind:
		"node":
			mat.albedo_color = Color(0.2, 1.0, 0.2); mat.emission = mat.albedo_color
		"road":
			mat.albedo_color = Color(0.2, 0.8, 1.0); mat.emission = mat.albedo_color
		"angle+road":
			mat.albedo_color = Color(0.6, 0.4, 1.0); mat.emission = mat.albedo_color
		"angle":
			mat.albedo_color = Color(1.0, 0.5, 0.0); mat.emission = mat.albedo_color
		_:
			mat.albedo_color = Color(1.0, 1.0, 0.0); mat.emission = mat.albedo_color
	_update_preview_line(display_pos, h)
	_update_intersection_preview(display_pos)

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
		var a_h: float = bridge.get_terrain_height(a_pos.x, a_pos.y) + 0.15
		var b_h: float = bridge.get_terrain_height(b_pos.x, b_pos.y) + 0.15
		var c_h: float = bridge.get_terrain_height(cursor_pos.x, cursor_pos.y) + 0.15
		var steps := 24
		var quadratic_preview_mesh := ImmediateMesh.new()
		quadratic_preview_mesh.surface_begin(Mesh.PRIMITIVE_LINE_STRIP, _line_mat())
		for i in steps + 1:
			var t := i / float(steps)
			var mt := 1.0 - t
			var x := mt*mt*a_pos.x + 2*mt*t*cursor_pos.x + t*t*b_pos.x
			var y := mt*mt*a_h + 2*mt*t*c_h + t*t*b_h
			var z := mt*mt*a_pos.y + 2*mt*t*cursor_pos.y + t*t*b_pos.y
			quadratic_preview_mesh.surface_add_vertex(Vector3(x, y, z))
		quadratic_preview_mesh.surface_end()
		_preview_line.mesh = quadratic_preview_mesh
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
	mat.albedo_color = Color(1.0, 1.0, 0.0)
	mat.emission_enabled = true
	mat.emission = Color(1.0, 1.0, 0.0)
	mat.emission_energy_multiplier = 5.0
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.no_depth_test = true
	_preview_material = mat
	return _preview_material
