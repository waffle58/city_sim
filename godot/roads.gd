extends Node3D

## Builds one batched road mesh with shared, reusable surface materials.
## Rust remains authoritative for road profiles, sampled geometry, terrain
## height, and lane allocation. Godot owns the visual material catalogue.

@export var bridge_path: NodePath = "../CityBridge"

@onready var bridge: Node = get_node_or_null(bridge_path)

const ASPHALT_MATERIAL_PATH := "res://assets/road/materials/asphalt/default/material.tres"
const CONCRETE_MATERIAL_PATH := "res://assets/road/materials/concrete/default/material.tres"
const MARKING_MATERIAL_PATH := "res://assets/road/materials/markings/default/material.tres"
const YELLOW_MARKING_MATERIAL_PATH := "res://assets/road/materials/markings/yellow/material.tres"

var last_rev := -1
var chunk_instances: Dictionary = {}
var asphalt_material: Material
var concrete_material: Material
var marking_material: Material
var yellow_marking_material: Material
var sidewalk_cap_material: Material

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
	# Retry if the worker queue was full; the bridge deduplicates accepted revisions.
	bridge.request_road_mesh_buffer()

	# Geometry generation runs on the Rust worker. Keep the last valid mesh
	# visible while a replacement is being prepared.
	var data: Dictionary = bridge.poll_road_mesh_buffer()
	if data.is_empty():
		return
	if int(data.get("revision", -1)) != bridge.get_road_geometry_revision():
		return
	_rebuild_profiled(data)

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

func _rebuild_profiled(data: Dictionary) -> void:
	var started_usec := Time.get_ticks_usec()
	var worker_ms: float = float(data.get("worker_ms", 0.0))
	var vertex_count := 0
	var index_count := 0
	var changed_count := 0
	var chunks: Array = data.get("chunks", [])
	for chunk_data in chunks:
		var chunk_key := Vector2i(int(chunk_data.get("chunk_x", 0)), int(chunk_data.get("chunk_z", 0)))
		var mesh := ArrayMesh.new()
		_add_surface(mesh, chunk_data, "asphalt", asphalt_material)
		_add_surface(mesh, chunk_data, "concrete", concrete_material)
		_add_surface(mesh, chunk_data, "sidewalk", concrete_material)
		_add_surface(mesh, chunk_data, "sidewalk_cap", sidewalk_cap_material)
		_add_surface(mesh, chunk_data, "marking", marking_material)
		_add_surface(mesh, chunk_data, "yellow_marking", yellow_marking_material)
		for prefix in ["asphalt", "concrete", "sidewalk", "sidewalk_cap", "marking", "yellow_marking"]:
			vertex_count += (chunk_data.get(prefix + "_positions", PackedVector3Array()) as PackedVector3Array).size()
			index_count += (chunk_data.get(prefix + "_indices", PackedInt32Array()) as PackedInt32Array).size()
		if mesh.get_surface_count() == 0:
			_remove_chunk(chunk_key)
			continue
		var instance: MeshInstance3D = chunk_instances.get(chunk_key)
		if instance == null:
			instance = MeshInstance3D.new()
			instance.name = "RoadChunk_%d_%d" % [chunk_key.x, chunk_key.y]
			add_child(instance)
			chunk_instances[chunk_key] = instance
		instance.mesh = mesh
		changed_count += 1

	var removed_chunks: Array = data.get("removed_chunks", [])
	for removed in removed_chunks:
		_remove_chunk(Vector2i(int(removed.get("chunk_x", 0)), int(removed.get("chunk_z", 0))))

	var assigned_usec := Time.get_ticks_usec()
	if changed_count == 0 and removed_chunks.is_empty():
		return
	var metrics := {
		"changed_chunks": changed_count,
		"removed_chunks": removed_chunks.size(),
		"vertices_uploaded": vertex_count,
		"triangles_uploaded": int(index_count / 3),
		"worker_generation_ms": worker_ms,
		"mesh_upload_ms": float(assigned_usec - started_usec) / 1000.0
	}
	PerformanceMonitor.record_event("road_mesh_chunk_update", metrics)

func _remove_chunk(chunk_key: Vector2i) -> void:
	var instance: MeshInstance3D = chunk_instances.get(chunk_key)
	if instance == null:
		return
	chunk_instances.erase(chunk_key)
	instance.queue_free()
