extends Node3D

## Move It / Select mode.
## Click a node or segment to select. Shift+click to add.
## Drag a node -> moves selected nodes (cascade: all selected nodes translate
##   together, ctrl points follow).
## Drag a single straight segment -> bends it, keeping the grabbed point
##   under the cursor.
## Shift+right-click a segment -> split at the closest point.
## Right-click -> deselect all.
## Delete / Backspace -> delete selection (segments first, then cascade nodes).
## Esc -> deselect all.

@export var bridge_path: NodePath = "../CityBridge"
@export var road_editor_path: NodePath = "../RoadEditor"
@export var move_angle_snap_enabled := false
@export var move_angle_snap_step_deg := 15.0
@export var move_tangent_snap_enabled := false
@export var move_trajectory_snap_enabled := false
@export var move_grid_snap_enabled := false
@export var move_grid_snap_size := 1.0
@export var move_distance_snap_enabled := false
@export var move_distance_snap_increment := 5.0
const NODE_PICK_RADIUS := 6.0
const SEG_PICK_RADIUS := 4.0
const CURVE_HANDLE_PICK_RADIUS := 5.5
const MOVE_TANGENT_SOFTNESS_DEG := 25.0
const MOVE_TANGENT_MAX_BIAS := 0.22

@onready var bridge: Node = get_node_or_null(bridge_path)
@onready var road_editor: Node = get_node_or_null(road_editor_path)

var is_active: bool = false
var selection: Array = []  # each entry {kind: "node"|"segment", id: int}

# Drag state
var _dragging: bool = false
var _drag_kind: String = "none"  # "node" | "segment" | "none"
var _drag_start_sim: Vector2 = Vector2.ZERO
var _drag_last_sim: Vector2 = Vector2.ZERO
var _drag_seg_id: int = -1
var _drag_seg_t: float = 0.5
var _drag_anchor_id: int = -1
var _drag_anchor_origin: Vector2 = Vector2.ZERO
const SEGMENT_DRAG_THRESHOLD := 0.25

# Hover state (for highlight)
var _hover_kind: String = "none"
var _hover_id: int = -1
var _hover_pos: Vector2 = Vector2.ZERO
var _last_hover_mouse_pos := Vector2(INF, INF)
var _last_hover_roads_revision := -1

# Highlight overlay
var _hover_ring: MeshInstance3D
var _hover_seg_mi: MeshInstance3D
var _curve_handle_guides: MeshInstance3D
var _move_preview_line: MeshInstance3D
var _move_grid_preview: MeshInstance3D
var _move_target_marker: MeshInstance3D
var _move_measurement: Label3D
var _move_guide_material: StandardMaterial3D
var _move_trajectory_candidate: Dictionary = {}
var _curve_handle_markers: Array[MeshInstance3D] = []
var _selected_rings: Dictionary = {}   # node_id -> MeshInstance3D
var _selected_segs: Dictionary = {}    # seg_id -> MeshInstance3D
var _drag_control_index := -1

func _ready() -> void:
	_hover_ring = _make_ring(Color(1.0, 1.0, 0.9))
	_hover_ring.visible = false
	add_child(_hover_ring)
	_hover_seg_mi = MeshInstance3D.new()
	add_child(_hover_seg_mi)
	_curve_handle_guides = MeshInstance3D.new()
	add_child(_curve_handle_guides)
	_move_preview_line = MeshInstance3D.new()
	add_child(_move_preview_line)
	_move_grid_preview = MeshInstance3D.new()
	add_child(_move_grid_preview)
	_move_target_marker = _make_curve_handle_marker()
	_move_target_marker.visible = false
	add_child(_move_target_marker)
	_move_measurement = Label3D.new()
	_move_measurement.font_size = 46
	_move_measurement.pixel_size = 0.035
	_move_measurement.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	_move_measurement.outline_size = 8
	_move_measurement.no_depth_test = true
	_move_measurement.modulate = Color(1.0, 1.0, 1.0)
	_move_measurement.visible = false
	add_child(_move_measurement)
	_move_guide_material = _make_guide_material(Color(0.025, 0.12, 0.28, 0.96))
	for _i in 2:
		var marker := _make_curve_handle_marker()
		marker.visible = false
		add_child(marker)
		_curve_handle_markers.append(marker)

func set_active(active: bool) -> void:
	if active == is_active: return
	is_active = active
	if not active:
		_clear_selection()
		_hover_kind = "none"
		_hover_id = -1
		_hover_ring.visible = false
		_hover_seg_mi.mesh = null
		_curve_handle_guides.mesh = null
		_move_preview_line.mesh = null
		_move_grid_preview.mesh = null
		_move_target_marker.visible = false
		_move_measurement.visible = false
		_dragging = false
		_last_hover_mouse_pos = Vector2(INF, INF)
		_last_hover_roads_revision = -1

# ---- Pick / highlight ----

func _pick(sim_pos: Vector2) -> Dictionary:
	if bridge == null: return {"kind": "none"}
	var node_info: Dictionary = bridge.pick_road_node(sim_pos.x, sim_pos.y, NODE_PICK_RADIUS)
	if not node_info.is_empty():
		return {"kind": "node", "id": node_info["id"], "pos": Vector2(node_info["x"], node_info["y"])}
	var seg_info: Dictionary = bridge.closest_road_segment(sim_pos.x, sim_pos.y, SEG_PICK_RADIUS)
	if not seg_info.is_empty():
		return {"kind": "segment", "id": seg_info["seg_id"], "t": seg_info["t"]}
	return {"kind": "none"}

func _is_selected(kind: String, id: int) -> bool:
	for item in selection:
		if item["kind"] == kind and item["id"] == id:
			return true
	return false

func _add_to_selection(kind: String, id: int) -> void:
	if _is_selected(kind, id): return
	selection.append({"kind": kind, "id": id})
	_refresh_selection_visual()

func _remove_from_selection(kind: String, id: int) -> void:
	for i in range(selection.size() - 1, -1, -1):
		var item = selection[i]
		if item["kind"] == kind and item["id"] == id:
			selection.remove_at(i)
	_refresh_selection_visual()

func _toggle_selection(kind: String, id: int) -> void:
	if _is_selected(kind, id):
		_remove_from_selection(kind, id)
	else:
		_add_to_selection(kind, id)

func _clear_selection() -> void:
	selection.clear()
	_refresh_selection_visual()

# ---- Visuals ----

func _make_ring(color: Color) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = 1.8
	torus.outer_radius = 2.4
	mi.mesh = torus
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.emission_enabled = true
	mat.emission = color
	mat.emission_energy_multiplier = 2.0
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.no_depth_test = true
	mi.material_override = mat
	return mi

func _make_curve_handle_marker() -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	sphere.radius = 1.0
	sphere.height = 2.0
	mi.mesh = sphere
	var mat := StandardMaterial3D.new()
	mat.albedo_color = Color(1.0, 0.45, 0.1, 0.8)
	mat.emission_enabled = true
	mat.emission = Color(1.0, 0.25, 0.05)
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.no_depth_test = true
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mi.material_override = mat
	return mi

func _make_guide_material(color: Color) -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.emission_enabled = true
	mat.emission = color
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.no_depth_test = true
	mat.cull_mode = BaseMaterial3D.CULL_DISABLED
	return mat

func _set_ring_color(mi: MeshInstance3D, color: Color) -> void:
	var mat := mi.material_override as StandardMaterial3D
	if mat:
		mat.albedo_color = color
		mat.emission = color

func _make_segment_highlight(seg_id: int, color: Color) -> MeshInstance3D:
	var data: Dictionary = bridge.get_segment_highlight_mesh(seg_id)
	if data.is_empty(): return null
	var positions: PackedVector3Array = data.get("positions", PackedVector3Array())
	var indices: PackedInt32Array = data.get("indices", PackedInt32Array())
	if positions.is_empty() or indices.is_empty(): return null
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = positions
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var mi := MeshInstance3D.new()
	mi.mesh = mesh
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.cull_mode = BaseMaterial3D.CULL_DISABLED
	mat.no_depth_test = true
	mi.material_override = mat
	return mi

func _refresh_selection_visual() -> void:
	if bridge == null:
		return

	# Fetch the node buffer once, not once per selected node. Keep existing ring
	# instances alive across drag updates; only their transforms need changing.
	var has_selected_nodes := false
	for item in selection:
		if item["kind"] == "node":
			has_selected_nodes = true
			break
	var node_positions: Dictionary = {}
	if has_selected_nodes:
		var node_buffer_bridge_started := PerformanceMonitor.begin_scope("GodotToRust/get_road_nodes_buffer")
		var nodes_buf: PackedFloat32Array = bridge.get_road_nodes_buffer()
		PerformanceMonitor.end_scope("GodotToRust/get_road_nodes_buffer", node_buffer_bridge_started)
		for i in int(nodes_buf.size() / 3.0):
			var node_id := int(nodes_buf[i * 3 + 2])
			node_positions[node_id] = Vector2(nodes_buf[i * 3], nodes_buf[i * 3 + 1])

	var green := Color(0.2, 1.0, 0.3, 0.45)
	var dark_green := Color(0.1, 0.5, 0.15)
	var desired_ring_ids: Dictionary = {}
	for item in selection:
		if item["kind"] == "node":
			var nid: int = item["id"]
			if not node_positions.has(nid):
				continue
			desired_ring_ids[nid] = true
			var pos: Vector2 = node_positions[nid]
			var ring: MeshInstance3D = _selected_rings.get(nid)
			if ring == null:
				ring = _make_ring(dark_green)
				add_child(ring)
				_selected_rings[nid] = ring
			ring.position = Vector3(pos.x, bridge.get_terrain_height(pos.x, pos.y) + 1.0, pos.y)
	for existing_id in _selected_rings.keys():
		if not desired_ring_ids.has(existing_id):
			(_selected_rings[existing_id] as MeshInstance3D).queue_free()
			_selected_rings.erase(existing_id)

	# Segment highlights follow changing segment geometry and are replaced only
	# when the selection visual is explicitly refreshed.
	for mi in _selected_segs.values():
		mi.queue_free()
	_selected_segs.clear()
	for item in selection:
		if item["kind"] != "segment":
			continue
		var sid: int = item["id"]
		var mi := _make_segment_highlight(sid, green)
		if mi != null:
			add_child(mi)
			_selected_segs[sid] = mi
	_refresh_curve_handles()

func _refresh_curve_handles() -> void:
	var controls := PackedVector2Array()
	var endpoints := PackedVector2Array()
	var segment_id := -1
	if selection.size() == 1 and selection[0]["kind"] == "segment":
		segment_id = int(selection[0]["id"])
		controls = bridge.get_road_segment_curve_controls(segment_id)
		endpoints = bridge.get_road_segment_endpoints(segment_id)
	var guide_mesh: ImmediateMesh = null
	if controls.size() > 0 and endpoints.size() == 2:
		guide_mesh = ImmediateMesh.new()
		guide_mesh.surface_begin(Mesh.PRIMITIVE_LINES, _move_guide_material)
		_add_dotted_guide(guide_mesh, endpoints[0], controls[0])
		if controls.size() > 1:
			_add_dotted_guide(guide_mesh, controls[1], endpoints[1])
		else:
			_add_dotted_guide(guide_mesh, controls[0], endpoints[1])
		guide_mesh.surface_end()
	_curve_handle_guides.mesh = guide_mesh
	for index in _curve_handle_markers.size():
		var marker := _curve_handle_markers[index]
		if index >= controls.size():
			marker.visible = false
			continue
		var point := controls[index]
		var height: float = bridge.get_terrain_height(point.x, point.y) + 1.6
		marker.position = Vector3(point.x, height, point.y)
		marker.visible = true

func _add_dotted_guide(mesh: ImmediateMesh, start: Vector2, finish: Vector2) -> void:
	var delta := finish - start
	var distance := delta.length()
	if distance < 0.1:
		return
	var direction := delta / distance
	var offset := 0.0
	while offset < distance:
		var dash_end := minf(offset + 0.8, distance)
		var a := start + direction * offset
		var b := start + direction * dash_end
		mesh.surface_add_vertex(Vector3(a.x, bridge.get_terrain_height(a.x, a.y) + 1.1, a.y))
		mesh.surface_add_vertex(Vector3(b.x, bridge.get_terrain_height(b.x, b.y) + 1.1, b.y))
		offset += 1.35

func _pick_curve_control(sim_pos: Vector2) -> int:
	for index in _curve_handle_markers.size():
		var marker := _curve_handle_markers[index]
		if marker.visible:
			var handle_pos := Vector2(marker.position.x, marker.position.z)
			if sim_pos.distance_to(handle_pos) <= CURVE_HANDLE_PICK_RADIUS:
				return index
	return -1

func _update_hover_visual() -> void:
	if _hover_kind == "node":
		_hover_seg_mi.mesh = null
		_hover_ring.visible = true
		_set_ring_color(_hover_ring, Color(1.0, 1.0, 0.9))
		_hover_ring.position = Vector3(_hover_pos.x, bridge.get_terrain_height(_hover_pos.x, _hover_pos.y) + 1.0, _hover_pos.y)
	elif _hover_kind == "segment":
		_hover_ring.visible = false
		var mi := _make_segment_highlight(_hover_id, Color(1.0, 1.0, 0.2, 0.45))
		if mi != null:
			for c in _hover_seg_mi.get_children():
				c.queue_free()
			_hover_seg_mi.mesh = mi.mesh
			_hover_seg_mi.material_override = mi.material_override
			mi.queue_free()
		else:
			_hover_seg_mi.mesh = null
	else:
		_hover_ring.visible = false
		_hover_seg_mi.mesh = null

# ---- Input ----

func _unhandled_input(event: InputEvent) -> void:
	if not is_active or bridge == null: return
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_DELETE or event.keycode == KEY_BACKSPACE:
			_delete_selection()
			get_viewport().set_input_as_handled()
		elif event.keycode == KEY_ESCAPE:
			_clear_selection()
			get_viewport().set_input_as_handled()
	elif event is InputEventMouseButton:
		_handle_mouse_button(event)

func _handle_mouse_button(event: InputEventMouseButton) -> void:
	if event.button_index == MOUSE_BUTTON_RIGHT and event.pressed:
		if event.shift_pressed:
			var right_click_camera := get_viewport().get_camera_3d()
			if right_click_camera == null: return
			var right_click_hit = right_click_camera.pick_ground(event.position)
			if right_click_hit == null: return
			_handle_right_click(Vector2(right_click_hit.x, right_click_hit.z))
		else:
			_clear_selection()
		get_viewport().set_input_as_handled()
		return

	var camera := get_viewport().get_camera_3d()
	if camera == null: return
	if event.button_index == MOUSE_BUTTON_LEFT and event.pressed:
		var left_click_hit = camera.pick_ground(event.position)
		if left_click_hit == null: return
		var sim_pos := Vector2(left_click_hit.x, left_click_hit.z)
		_handle_left_click(sim_pos, event.shift_pressed)
		get_viewport().set_input_as_handled()
	elif event.button_index == MOUSE_BUTTON_LEFT and not event.pressed:
		_end_drag()

func _handle_left_click(sim_pos: Vector2, shift: bool) -> void:
	if not shift and selection.size() == 1 and selection[0]["kind"] == "segment":
		var control_index := _pick_curve_control(sim_pos)
		if control_index >= 0:
			_drag_start_sim = sim_pos
			_drag_last_sim = sim_pos
			_dragging = true
			_drag_kind = "curve_control"
			_drag_seg_id = int(selection[0]["id"])
			_drag_control_index = control_index
			var endpoints: PackedVector2Array = bridge.get_road_segment_endpoints(_drag_seg_id)
			if endpoints.size() == 2:
				_drag_anchor_origin = endpoints[0] if control_index == 0 else endpoints[1]
			return
	var pick := _pick(sim_pos)
	if pick["kind"] == "none":
		if not shift:
			_clear_selection()
		return
	if shift:
		_toggle_selection(pick["kind"], pick["id"])
		return
	# Not shift: select (keep current if already in selection, allowing drag)
	if not _is_selected(pick["kind"], pick["id"]):
		_clear_selection()
		_add_to_selection(pick["kind"], pick["id"])
	# Start drag
	_drag_start_sim = sim_pos
	_drag_last_sim = sim_pos
	if pick["kind"] == "node":
		_dragging = true
		_drag_kind = "node"
		_drag_anchor_id = int(pick["id"])
		_drag_anchor_origin = pick["pos"]
	elif pick["kind"] == "segment":
		if selection.size() == 1 and selection[0]["kind"] == "segment" and selection[0]["id"] == pick["id"]:
			_dragging = true
			_drag_kind = "segment"
			_drag_seg_id = pick["id"]
			_drag_seg_t = pick["t"]

func _end_drag() -> void:
	_dragging = false
	_drag_kind = "none"
	_drag_seg_id = -1
	_drag_control_index = -1
	_drag_anchor_id = -1
	_move_preview_line.mesh = null
	_move_grid_preview.mesh = null
	_move_target_marker.visible = false
	_move_measurement.visible = false

func _handle_right_click(sim_pos: Vector2) -> void:
	# Split the segment at this point if any.
	var seg_info: Dictionary = bridge.closest_road_segment(sim_pos.x, sim_pos.y, SEG_PICK_RADIUS)
	if not seg_info.is_empty():
		var result: Dictionary = bridge.split_road_segment_at(sim_pos.x, sim_pos.y, SEG_PICK_RADIUS)
		if not result.is_empty():
			print("split segment %d -> new node %d, new seg %d" % [
				seg_info["seg_id"], result.get("new_node_id", -1), result.get("new_seg_id", -1)
			])
		return
	_clear_selection()

func _process(_delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/select_editor._process")
	_process_profiled(_delta)
	PerformanceMonitor.end_scope("Godot/select_editor._process", profile_started)

func _process_profiled(_delta: float) -> void:
	if not is_active or bridge == null: return
	var cam := get_viewport().get_camera_3d()
	if cam == null: return
	var mouse_pos := get_viewport().get_mouse_position()

	# Hover picking is only needed when the pointer or road geometry changes.
	# Dragging has its own cursor-driven update path and does not need a second
	# road pick every frame.
	var roads_revision: int = bridge.get_roads_revision()
	if not _dragging and mouse_pos == _last_hover_mouse_pos and roads_revision == _last_hover_roads_revision:
		return
	_last_hover_mouse_pos = mouse_pos
	_last_hover_roads_revision = roads_revision

	var hit = cam.pick_ground(mouse_pos)
	if hit == null:
		if not _dragging and _hover_kind != "none":
			_hover_kind = "none"
			_hover_id = -1
			_update_hover_visual()
		return
	var sim_pos := Vector2(hit.x, hit.z)

	if _dragging:
		if _drag_kind != "segment" or _drag_start_sim.distance_to(sim_pos) >= SEGMENT_DRAG_THRESHOLD:
			_apply_drag(sim_pos)
		_drag_last_sim = sim_pos
		return

	# Update hover visual
	var pick := _pick(sim_pos)
	if pick["kind"] != _hover_kind or (pick["kind"] != "none" and pick["id"] != _hover_id):
		_hover_kind = pick["kind"]
		_hover_id = pick["id"] if pick["kind"] != "none" else -1
		_hover_pos = pick.get("pos", Vector2.ZERO)
		_update_hover_visual()

func _apply_drag(sim_pos: Vector2) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/select_editor._apply_drag")
	_apply_drag_profiled(sim_pos)
	PerformanceMonitor.end_scope("Godot/select_editor._apply_drag", profile_started)

func _apply_drag_profiled(sim_pos: Vector2) -> void:
	if _drag_kind == "node":
		var delta := sim_pos - _drag_last_sim
		if delta.length() < 0.001: return
		var ids := PackedInt32Array()
		var xs := PackedFloat32Array()
		var ys := PackedFloat32Array()
		var nodes_buf: PackedFloat32Array = bridge.get_road_nodes_buffer()
		var node_positions: Dictionary = {}
		for i in int(nodes_buf.size() / 3.0):
			node_positions[int(nodes_buf[i * 3 + 2])] = Vector2(nodes_buf[i * 3], nodes_buf[i * 3 + 1])
		if not node_positions.has(_drag_anchor_id):
			return
		var anchor_pos: Vector2 = node_positions[_drag_anchor_id]
		var target_pos := _snap_move_position(anchor_pos + delta, _drag_anchor_origin, _drag_anchor_id)
		var move_delta := target_pos - anchor_pos
		if move_delta.length() < 0.001:
			_update_move_preview(_drag_anchor_origin, target_pos)
			return
		for item in selection:
			if item["kind"] != "node": continue
			var nid: int = item["id"]
			if not node_positions.has(nid):
				continue
			var current_pos: Vector2 = node_positions[nid]
			ids.append(nid)
			xs.append(current_pos.x + move_delta.x)
			ys.append(current_pos.y + move_delta.y)
		if ids.size() > 0:
			var move_bridge_started := PerformanceMonitor.begin_scope("GodotToRust/move_road_nodes")
			bridge.move_road_nodes(ids, xs, ys)
			PerformanceMonitor.end_scope("GodotToRust/move_road_nodes", move_bridge_started)
			_refresh_selection_visual()
		_update_move_preview(_drag_anchor_origin, target_pos)
	elif _drag_kind == "segment":
		var delta := sim_pos - _drag_last_sim
		if delta.length() < 0.001: return
		var drag_bridge_started := PerformanceMonitor.begin_scope("GodotToRust/drag_road_segment")
		bridge.drag_road_segment(_drag_seg_id, _drag_seg_t, sim_pos.x, sim_pos.y)
		PerformanceMonitor.end_scope("GodotToRust/drag_road_segment", drag_bridge_started)
		_refresh_selection_visual()
	elif _drag_kind == "curve_control":
		var delta := sim_pos - _drag_last_sim
		if delta.length() < 0.001: return
		var target_pos := _snap_move_position(sim_pos, _drag_anchor_origin, -1)
		if bridge.set_road_segment_curve_control(
			_drag_seg_id, _drag_control_index, target_pos.x, target_pos.y
		):
			_refresh_selection_visual()
		_update_move_preview(_drag_anchor_origin, target_pos)

func _snap_move_position(pos: Vector2, origin: Vector2, node_id: int) -> Vector2:
	var resolved := pos
	var delta := resolved - origin
	if move_tangent_snap_enabled and node_id >= 0 and delta.length_squared() > 1e-6:
		var tangent := Vector2.ZERO
		var best_error := INF
		var tangents: PackedVector2Array = bridge.get_road_tangents_at_node(node_id)
		for candidate in tangents:
			var error := absf(wrapf(delta.angle() - candidate.angle() + PI, 0.0, TAU) - PI)
			if error < best_error:
				best_error = error
				tangent = candidate
		var softness := deg_to_rad(MOVE_TANGENT_SOFTNESS_DEG)
		if tangent.length_squared() > 0.5 and best_error < softness:
			var signed_error := wrapf(delta.angle() - tangent.angle() + PI, 0.0, TAU) - PI
			var influence := MOVE_TANGENT_MAX_BIAS * (1.0 - absf(signed_error) / softness)
			var angle := delta.angle() - signed_error * influence
			resolved = origin + Vector2(cos(angle), sin(angle)) * delta.length()
			delta = resolved - origin
	if move_angle_snap_enabled and delta.length_squared() > 1e-6:
		var step := deg_to_rad(maxf(move_angle_snap_step_deg, 0.1))
		var target_angle: float = round(delta.angle() / step) * step
		var angular_error := wrapf(delta.angle() - target_angle + PI, 0.0, TAU) - PI
		var softness := minf(step * 0.35, deg_to_rad(8.0))
		if absf(angular_error) < softness:
			var angle := delta.angle() - angular_error * (1.0 - absf(angular_error) / softness)
			resolved = origin + Vector2(cos(angle), sin(angle)) * delta.length()
			delta = resolved - origin
	if move_distance_snap_enabled and delta.length() >= 1.0:
		var increment := maxf(move_distance_snap_increment, 0.1)
		var snapped_distance: float = round(delta.length() / increment) * increment
		if snapped_distance >= 1.0 and absf(delta.length() - snapped_distance) <= minf(increment * 0.2, 1.0):
			resolved = origin + delta.normalized() * snapped_distance
	if move_grid_snap_enabled:
		var grid_step := maxf(move_grid_snap_size, 0.1)
		resolved = Vector2(round(resolved.x / grid_step) * grid_step, round(resolved.y / grid_step) * grid_step)
	if move_trajectory_snap_enabled and road_editor != null:
		var trajectory: Dictionary = road_editor.find_trajectory_candidate(resolved, 14.0, node_id)
		if not trajectory.is_empty() and bool(trajectory.get("snap", false)):
			resolved = trajectory["position"]
			_move_trajectory_candidate = trajectory
		else:
			_move_trajectory_candidate = trajectory
	else:
		_move_trajectory_candidate.clear()
	return resolved

func _update_move_preview(origin: Vector2, target: Vector2) -> void:
	var mesh := ImmediateMesh.new()
	var origin_height: float = bridge.get_terrain_height(origin.x, origin.y) + 1.0
	var target_height: float = bridge.get_terrain_height(target.x, target.y) + 1.0
	var displacement := target - origin
	if displacement.length_squared() > 0.000001:
		var side := Vector2(-displacement.y, displacement.x).normalized() * 0.12
		var a := origin - side
		var b := origin + side
		var c := target - side
		var d := target + side
		mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLES, _move_guide_material)
		mesh.surface_add_vertex(Vector3(a.x, origin_height, a.y))
		mesh.surface_add_vertex(Vector3(b.x, origin_height, b.y))
		mesh.surface_add_vertex(Vector3(c.x, target_height, c.y))
		mesh.surface_add_vertex(Vector3(c.x, target_height, c.y))
		mesh.surface_add_vertex(Vector3(b.x, origin_height, b.y))
		mesh.surface_add_vertex(Vector3(d.x, target_height, d.y))
		mesh.surface_end()
	mesh.surface_begin(Mesh.PRIMITIVE_LINES, _move_guide_material)
	if not _move_trajectory_candidate.is_empty():
		var ray_origin: Vector2 = _move_trajectory_candidate["origin"]
		var ray_direction: Vector2 = _move_trajectory_candidate["direction"]
		var ray_end: Vector2 = _move_trajectory_candidate["position"]
		_add_dotted_guide(mesh, ray_origin, ray_end)
	mesh.surface_end()
	_move_preview_line.mesh = mesh
	_move_target_marker.position = Vector3(target.x, target_height + 0.8, target.y)
	_move_target_marker.visible = true
	var bearing := fposmod(rad_to_deg(atan2(displacement.y, displacement.x)), 360.0)
	_move_measurement.text = "%.1f m | %.1f deg" % [displacement.length(), bearing]
	_move_measurement.position = Vector3(
		(target.x + origin.x) * 0.5,
		bridge.get_terrain_height((target.x + origin.x) * 0.5, (target.y + origin.y) * 0.5) + 4.0,
		(target.y + origin.y) * 0.5
	)
	_move_measurement.visible = true
	_update_move_grid(target)

func _update_move_grid(center: Vector2) -> void:
	if not move_grid_snap_enabled:
		_move_grid_preview.mesh = null
		return
	var snap_step := maxf(move_grid_snap_size, 0.1)
	var visual_step := snap_step * maxf(1.0, ceil(1.0 / snap_step))
	var count := 8
	var extent := visual_step * float(count)
	var grid_center := Vector2(round(center.x / visual_step) * visual_step, round(center.y / visual_step) * visual_step)
	var height: float = bridge.get_terrain_height(center.x, center.y) + 0.55
	var mesh := ImmediateMesh.new()
	mesh.surface_begin(Mesh.PRIMITIVE_LINES, _move_guide_material)
	for index in range(-count, count + 1):
		var offset := float(index) * visual_step
		mesh.surface_add_vertex(Vector3(grid_center.x + offset, height, grid_center.y - extent))
		mesh.surface_add_vertex(Vector3(grid_center.x + offset, height, grid_center.y + extent))
		mesh.surface_add_vertex(Vector3(grid_center.x - extent, height, grid_center.y + offset))
		mesh.surface_add_vertex(Vector3(grid_center.x + extent, height, grid_center.y + offset))
	mesh.surface_end()
	_move_grid_preview.mesh = mesh

func _delete_selection() -> void:
	if selection.is_empty(): return
	# Segments first, then nodes (so node cascade doesn't fight)
	var seg_ids: Array[int] = []
	var node_ids: Array[int] = []
	for item in selection:
		if item["kind"] == "segment": seg_ids.append(item["id"])
		else: node_ids.append(item["id"])
	for sid in seg_ids:
		bridge.delete_road_segment(sid)
	for nid in node_ids:
		bridge.delete_road_node(nid)
	print("deleted %d segments, %d nodes" % [seg_ids.size(), node_ids.size()])
	_clear_selection()
