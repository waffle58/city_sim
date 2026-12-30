extends Node3D

## Builds revision-aware spatial road mesh chunks with shared surface materials.
## Rust remains authoritative for road profiles, sampled geometry, terrain
## height, and lane allocation. Godot owns the visual material catalogue.

@export var bridge_path: NodePath = "../CityBridge"

@onready var bridge: Node = get_node_or_null(bridge_path)

const ASPHALT_MATERIAL_PATH := "res://assets/road/materials/asphalt/default/material.tres"
const CONCRETE_MATERIAL_PATH := "res://assets/road/materials/concrete/default/material.tres"
const MARKING_MATERIAL_PATH := "res://assets/road/materials/markings/default/material.tres"
const YELLOW_MARKING_MATERIAL_PATH := "res://assets/road/materials/markings/yellow/material.tres"
const TERRAIN_BLEND_MATERIAL_PATH := "res://assets/terrain/materials/default/material.tres"

# Bound main-thread mesh resource updates to avoid frame spikes.
const MAX_CHUNK_UPLOADS_PER_FRAME := 2

var last_rev := -1
var chunk_instances: Dictionary = {}
var pending_chunk_updates: Array[Dictionary] = []
var pending_chunk_removals: Array[Dictionary] = []
var pending_update_index := 0
var pending_removal_index := 0
var asphalt_material: Material
var concrete_material: Material
var marking_material: Material
var yellow_marking_material: Material
var sidewalk_cap_material: Material
var terrain_blend_material: Material

func _ready() -> void:

	asphalt_material = load(ASPHALT_MATERIAL_PATH) as Material
	concrete_material = load(CONCRETE_MATERIAL_PATH) as Material
	if asphalt_material == null:
		push_error("Road renderer could not load asphalt material: " + ASPHALT_MATERIAL_PATH)
		asphalt_material = _make_fallback_material(Color(0.105, 0.11, 0.12), 0.94)
	if concrete_material == null:
		push_error("Road renderer could not load concrete material: " + CONCRETE_MATERIAL_PATH)
		concrete_material = _make_fallback_material(Color(0.38, 0.39, 0.38), 0.88)

	sidewalk_cap_material = _make_fallback_material(Color(0.62, 0.61, 0.57), 0.92)
	terrain_blend_material = load(TERRAIN_BLEND_MATERIAL_PATH) as Material
	if terrain_blend_material == null:
		push_error("Road renderer could not load terrain blend material: " + TERRAIN_BLEND_MATERIAL_PATH)
		terrain_blend_material = _make_fallback_material(Color(0.27, 0.32, 0.22), 0.96)

	marking_material = load(MARKING_MATERIAL_PATH) as Material
	if marking_material == null:
		push_error("Road renderer could not load marking material: " + MARKING_MATERIAL_PATH)
		marking_material = _make_fallback_material(Color.WHITE, 0.84)
	yellow_marking_material = load(YELLOW_MARKING_MATERIAL_PATH) as Material
	if yellow_marking_material == null:
		push_error("Road renderer could not load yellow marking material: " + YELLOW_MARKING_MATERIAL_PATH)
		yellow_marking_material = _make_fallback_material(Color(1.0, 0.82, 0.12), 0.84)

func _make_fallback_material(color: Color, material_roughness: float) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = material_roughness
	material.shading_mode = BaseMaterial3D.SHADING_MODE_PER_PIXEL
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	return material

func _process(_delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/roads._process")
	_process_profiled(_delta)
	PerformanceMonitor.end_scope("Godot/roads._process", profile_started)

func _process_profiled(_delta: float) -> void:
	if bridge == null:
		return
	var rev: int = bridge.get_road_geometry_revision()
	if rev != last_rev:
		last_rev = rev
		pending_chunk_updates.clear()
		pending_chunk_removals.clear()
		pending_update_index = 0
		pending_removal_index = 0

	# Retry if the worker queue was full; the bridge deduplicates accepted revisions.
	bridge.request_road_mesh_buffer()
	var data: Dictionary = bridge.poll_road_mesh_buffer()
	if not data.is_empty() and int(data.get("revision", -1)) == rev:
		for chunk_data in data.get("chunks", []):
			chunk_data["revision"] = rev
			pending_chunk_updates.append(chunk_data)
		for removed_data in data.get("removed_chunks", []):
			removed_data["revision"] = rev
			pending_chunk_removals.append(removed_data)

	_process_pending_chunk_uploads(rev)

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

	# Tangents are generated alongside geometry on the Rust worker. Keep a
	# main-thread fallback only for unexpected legacy/malformed surface data.
	var surface_index := mesh.get_surface_count()
	var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
	var uvs: PackedVector2Array = arrays[Mesh.ARRAY_TEX_UV]
	var tangents: PackedFloat32Array = data.get(prefix + "_tangents", PackedFloat32Array())
	if prefix != "sidewalk_cap" and tangents.size() == positions.size() * 4:
		arrays[Mesh.ARRAY_TANGENT] = tangents
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	elif prefix != "sidewalk_cap" and normals.size() == positions.size() and uvs.size() == positions.size():
		var surface_tool := SurfaceTool.new()
		surface_tool.create_from_arrays(arrays, Mesh.PRIMITIVE_TRIANGLES)
		surface_tool.generate_tangents()
		surface_tool.commit(mesh)
	else:
		if prefix != "sidewalk_cap":
			push_warning("Road surface %s has mismatched normals/UVs; tangent generation skipped." % prefix)
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	mesh.surface_set_material(surface_index, material)

func _process_pending_chunk_uploads(revision: int) -> void:
	var started_usec := Time.get_ticks_usec()
	var processed := 0
	var vertex_count := 0
	var index_count := 0
	while processed < MAX_CHUNK_UPLOADS_PER_FRAME:
		if pending_update_index < pending_chunk_updates.size():
			var chunk_data: Dictionary = pending_chunk_updates[pending_update_index]
			pending_update_index += 1
			if int(chunk_data.get("revision", -1)) != revision:
				continue
			var chunk_key := Vector2i(int(chunk_data.get("chunk_x", 0)), int(chunk_data.get("chunk_z", 0)))
			var counts := _apply_chunk_mesh(chunk_key, chunk_data)
			vertex_count += counts.x
			index_count += counts.y
			bridge.acknowledge_road_mesh_chunk(revision, chunk_key.x, chunk_key.y, int(chunk_data.get("chunk_signature", 0)))
			processed += 1
		elif pending_removal_index < pending_chunk_removals.size():
			var removed_data: Dictionary = pending_chunk_removals[pending_removal_index]
			pending_removal_index += 1
			if int(removed_data.get("revision", -1)) != revision:
				continue
			var removed_key := Vector2i(int(removed_data.get("chunk_x", 0)), int(removed_data.get("chunk_z", 0)))
			_remove_chunk(removed_key)
			bridge.acknowledge_road_mesh_chunk_removed(revision, removed_key.x, removed_key.y)
			processed += 1
		else:
			break

	if pending_update_index >= pending_chunk_updates.size():
		pending_chunk_updates.clear()
		pending_update_index = 0
	if pending_removal_index >= pending_chunk_removals.size():
		pending_chunk_removals.clear()
		pending_removal_index = 0

	if processed > 0:
		PerformanceMonitor.record_event("road_mesh_chunk_upload", {
			"processed_chunks": processed,
			"vertices_uploaded": vertex_count,
			"triangles_uploaded": int(index_count / 3),
			"upload_ms": float(Time.get_ticks_usec() - started_usec) / 1000.0
		})

func _apply_chunk_mesh(chunk_key: Vector2i, data: Dictionary) -> Vector2i:
	var mesh := ArrayMesh.new()
	_add_surface(mesh, data, "asphalt", asphalt_material)
	_add_surface(mesh, data, "concrete", concrete_material)
	_add_surface(mesh, data, "sidewalk", concrete_material)
	_add_surface(mesh, data, "terrain_blend", terrain_blend_material)
	_add_surface(mesh, data, "sidewalk_cap", sidewalk_cap_material)
	_add_surface(mesh, data, "marking", marking_material)
	_add_surface(mesh, data, "yellow_marking", yellow_marking_material)

	var vertex_count := 0
	var index_count := 0
	for prefix in ["asphalt", "concrete", "sidewalk", "terrain_blend", "sidewalk_cap", "marking", "yellow_marking"]:
		vertex_count += (data.get(prefix + "_positions", PackedVector3Array()) as PackedVector3Array).size()
		index_count += (data.get(prefix + "_indices", PackedInt32Array()) as PackedInt32Array).size()

	if mesh.get_surface_count() == 0:
		_remove_chunk(chunk_key)
		return Vector2i(vertex_count, index_count)
	var instance: MeshInstance3D = chunk_instances.get(chunk_key)
	if instance == null:
		instance = MeshInstance3D.new()
		instance.name = "RoadChunk_%d_%d" % [chunk_key.x, chunk_key.y]
		add_child(instance)
		chunk_instances[chunk_key] = instance
	instance.mesh = mesh
	return Vector2i(vertex_count, index_count)

func _remove_chunk(chunk_key: Vector2i) -> void:
	var instance: MeshInstance3D = chunk_instances.get(chunk_key)
	if instance == null:
		return
	chunk_instances.erase(chunk_key)
	instance.queue_free()
