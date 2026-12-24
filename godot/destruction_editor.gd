extends Node3D

## Destruction mode.
## Hover over a node or segment — red highlight.
## Click — delete (segment or node+cascade).
## No selection persistence.

@export var bridge_path: NodePath = "../CityBridge"
const NODE_PICK_RADIUS := 6.0
const SEG_PICK_RADIUS := 4.0

@onready var bridge: Node = get_node_or_null(bridge_path)

var is_active: bool = false

var _hover_kind: String = "none"
var _hover_id: int = -1
var _hover_pos: Vector2 = Vector2.ZERO

var _hover_ring: MeshInstance3D
var _hover_seg_mi: MeshInstance3D

func _ready() -> void:
	_hover_ring = _make_ring(Color(1.0, 0.15, 0.15))
	_hover_ring.visible = false
	add_child(_hover_ring)
	_hover_seg_mi = MeshInstance3D.new()
	add_child(_hover_seg_mi)

func set_active(active: bool) -> void:
	if active == is_active: return
	is_active = active
	if not active:
		_hover_kind = "none"
		_hover_id = -1
		_hover_ring.visible = false
		_hover_seg_mi.mesh = null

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
	mat.emission_energy_multiplier = 2.5
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.no_depth_test = true
	mi.material_override = mat
	return mi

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

func _pick(sim_pos: Vector2) -> Dictionary:
	if bridge == null: return {"kind": "none"}
	var node_info: Dictionary = bridge.pick_road_node(sim_pos.x, sim_pos.y, NODE_PICK_RADIUS)
	if not node_info.is_empty():
		return {"kind": "node", "id": node_info["id"], "pos": Vector2(node_info["x"], node_info["y"])}
	var seg_info: Dictionary = bridge.closest_road_segment(sim_pos.x, sim_pos.y, SEG_PICK_RADIUS)
	if not seg_info.is_empty():
		return {"kind": "segment", "id": seg_info["seg_id"]}
	return {"kind": "none"}

func _update_hover_visual() -> void:
	if _hover_kind == "node":
		_hover_seg_mi.mesh = null
		_hover_ring.visible = true
		_hover_ring.position = Vector3(_hover_pos.x, bridge.get_terrain_height(_hover_pos.x, _hover_pos.y) + 1.0, _hover_pos.y)
	elif _hover_kind == "segment":
		_hover_ring.visible = false
		var mi := _make_segment_highlight(_hover_id, Color(1.0, 0.2, 0.2, 0.5))
		if mi != null:
			_hover_seg_mi.mesh = mi.mesh
			_hover_seg_mi.material_override = mi.material_override
			mi.queue_free()
		else:
			_hover_seg_mi.mesh = null
	else:
		_hover_ring.visible = false
		_hover_seg_mi.mesh = null

func _unhandled_input(event: InputEvent) -> void:
	if not is_active or bridge == null: return
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		var cam := get_viewport().get_camera_3d()
		if cam == null: return
		var hit = cam.pick_ground(event.position)
		if hit == null: return
		var sim_pos := Vector2(hit.x, hit.z)
		var pick := _pick(sim_pos)
		if pick["kind"] == "node":
			bridge.delete_road_node(pick["id"])
			print("deleted node %d" % pick["id"])
		elif pick["kind"] == "segment":
			bridge.delete_road_segment(pick["id"])
			print("deleted segment %d" % pick["id"])
		get_viewport().set_input_as_handled()

func _process(_delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/destruction_editor._process")
	_process_profiled(_delta)
	PerformanceMonitor.end_scope("Godot/destruction_editor._process", profile_started)

func _process_profiled(_delta: float) -> void:
	if not is_active or bridge == null: return
	var cam := get_viewport().get_camera_3d()
	if cam == null: return
	var hit = cam.pick_ground(get_viewport().get_mouse_position())
	if hit == null: return
	var sim_pos := Vector2(hit.x, hit.z)
	var pick := _pick(sim_pos)
	var new_kind = pick["kind"]
	var new_id = pick["id"] if new_kind != "none" else -1
	if new_kind != _hover_kind or new_id != _hover_id:
		_hover_kind = new_kind
		_hover_id = new_id
		_hover_pos = pick.get("pos", Vector2.ZERO)
		_update_hover_visual()
