extends Node3D

## Neon overlays for road traffic lanes (orange) and sidewalks (cyan).
## These show the technical pathing geometry — not decorative lane markings.
## Toggle visibility with P.

@export var bridge_path: NodePath = "../CityBridge"
@export var show_paths := false

@onready var bridge: Node = get_node_or_null(bridge_path)

var lane_mi: MeshInstance3D
var sidewalk_mi: MeshInstance3D
var lane_placeholder_mi: MultiMeshInstance3D
var last_rev := -1

func _ready() -> void:
	lane_mi = _make_lines_node(Color(1.0, 0.55, 0.0))
	sidewalk_mi = _make_lines_node(Color(0.0, 1.0, 1.0))
	add_child(lane_mi)
	add_child(sidewalk_mi)
	lane_placeholder_mi = _make_lane_placeholder_node()
	add_child(lane_placeholder_mi)
	lane_mi.visible = show_paths
	sidewalk_mi.visible = show_paths
	lane_placeholder_mi.visible = true

func _make_lines_node(color: Color) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.emission_enabled = true
	mat.emission = color
	mat.emission_energy_multiplier = 6.0
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.no_depth_test = true
	mi.material_override = mat
	return mi

func _process(_delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/debug_paths._process")
	_process_profiled(_delta)
	PerformanceMonitor.end_scope("Godot/debug_paths._process", profile_started)

func _process_profiled(_delta: float) -> void:
	if bridge == null: return
	var rev: int = bridge.get_roads_revision()
	if rev == last_rev: return
	last_rev = rev
	_rebuild()

func _rebuild() -> void:
	var data: Dictionary = bridge.get_debug_paths_buffer()
	_apply_lines(lane_mi, data.get("lane_lines", PackedVector3Array()))
	_apply_lines(sidewalk_mi, data.get("sidewalk_lines", PackedVector3Array()))
	_apply_lane_placeholders(data.get("lane_lines", PackedVector3Array()))

func _apply_lines(mi: MeshInstance3D, verts: PackedVector3Array) -> void:
	if verts.is_empty():
		mi.mesh = null
		return
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = verts
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_LINES, arrays)
	mi.mesh = mesh

func _input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and event.keycode == KEY_P:
		show_paths = not show_paths
		if show_paths:
			last_rev = -1
		lane_mi.visible = show_paths
		sidewalk_mi.visible = show_paths
		lane_placeholder_mi.visible = true
		print("paths visible: ", show_paths)


func _make_lane_placeholder_node() -> MultiMeshInstance3D:
	var instance := MultiMeshInstance3D.new()
	var multi := MultiMesh.new()
	multi.transform_format = MultiMesh.TRANSFORM_3D
	var block := BoxMesh.new()
	block.size = Vector3(1.35, 0.55, 2.6)
	var material := StandardMaterial3D.new()
	material.albedo_color = Color(0.42, 0.44, 0.47, 0.82)
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.roughness = 0.95
	block.material = material
	multi.mesh = block
	instance.multimesh = multi
	return instance

func _apply_lane_placeholders(verts: PackedVector3Array) -> void:
	var multi := lane_placeholder_mi.multimesh
	if verts.size() < 2:
		multi.instance_count = 0
		return
	var transforms: Array[Transform3D] = []
	for i in range(0, verts.size() - 1, 2):
		if ((i / 2) % 4) != 0:
			continue
		var a := verts[i]
		var b := verts[i + 1]
		var direction := b - a
		direction.y = 0.0
		if direction.length_squared() < 0.0001:
			continue
		direction = direction.normalized()
		var midpoint := (a + b) * 0.5
		midpoint.y += 0.12
		transforms.append(Transform3D(Basis.looking_at(direction, Vector3.UP), midpoint))
	multi.instance_count = transforms.size()
	for i in transforms.size():
		multi.set_instance_transform(i, transforms[i])
