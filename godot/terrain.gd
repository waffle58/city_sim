extends Node3D

## Per-chunk terrain renderer. Rust owns height data and chunk revisions;
## Godot retains unchanged MeshInstances and only rebuilds dirty chunks.

@export var bridge_path: NodePath = "../CityBridge"
@export var terrain_material: Material
@export var lod2_distance: float = 120.0
@export var lod4_distance: float = 300.0

@onready var bridge: Node = get_node_or_null(bridge_path)
var last_rev := -1
var last_chunk_count := Vector2i(-1, -1)
var chunks: Dictionary = {} # Vector2i -> MeshInstance3D
var chunk_revisions: Dictionary = {} # Vector2i -> int

func _process(_delta: float) -> void:
	if bridge == null:
		return
	var rev: int = bridge.get_terrain_revision()
	var count: Vector2i = bridge.get_terrain_chunk_count()
	if rev == last_rev and count == last_chunk_count:
		return
	last_rev = rev
	last_chunk_count = count
	_rebuild_changed_chunks(count)

func _rebuild_changed_chunks(count: Vector2i) -> void:
	var started_usec := Time.get_ticks_usec()
	if count.x <= 0 or count.y <= 0:
		return

	var rebuilt := 0
	var triangles := 0
	for cy in range(count.y):
		for cx in range(count.x):
			var key := Vector2i(cx, cy)
			var revision: int = bridge.get_terrain_chunk_revision(cx, cy)
			if chunk_revisions.get(key, -1) == revision:
				continue

			var data: Dictionary = bridge.get_terrain_chunk(cx, cy)
			var positions: PackedVector3Array = data.get("positions", PackedVector3Array())
			var indices: PackedInt32Array = data.get("indices", PackedInt32Array())
			if positions.is_empty() or indices.is_empty():
				if chunks.has(key):
					chunks[key].queue_free()
					chunks.erase(key)
				chunk_revisions[key] = revision
				continue

			var arrays := []
			arrays.resize(Mesh.ARRAY_MAX)
			arrays[Mesh.ARRAY_VERTEX] = positions
			arrays[Mesh.ARRAY_NORMAL] = data.get("normals", PackedVector3Array())
			arrays[Mesh.ARRAY_TEX_UV] = data.get("uvs", PackedVector2Array())
			arrays[Mesh.ARRAY_INDEX] = indices

			var lods := {}
			var lod2: PackedInt32Array = data.get("lod2_indices", PackedInt32Array())
			var lod4: PackedInt32Array = data.get("lod4_indices", PackedInt32Array())
			if not lod2.is_empty() and lod2.size() < indices.size():
				lods[lod2_distance] = lod2
			if not lod4.is_empty() and lod4.size() < lod2.size():
				lods[lod4_distance] = lod4

			var mesh := ArrayMesh.new()
			mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], lods)

			var instance: MeshInstance3D = chunks.get(key)
			if instance == null:
				instance = MeshInstance3D.new()
				add_child(instance)
				chunks[key] = instance
			instance.mesh = mesh
			if terrain_material != null:
				instance.material_override = terrain_material

			chunk_revisions[key] = revision
			rebuilt += 1
			triangles += int(indices.size() / 3)

	var elapsed_ms := float(Time.get_ticks_usec() - started_usec) / 1000.0
	if rebuilt > 0:
		print("terrain dirty rebuild: %d chunks, %d base tris, %.2f ms" % [rebuilt, triangles, elapsed_ms])
