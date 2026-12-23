extends Node3D

## Builds batched road surfaces by material. Rust remains authoritative for
## road profiles, sampled geometry, terrain height, and lane allocation.

@export var bridge_path: NodePath = "../CityBridge"

@onready var bridge: Node = get_node_or_null(bridge_path)

var last_rev := -1
var mesh_instance: MeshInstance3D
var asphalt_material: StandardMaterial3D
var concrete_material: StandardMaterial3D
var marking_material: StandardMaterial3D

func _ready() -> void:
	mesh_instance = MeshInstance3D.new()
	add_child(mesh_instance)

	asphalt_material = _make_material(Color(0.105, 0.11, 0.12), 0.94)
	concrete_material = _make_material(Color(0.38, 0.39, 0.38), 0.88)
	marking_material = _make_material(Color(0.88, 0.86, 0.76), 0.72)

func _make_material(color: Color, roughness: float) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = roughness
	material.shading_mode = BaseMaterial3D.SHADING_MODE_PER_PIXEL
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	return material

func _process(_delta: float) -> void:
	if bridge == null:
		return
	var rev: int = bridge.get_roads_revision()
	if rev == last_rev:
		return
	last_rev = rev
	_rebuild()

func _add_surface(mesh: ArrayMesh, data: Dictionary, prefix: String, material: Material) -> void:
	var positions: PackedVector3Array = data.get(prefix + "_positions", PackedVector3Array())
	var indices: PackedInt32Array = data.get(prefix + "_indices", PackedInt32Array())
	if positions.is_empty() or indices.is_empty():
		return

	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = positions
	arrays[Mesh.ARRAY_NORMAL] = data.get(prefix + "_normals", PackedVector3Array())
	arrays[Mesh.ARRAY_TEX_UV] = data.get(prefix + "_uvs", PackedVector2Array())
	arrays[Mesh.ARRAY_INDEX] = indices

	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	mesh.surface_set_material(mesh.get_surface_count() - 1, material)

func _rebuild() -> void:
	if bridge == null:
		return
	var data: Dictionary = bridge.get_road_segments_buffer()
	var mesh := ArrayMesh.new()

	_add_surface(mesh, data, "asphalt", asphalt_material)
	_add_surface(mesh, data, "concrete", concrete_material)
	_add_surface(mesh, data, "marking", marking_material)

	mesh_instance.mesh = mesh if mesh.get_surface_count() > 0 else null
