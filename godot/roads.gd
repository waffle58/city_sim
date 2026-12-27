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
var mesh_instance: MeshInstance3D
var asphalt_material: Material
var concrete_material: Material
var marking_material: Material
var yellow_marking_material: Material
var sidewalk_cap_material: Material
var native_pbr_comparison_material: StandardMaterial3D

func _ready() -> void:
	mesh_instance = MeshInstance3D.new()
	add_child(mesh_instance)
	native_pbr_comparison_material = _make_native_pbr_comparison_material()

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

func _make_native_pbr_comparison_material() -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_PER_PIXEL
	material.albedo_color = Color(0.72, 0.72, 0.72, 1.0)
	material.roughness = 1.0
	material.metallic = 0.0
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	return material

func set_native_pbr_comparison(enabled: bool) -> void:
	if mesh_instance != null:
		mesh_instance.material_override = native_pbr_comparison_material if enabled else null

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

	# Tangent-space normal maps require a tangent basis derived from the exact
	# UVs and normals used by this surface. Never infer tangents from a different
	# projection than the shader samples.
	var surface_index := mesh.get_surface_count()
	var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
	var uvs: PackedVector2Array = arrays[Mesh.ARRAY_TEX_UV]
	if prefix != "sidewalk_cap" and normals.size() == positions.size() and uvs.size() == positions.size():
		var surface_tool := SurfaceTool.new()
		surface_tool.create_from_arrays(arrays, Mesh.PRIMITIVE_TRIANGLES)
		surface_tool.generate_tangents()
		surface_tool.commit(mesh)
	else:
		if prefix != "sidewalk_cap":
			push_warning("Road surface %s has mismatched normals/UVs; tangent generation skipped." % prefix)
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	mesh.surface_set_material(surface_index, material)

func _rebuild() -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/roads._rebuild")
	_rebuild_profiled()
	PerformanceMonitor.end_scope("Godot/roads._rebuild", profile_started)

func _rebuild_profiled() -> void:
	if bridge == null:
		return
	var started_usec := Time.get_ticks_usec()
	var bridge_started := PerformanceMonitor.begin_scope("GodotToRust/get_road_segments_buffer")
	var data: Dictionary = bridge.get_road_segments_buffer()
	PerformanceMonitor.end_scope("GodotToRust/get_road_segments_buffer", bridge_started)
	var fetched_usec := Time.get_ticks_usec()
	var mesh := ArrayMesh.new()
	_add_surface(mesh, data, "asphalt", asphalt_material)
	_add_surface(mesh, data, "concrete", concrete_material)
	_add_surface(mesh, data, "sidewalk", concrete_material)
	_add_surface(mesh, data, "sidewalk_cap", sidewalk_cap_material)
	_add_surface(mesh, data, "marking", marking_material)
	_add_surface(mesh, data, "yellow_marking", yellow_marking_material)
	var built_usec := Time.get_ticks_usec()
	mesh_instance.mesh = mesh if mesh.get_surface_count() > 0 else null
	var assigned_usec := Time.get_ticks_usec()
	var vertex_count := 0
	var index_count := 0
	for prefix in ["asphalt", "concrete", "sidewalk", "sidewalk_cap", "marking", "yellow_marking"]:
		vertex_count += (data.get(prefix + "_positions", PackedVector3Array()) as PackedVector3Array).size()
		index_count += (data.get(prefix + "_indices", PackedInt32Array()) as PackedInt32Array).size()
	var metrics := {
		"vertices": vertex_count,
		"triangles": int(index_count / 3),
		"bridge_fetch_ms": float(fetched_usec - started_usec) / 1000.0,
		"mesh_build_ms": float(built_usec - fetched_usec) / 1000.0,
		"mesh_assign_ms": float(assigned_usec - built_usec) / 1000.0,
		"total_ms": float(assigned_usec - started_usec) / 1000.0
	}
	PerformanceMonitor.record_event("road_mesh_rebuild", metrics)
