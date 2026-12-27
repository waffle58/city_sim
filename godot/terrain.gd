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
var active_terrain_material: Material
var lighting_diagnostic_material: StandardMaterial3D
var lighting_diagnostic_enabled := false

func _ready() -> void:
	lighting_diagnostic_material = StandardMaterial3D.new()
	lighting_diagnostic_material.shading_mode = BaseMaterial3D.SHADING_MODE_PER_PIXEL
	lighting_diagnostic_material.albedo_color = Color(0.72, 0.72, 0.72, 1.0)
	lighting_diagnostic_material.roughness = 1.0
	lighting_diagnostic_material.metallic = 0.0
	lighting_diagnostic_material.cull_mode = BaseMaterial3D.CULL_DISABLED
	active_terrain_material = terrain_material
	if active_terrain_material == null:
		var fallback := StandardMaterial3D.new()
		fallback.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		fallback.cull_mode = BaseMaterial3D.CULL_DISABLED
		fallback.albedo_color = Color(1.0, 0.0, 1.0, 1.0)
		active_terrain_material = fallback
		push_warning("Terrain material export is empty; using an unshaded magenta fallback.")
	else:
		print("Terrain renderer material: %s (%s)" % [
			active_terrain_material.resource_path,
			active_terrain_material.get_class()
		])

func get_debug_material() -> Material:
	return active_terrain_material

func set_lighting_diagnostic(enabled: bool) -> void:
	lighting_diagnostic_enabled = enabled
	for instance: MeshInstance3D in chunks.values():
		instance.material_override = lighting_diagnostic_material if enabled else active_terrain_material

func _process(_delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/terrain._process")
	_process_profiled(_delta)
	PerformanceMonitor.end_scope("Godot/terrain._process", profile_started)

func _process_profiled(_delta: float) -> void:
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
	var profile_started := PerformanceMonitor.begin_scope("Godot/terrain._rebuild_changed_chunks")
	_rebuild_changed_chunks_profiled(count)
	PerformanceMonitor.end_scope("Godot/terrain._rebuild_changed_chunks", profile_started)

func _rebuild_changed_chunks_profiled(count: Vector2i) -> void:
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

			var bridge_started := PerformanceMonitor.begin_scope("GodotToRust/get_terrain_chunk")
			var data: Dictionary = bridge.get_terrain_chunk(cx, cy)
			PerformanceMonitor.end_scope("GodotToRust/get_terrain_chunk", bridge_started)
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
			if mesh.get_surface_count() > 0:
				mesh.surface_set_material(0, active_terrain_material)

			var instance: MeshInstance3D = chunks.get(key)
			if instance == null:
				instance = MeshInstance3D.new()
				add_child(instance)
				chunks[key] = instance
			instance.mesh = mesh
			instance.material_override = lighting_diagnostic_material if lighting_diagnostic_enabled else active_terrain_material
			instance.set_surface_override_material(0, active_terrain_material)

			chunk_revisions[key] = revision
			rebuilt += 1
			triangles += int(indices.size() / 3)

	var elapsed_ms := float(Time.get_ticks_usec() - started_usec) / 1000.0
	if rebuilt > 0:
		print("terrain dirty rebuild: %d chunks, %d base tris, %.2f ms" % [rebuilt, triangles, elapsed_ms])
