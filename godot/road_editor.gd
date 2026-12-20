extends Node3D

@export var bridge_path: NodePath = "../CityBridge"
@export var snap_nodes_enabled := true
@export var angle_snap_enabled := false
@export var angle_snap_step_deg := 15.0

const NODE_SNAP_RADIUS := 8.0
const ROAD_SNAP_RADIUS := 5.0

@onready var bridge: Node = get_node_or_null(bridge_path)

var road_mode := false
var curve_mode := false
var last_node := -1

var curve_state := 0
var curve_a := -1
var curve_b := -1
var curve_ctrl_a := Vector2.ZERO

var _cursor_marker: MeshInstance3D
var _preview_line: MeshInstance3D

func _ready() -> void:
	_cursor_marker = _make_sphere(Color(1.0, 1.0, 0.0), 1.2)
	_cursor_marker.visible = false
	add_child(_cursor_marker)
	_preview_line = MeshInstance3D.new()
	add_child(_preview_line)

func _make_sphere(color: Color, radius: float) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	sphere.radius = radius
	sphere.height = radius * 2.0
	sphere.radial_segments = 8
	sphere.rings = 4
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

func _input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed:
		_handle_key(event)
		return
	if event is InputEventMouseButton and event.pressed:
		# Only consume left/right click in road mode — let wheel fall through
		# so camera_rig.gd's _unhandled_input still handles zoom.
		if road_mode and (event.button_index == MOUSE_BUTTON_LEFT or event.button_index == MOUSE_BUTTON_RIGHT):
			_handle_mouse(event)
			get_viewport().set_input_as_handled()

func _handle_key(event: InputEventKey) -> void:
	if event.echo:
		return
	match event.keycode:
		KEY_R:
			road_mode = not road_mode
			curve_mode = false
			_reset_chain()
			print("road mode: ", road_mode)
			get_viewport().set_input_as_handled()
		KEY_C:
			if road_mode:
				curve_mode = not curve_mode
				_reset_chain()
				print("curve mode: ", curve_mode)
				get_viewport().set_input_as_handled()
		KEY_N:
			if road_mode:
				snap_nodes_enabled = not snap_nodes_enabled
				print("node snap: ", snap_nodes_enabled)
				get_viewport().set_input_as_handled()
		KEY_G:
			if road_mode:
				angle_snap_enabled = not angle_snap_enabled
				print("angle snap: ", angle_snap_enabled)
				get_viewport().set_input_as_handled()
		KEY_ESCAPE:
			if road_mode:
				_reset_chain()
				curve_mode = false
				print("chain reset")
				get_viewport().set_input_as_handled()

func _reset_chain() -> void:
	last_node = -1
	curve_state = 0
	curve_a = -1
	curve_b = -1

func _handle_mouse(event: InputEventMouseButton) -> void:
	if bridge == null: return
	if event.button_index == MOUSE_BUTTON_RIGHT:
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
	if curve_mode:
		_handle_curve_click(sim_pos)
	else:
		_handle_straight_click(sim_pos)

func _resolve_snap_pos(pos: Vector2) -> Dictionary:
	# Priority: node > (angle + road ray-hit) > (angle alone if no hit) > road > raw.
	# The angle+road case uses actual ray/road intersection so the placed
	# node has an exact snapped angle — no drift along the road.

	if snap_nodes_enabled:
		var snap_id := _find_snap_node(pos)
		if snap_id >= 0:
			return {"kind": "node", "pos": _node_position(snap_id), "node_id": snap_id, "seg_info": {}}

	if angle_snap_enabled and last_node >= 0 and not curve_mode:
		var anchor := _node_position(last_node)
		var snapped := _apply_angle_snap(anchor, pos)
		# Ray from anchor through the angle-snapped point.
		var ray_dir := snapped - anchor
		var ray_len := ray_dir.length()
		if ray_len > 0.001:
			var max_range := ray_len + ROAD_SNAP_RADIUS
			var hit_info: Dictionary = bridge.ray_hit_road(anchor.x, anchor.y, ray_dir.x / ray_len, ray_dir.y / ray_len, max_range)
			if not hit_info.is_empty():
				var wp := Vector2(hit_info["world_x"], hit_info["world_y"])
				return {"kind": "angle+road", "pos": wp, "node_id": -1, "seg_info": hit_info}
		# No road hit along the ray — angle snap only.
		return {"kind": "angle", "pos": snapped, "node_id": -1, "seg_info": {}}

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
		var seg_id: int = bridge.add_road_segment(last_node, new_node)
		if seg_id >= 0:
			print("road: segment %d (%d -> %d)" % [seg_id, last_node, new_node])
		else:
			print("road: segment failed (may already exist)")
	last_node = new_node

func _handle_curve_click(pos: Vector2) -> void:
	match curve_state:
		0:
			curve_a = _new_node(pos)
			curve_state = 1
			print("curve: A=%d placed; click B" % curve_a)
		1:
			curve_b = _new_node(pos)
			curve_state = 2
			print("curve: B=%d placed; click ctrl_a" % curve_b)
		2:
			curve_ctrl_a = pos
			curve_state = 3
			print("curve: ctrl_a=(%.1f, %.1f); click ctrl_b" % [pos.x, pos.y])
		3:
			var seg_id: int = bridge.add_road_segment_curved(
				curve_a, curve_b,
				curve_ctrl_a.x, curve_ctrl_a.y,
				pos.x, pos.y,
			)
			if seg_id >= 0:
				print("curve: segment %d (A=%d B=%d)" % [seg_id, curve_a, curve_b])
			else:
				print("curve: failed")
			curve_state = 0
			curve_a = -1
			curve_b = -1
			last_node = -1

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
	var buf: PackedFloat32Array = bridge.get_road_nodes_buffer()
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

func _node_position(node_id: int) -> Vector2:
	if node_id < 0: return Vector2.ZERO
	var buf: PackedFloat32Array = bridge.get_road_nodes_buffer()
	for i in int(buf.size() / 3.0):
		if int(buf[i * 3 + 2]) == node_id:
			return Vector2(buf[i * 3 + 0], buf[i * 3 + 1])
	return Vector2.ZERO

func _process(_delta: float) -> void:
	if not road_mode or bridge == null:
		if _cursor_marker != null: _cursor_marker.visible = false
		if _preview_line != null: _preview_line.mesh = null
		return
	var cam := get_viewport().get_camera_3d()
	if cam == null:
		_cursor_marker.visible = false
		return
	var mouse_pos := get_viewport().get_mouse_position()
	var hit = cam.pick_ground(mouse_pos)
	if hit == null:
		_cursor_marker.visible = false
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
			mat.albedo_color = Color(0.2, 1.0, 0.2)
			mat.emission = Color(0.2, 1.0, 0.2)
		"road":
			mat.albedo_color = Color(0.2, 0.8, 1.0)
			mat.emission = Color(0.2, 0.8, 1.0)
		"angle+road":
			mat.albedo_color = Color(0.6, 0.4, 1.0)
			mat.emission = Color(0.6, 0.4, 1.0)
		"angle":
			mat.albedo_color = Color(1.0, 0.5, 0.0)
			mat.emission = Color(1.0, 0.5, 0.0)
		_:
			mat.albedo_color = Color(1.0, 1.0, 0.0)
			mat.emission = Color(1.0, 1.0, 0.0)
	_update_preview_line(display_pos, h)

func _update_preview_line(cursor_pos: Vector2, cursor_h: float) -> void:
	if curve_mode and curve_state == 3 and curve_a >= 0 and curve_b >= 0:
		var a_pos := _node_position(curve_a)
		var b_pos := _node_position(curve_b)
		var a_h: float = bridge.get_terrain_height(a_pos.x, a_pos.y) + 0.15
		var b_h: float = bridge.get_terrain_height(b_pos.x, b_pos.y) + 0.15
		var ca_h: float = bridge.get_terrain_height(curve_ctrl_a.x, curve_ctrl_a.y) + 0.15
		var cb_h: float = bridge.get_terrain_height(cursor_pos.x, cursor_pos.y) + 0.15
		var steps := 24
		var im := ImmediateMesh.new()
		var mat := StandardMaterial3D.new()
		mat.albedo_color = Color(1.0, 1.0, 0.0)
		mat.emission_enabled = true
		mat.emission = Color(1.0, 1.0, 0.0)
		mat.emission_energy_multiplier = 5.0
		mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		mat.no_depth_test = true
		im.surface_begin(Mesh.PRIMITIVE_LINE_STRIP, mat)
		for i in steps + 1:
			var t := i / float(steps)
			var mt := 1.0 - t
			var x := mt*mt*mt*a_pos.x + 3*mt*mt*t*curve_ctrl_a.x + 3*mt*t*t*cursor_pos.x + t*t*t*b_pos.x
			var y := mt*mt*mt*a_h + 3*mt*mt*t*ca_h + 3*mt*t*t*cb_h + t*t*t*b_h
			var z := mt*mt*mt*a_pos.y + 3*mt*mt*t*curve_ctrl_a.y + 3*mt*t*t*cursor_pos.y + t*t*t*b_pos.y
			im.surface_add_vertex(Vector3(x, y, z))
		im.surface_end()
		_preview_line.mesh = im
		return

	var anchor := Vector2.ZERO
	var has_anchor := false
	if curve_mode:
		match curve_state:
			1:
				anchor = _node_position(curve_a)
				has_anchor = curve_a >= 0
			2:
				anchor = _node_position(curve_b)
				has_anchor = curve_b >= 0
			3:
				anchor = curve_ctrl_a
				has_anchor = true
			_:
				has_anchor = false
	else:
		if last_node >= 0:
			anchor = _node_position(last_node)
			has_anchor = true
	if not has_anchor:
		_preview_line.mesh = null
		return
	var anchor_h: float = bridge.get_terrain_height(anchor.x, anchor.y) + 1.2
	var im := ImmediateMesh.new()
	var mat := StandardMaterial3D.new()
	mat.albedo_color = Color(1.0, 1.0, 0.0)
	mat.emission_enabled = true
	mat.emission = Color(1.0, 1.0, 0.0)
	mat.emission_energy_multiplier = 5.0
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.no_depth_test = true
	im.surface_begin(Mesh.PRIMITIVE_LINE_STRIP, mat)
	im.surface_add_vertex(Vector3(anchor.x, anchor_h, anchor.y))
	im.surface_add_vertex(Vector3(cursor_pos.x, cursor_h, cursor_pos.y))
	im.surface_end()
	_preview_line.mesh = im