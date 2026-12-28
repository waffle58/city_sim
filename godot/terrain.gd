extends Node3D

## Per-chunk terrain renderer. Rust owns height data and chunk revisions;
## Godot retains unchanged MeshInstances and only rebuilds dirty chunks.

@export var bridge_path: NodePath = "../CityBridge"
@export var terrain_material: Material
@export var lod2_distance: float = 120.0
@export var lod4_distance: float = 300.0
@export var sun_light_path: NodePath = "../DirectionalLight3D"
@export var sunfield_update_interval: float = 0.15

@onready var bridge: Node = get_node_or_null(bridge_path)
@onready var sun_light: DirectionalLight3D = get_node_or_null(sun_light_path) as DirectionalLight3D
var last_rev := -1
var last_chunk_count := Vector2i(-1, -1)
var chunks: Dictionary = {} # Vector2i -> MeshInstance3D
var chunk_revisions: Dictionary = {} # Vector2i -> int
var active_terrain_material: Material
var lighting_diagnostic_material: StandardMaterial3D
var lighting_diagnostic_enabled := false
var sunfield_material: ShaderMaterial
var sunfield_texture: ImageTexture
var sunfield_vector_instance: MeshInstance3D
var sunfield_vector_material: StandardMaterial3D
var sunfield_vector_mode := false
var sunfield_vector_status := "vectors waiting"
var sunfield_last_key := Vector4(INF, INF, INF, INF)
var sunfield_last_revision := -1
var sunfield_last_site_count := -1
var sunfield_last_caster_revision := -1
var sunfield_request_id := 0
var sunfield_in_flight := false
var sunfield_last_result_id := 0
var sunfield_elapsed := 0.0
var sunfield_enabled := true
var pssm_enabled := true
var sunfield_status := "waiting"

func _ready() -> void:
	lighting_diagnostic_material = StandardMaterial3D.new()
	lighting_diagnostic_material.shading_mode = BaseMaterial3D.SHADING_MODE_PER_PIXEL
	lighting_diagnostic_material.albedo_color = Color(0.72, 0.72, 0.72, 1.0)
	lighting_diagnostic_material.roughness = 1.0
	lighting_diagnostic_material.metallic = 0.0
	lighting_diagnostic_material.cull_mode = BaseMaterial3D.CULL_DISABLED
	var sunfield_shader := load("res://sunfield_terrain.gdshader") as Shader
	sunfield_material = ShaderMaterial.new()
	sunfield_material.shader = sunfield_shader
	var terrain_color := Color(0.68, 0.75, 0.63, 1.0)
	if terrain_material is StandardMaterial3D:
		terrain_color = (terrain_material as StandardMaterial3D).albedo_color
	sunfield_material.set_shader_parameter("terrain_albedo", terrain_color)
	sunfield_material.set_shader_parameter("sunfield_enabled", false)
	sunfield_material.set_shader_parameter("pssm_enabled", true)
	sunfield_material.set_shader_parameter("sunfield_vector_mode", false)
	sunfield_vector_material = StandardMaterial3D.new()
	sunfield_vector_material.albedo_color = Color(0.025, 0.035, 0.03, 0.82)
	sunfield_vector_material.roughness = 1.0
	sunfield_vector_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	sunfield_vector_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	sunfield_vector_material.cull_mode = BaseMaterial3D.CULL_DISABLED
	sunfield_vector_instance = MeshInstance3D.new()
	sunfield_vector_instance.name = "SunFieldVectorContours"
	sunfield_vector_instance.material_override = sunfield_vector_material
	sunfield_vector_instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	sunfield_vector_instance.visible = false
	add_child(sunfield_vector_instance)
	active_terrain_material = sunfield_material
	if sunfield_shader == null:
		push_error("SunField terrain shader could not be loaded.")
		var fallback := StandardMaterial3D.new()
		fallback.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		fallback.cull_mode = BaseMaterial3D.CULL_DISABLED
		fallback.albedo_color = Color(1.0, 0.0, 1.0, 1.0)
		active_terrain_material = fallback
		push_warning("Terrain material export is empty; using an unshaded magenta fallback.")
	else:
		print("Terrain renderer using hybrid SunField/PSSM shader.")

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
	_poll_sunfield_result()
	_update_sunfield(_delta)
	var rev: int = bridge.get_terrain_revision()
	var count: Vector2i = bridge.get_terrain_chunk_count()
	if rev == last_rev and count == last_chunk_count:
		return
	last_rev = rev
	last_chunk_count = count
	_rebuild_changed_chunks(count)

func set_sunfield_enabled(enabled: bool) -> void:
	sunfield_enabled = enabled
	if sunfield_material != null:
		sunfield_material.set_shader_parameter("sunfield_enabled", enabled and sunfield_texture != null)
	if sunfield_vector_instance != null:
		sunfield_vector_instance.visible = enabled and sunfield_vector_mode and sunfield_vector_instance.mesh != null
	if enabled:
		sunfield_last_key = Vector4(INF, INF, INF, INF)

func set_sunfield_vector_mode(enabled: bool) -> void:
	sunfield_vector_mode = enabled
	if sunfield_material != null:
		sunfield_material.set_shader_parameter("sunfield_vector_mode", enabled)
	if sunfield_vector_instance != null:
		sunfield_vector_instance.visible = enabled and sunfield_enabled and sunfield_vector_instance.mesh != null

func set_pssm_enabled(enabled: bool) -> void:
	pssm_enabled = enabled
	if sunfield_material != null:
		sunfield_material.set_shader_parameter("pssm_enabled", enabled)

func get_sunfield_status() -> String:
	return sunfield_status

func _update_sunfield(delta: float) -> void:
	if bridge == null or sun_light == null or sunfield_material == null or not sunfield_enabled:
		return
	sunfield_elapsed += delta
	if sunfield_elapsed < sunfield_update_interval or sunfield_in_flight:
		return
	var toward_sun := sun_light.global_transform.basis.z.normalized()
	var elevation := asin(clampf(toward_sun.y, 0.0, 1.0))
	if elevation <= 0.015 or Vector2(toward_sun.x, toward_sun.z).length_squared() < 0.0001:
		sunfield_material.set_shader_parameter("sunfield_enabled", false)
		if sunfield_vector_instance != null:
			sunfield_vector_instance.visible = false
		sunfield_last_key = Vector4(INF, INF, INF, INF)
		sunfield_status = "sun below horizon / near zenith"
		return
	var key := Vector4(toward_sun.x, toward_sun.z, elevation, 0.0)
	var terrain_revision: int = bridge.get_terrain_revision()
	var site_count: int = bridge.get_site_count()
	var caster_revision: int = bridge.get_sunfield_caster_revision() if bridge.has_method("get_sunfield_caster_revision") else 0
	var geometry_changed := terrain_revision != sunfield_last_revision or site_count != sunfield_last_site_count or caster_revision != sunfield_last_caster_revision
	if not geometry_changed and key.distance_squared_to(sunfield_last_key) < 0.0004:
		return
	sunfield_elapsed = 0.0
	sunfield_request_id += 1
	var accepted: bool = bridge.request_sun_field(sunfield_request_id, toward_sun.x, toward_sun.z, elevation)
	if not accepted:
		sunfield_status = "worker unavailable; retaining previous field"
		return
	sunfield_in_flight = true
	sunfield_last_key = key
	sunfield_last_revision = terrain_revision
	sunfield_last_site_count = site_count
	sunfield_last_caster_revision = caster_revision
	sunfield_status = "building · request %d" % sunfield_request_id

func _poll_sunfield_result() -> void:
	if bridge == null or sunfield_material == null:
		return
	var data: Dictionary = bridge.poll_sun_field()
	if data.is_empty():
		return
	var result_id := int(data.get("request_id", 0))
	sunfield_in_flight = false
	if result_id <= sunfield_last_result_id or result_id < sunfield_request_id:
		return
	sunfield_last_result_id = result_id
	var result_revision := int(data.get("terrain_revision", -1))
	var result_site_count := int(data.get("site_count", -1))
	var result_caster_revision := int(data.get("caster_revision", -1))
	var current_revision: int = bridge.get_terrain_revision()
	var current_site_count: int = bridge.get_site_count()
	var current_caster_revision: int = bridge.get_sunfield_caster_revision() if bridge.has_method("get_sunfield_caster_revision") else 0
	var current_sun := sun_light.global_transform.basis.z.normalized() if sun_light != null else Vector3.ZERO
	var current_elevation := asin(clampf(current_sun.y, 0.0, 1.0))
	var current_key := Vector4(current_sun.x, current_sun.z, current_elevation, 0.0)
	var geometry_stale := result_revision != current_revision or result_site_count != current_site_count or result_caster_revision != current_caster_revision
	var sun_stale := current_key.distance_squared_to(sunfield_last_key) >= 0.0004
	if geometry_stale or sun_stale:
		sunfield_status = "discarded stale result; waiting for latest snapshot"
		return
	var error_text := str(data.get("error", ""))
	if not error_text.is_empty():
		sunfield_status = "worker failed: " + error_text
		return
	var width := int(data.get("width", 0))
	var height := int(data.get("height", 0))
	var values: PackedFloat32Array = data.get("ceilings", PackedFloat32Array())
	if width <= 1 or height <= 1 or values.size() != width * height:
		sunfield_status = "invalid worker payload; retaining previous field"
		return
	var image := Image.create_from_data(width, height, false, Image.FORMAT_RF, values.to_byte_array())
	if image == null or image.is_empty():
		sunfield_status = "texture creation failed; retaining previous field"
		return
	# All Godot resource creation and GPU upload remains on the main thread.
	if sunfield_texture == null:
		sunfield_texture = ImageTexture.create_from_image(image)
	else:
		sunfield_texture.update(image)
	sunfield_material.set_shader_parameter("sunfield_texture", sunfield_texture)
	sunfield_material.set_shader_parameter("sunfield_origin", Vector2(float(data.origin_x), float(data.origin_z)))
	sunfield_material.set_shader_parameter("sunfield_dimensions", Vector2(width, height))
	sunfield_material.set_shader_parameter("sunfield_cell_size", float(data.cell_size))
	sunfield_material.set_shader_parameter("sunfield_enabled", sunfield_enabled)
	var contour_segments: PackedFloat32Array = data.get("contour_segments", PackedFloat32Array())
	_build_sunfield_vector_mesh(contour_segments)
	var shadowed_cells := int(data.get("shadowed_cells", 0))
	var max_shadow_depth := float(data.get("max_shadow_depth", 0.0))
	var shadow_percent := 100.0 * float(shadowed_cells) / float(width * height)
	sunfield_status = "active · %dx%d · %.1f%% shadowed · max %.2fm · %s · #%d" % [width, height, shadow_percent, max_shadow_depth, sunfield_vector_status, result_id]


func _build_sunfield_vector_mesh(segments: PackedFloat32Array) -> void:
	if sunfield_vector_instance == null:
		return

	# Each marching-squares edge becomes a ribbon. Round joins at unique
	# endpoints close the wedges left by independently-built segments.
	var vertices := PackedVector3Array()
	var normals := PackedVector3Array()
	var indices := PackedInt32Array()
	var endpoint_points: Dictionary = {}
	var segment_count := int(segments.size() / 4)
	if segments.size() % 4 != 0:
		segment_count = 0

	const HALF_WIDTH := 0.075
	const JOIN_STEPS := 8
	for i in range(segment_count):
		var offset := i * 4
		var a := Vector2(segments[offset], segments[offset + 1])
		var b := Vector2(segments[offset + 2], segments[offset + 3])
		var direction := b - a
		if direction.length_squared() < 0.000001:
			continue
		var side := Vector2(-direction.y, direction.x).normalized() * HALF_WIDTH
		var base := vertices.size()
		for point in [a + side, a - side, b - side, b + side]:
			var ground_y := float(bridge.get_terrain_height(point.x, point.y))
			vertices.append(Vector3(point.x, ground_y + 0.09, point.y))
			normals.append(Vector3.UP)
		indices.append_array(PackedInt32Array([base, base + 1, base + 2, base, base + 2, base + 3]))
		endpoint_points["%d:%d" % [roundi(a.x * 10000.0), roundi(a.y * 10000.0)]] = a
		endpoint_points["%d:%d" % [roundi(b.x * 10000.0), roundi(b.y * 10000.0)]] = b

	# Round caps and joins fill gaps between adjacent marching-squares edges.
	for endpoint in endpoint_points.values():
		var center: Vector2 = endpoint
		var center_y := float(bridge.get_terrain_height(center.x, center.y)) + 0.09
		var base := vertices.size()
		vertices.append(Vector3(center.x, center_y, center.y))
		normals.append(Vector3.UP)
		for step in range(JOIN_STEPS):
			var angle := TAU * float(step) / float(JOIN_STEPS)
			var point := center + Vector2(cos(angle), sin(angle)) * HALF_WIDTH
			var ground_y := float(bridge.get_terrain_height(point.x, point.y))
			vertices.append(Vector3(point.x, ground_y + 0.09, point.y))
			normals.append(Vector3.UP)
		for step in range(JOIN_STEPS):
			var next_step := (step + 1) % JOIN_STEPS
			indices.append_array(PackedInt32Array([base, base + 1 + step, base + 1 + next_step]))

	if indices.is_empty():
		sunfield_vector_instance.mesh = null
		sunfield_vector_instance.visible = false
		sunfield_vector_status = "no segments · %d supplied" % segment_count
		return

	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	sunfield_vector_instance.mesh = mesh
	sunfield_vector_instance.visible = sunfield_enabled and sunfield_vector_mode
	sunfield_vector_status = "%d contour segments · %d triangles · %d joins" % [segment_count, indices.size() / 3, endpoint_points.size()]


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
