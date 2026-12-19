extends Node3D

## Builds one ArrayMesh per terrain chunk, rebuilds when get_terrain_revision()
## changes. last_rev starts at -1 so the first _process after init always
## builds once (a fresh world starts at revision 0; -1 forces the diff).

@export var bridge_path: NodePath = "../CityBridge"
@export var terrain_material: Material

@onready var bridge: Node = get_node_or_null(bridge_path)
var last_rev := -1
var chunks: Dictionary = {} # Vector2i -> MeshInstance3D

func _process(_delta: float) -> void:
	if bridge == null:
		return
	var rev: int = bridge.get_terrain_revision()
	if rev == last_rev:
		return
	last_rev = rev
	_rebuild()

func _rebuild() -> void:
	for m in chunks.values():
		m.queue_free()
	chunks.clear()

	var count: Vector2i = bridge.get_terrain_chunk_count()
	if count.x <= 0 or count.y <= 0:
		return

	var total_tris := 0
	for cy in count.y:
		for cx in count.x:
			var data: Dictionary = bridge.get_terrain_chunk(cx, cy)
			if data.is_empty():
				continue
			var positions: PackedVector3Array = data.get("positions", PackedVector3Array())
			var indices: PackedInt32Array = data.get("indices", PackedInt32Array())
			if positions.is_empty() or indices.is_empty():
				continue

			var arrays := []
			arrays.resize(Mesh.ARRAY_MAX)
			arrays[Mesh.ARRAY_VERTEX] = positions
			arrays[Mesh.ARRAY_NORMAL] = data.get("normals", PackedVector3Array())
			arrays[Mesh.ARRAY_TEX_UV] = data.get("uvs", PackedVector2Array())
			arrays[Mesh.ARRAY_INDEX]  = indices

			var mesh := ArrayMesh.new()
			mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)

			var mi := MeshInstance3D.new()
			mi.mesh = mesh
			if terrain_material != null:
				mi.material_override = terrain_material
			add_child(mi)
			chunks[Vector2i(cx, cy)] = mi
			total_tris += int(indices.size() / 3.0)

	print("terrain rebuilt: %d chunks, %d tris" % [chunks.size(), total_tris])
