extends Node3D

## Rebuilds one ArrayMesh whenever the roads revision changes.
## Revision comes from bridge.get_roads_revision(); it is bumped by
## every node/segment add, and forced to >=1 by load() so a loaded
## world rebuilds on the first frame after init.

@export var bridge_path: NodePath = "../CityBridge"

@onready var bridge: Node = get_node_or_null(bridge_path)

var last_rev := -1
var mesh_instance: MeshInstance3D

func _ready() -> void:
	mesh_instance = MeshInstance3D.new()
	var mat := StandardMaterial3D.new()
	mat.albedo_color = Color(0.22, 0.22, 0.24)
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_PER_PIXEL
	mesh_instance.material_override = mat
	add_child(mesh_instance)
	mat.cull_mode = BaseMaterial3D.CULL_DISABLED

func _process(_delta: float) -> void:
	if bridge == null:
		return
	var rev: int = bridge.get_roads_revision()
	if rev == last_rev:
		return
	last_rev = rev
	_rebuild()

func _rebuild() -> void:
	if bridge == null:
		return
	var data: Dictionary = bridge.get_road_segments_buffer()
	var positions: PackedVector3Array = data.get("positions", PackedVector3Array())
	var indices: PackedInt32Array = data.get("indices", PackedInt32Array())
	if positions.is_empty() or indices.is_empty():
		mesh_instance.mesh = null
		print("roads rebuilt: empty")
		return

	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = positions
	arrays[Mesh.ARRAY_NORMAL] = data.get("normals", PackedVector3Array())
	arrays[Mesh.ARRAY_TEX_UV] = data.get("uvs", PackedVector2Array())
	arrays[Mesh.ARRAY_INDEX]  = indices

	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	mesh_instance.mesh = mesh

	# positions.size() is now the vertex count directly (was size() / 3).
	# int(indices.size() / 3.0) avoids the GDScript integer-division warning.
	print("roads rebuilt: %d verts, %d tris" % [positions.size(), int(indices.size() / 3.0)])
