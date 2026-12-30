extends Node3D

## Quadtree terrain renderer. Rust owns height data and picks tiles by camera
## distance; Godot keeps unchanged MeshInstances, builds a few tiles per frame,
## and keeps an old tile until its replacements are ready.

@export var bridge_path: NodePath = "../CityBridge"
@export var terrain_material: Material
## Godot picks a LOD once its height error (metres) covers under a pixel. These
## floors stop near-flat chunks from switching right in front of the camera.
@export var lod2_min_error: float = 0.25
@export var lod4_min_error: float = 0.6

const MAX_TILES_PER_FRAME := 48
const BUILD_BUDGET_USEC := 4000
const RESELECT_INTERVAL := 0.2
const MAX_TILE_LEVEL := 15
## Tiles at this level and coarser are too far away to cast shadows.
const NO_SHADOW_LEVEL := 3
const BRUSH_MODE_RAISE := 0
const BRUSH_MODE_LOWER := 1
const BRUSH_MODE_SMOOTH := 2
const BRUSH_MODE_FLATTEN := 3
const BRUSH_MODE_LEVEL := 4

@onready var bridge: Node = get_node_or_null(bridge_path)
@onready var camera: Camera3D = get_viewport().get_camera_3d()
var last_rev := -1
# Tiles are keyed Vector3i(level, x, z).
var tiles: Dictionary = {} # key -> MeshInstance3D
var desired: Dictionary = {} # key -> true
var missing: Dictionary = {} # desired tiles not built yet
var missing_above: Dictionary = {} # key -> missing tiles at or under it
var hidden: Dictionary = {} # built desired tiles waiting for old ones to go
var retiring: Dictionary = {} # built tiles no longer wanted, kept until replaced
var build_queue: Array[Vector3i] = []
var rebuild_queue: Dictionary = {} # key -> true, for tiles whose ground changed
var selected_at := Vector3.INF
var reselect_cooldown := 0.0
var selection_dirty := false
var active_terrain_material: Material
var lighting_diagnostic_material: StandardMaterial3D
var lighting_diagnostic_enabled := false
var terrain_mode_active := false
var brush_mode := BRUSH_MODE_RAISE
var brush_radius_m := 12.0
var brush_strength := 4.0
var brush_active := false
var brush_stroke_id := 0
var stroke_target_height_m := 0.0
var stroke_changed := false
var brush_elapsed := 0.0
var last_brush_position := Vector2.ZERO
var last_hit: Variant = null
var undo_strokes: Array[int] = []
var brush_ring: MeshInstance3D
var brush_label: Label3D

const BRUSH_DAB_INTERVAL := 0.05
const MAX_UNDO_STROKES := 64

func _ready() -> void:
	# SunField remains a legacy experiment; production terrain uses the scene's
	# slope-blended material and the active scene lighting.
	lighting_diagnostic_material = StandardMaterial3D.new()
	lighting_diagnostic_material.shading_mode = BaseMaterial3D.SHADING_MODE_PER_PIXEL
	lighting_diagnostic_material.albedo_color = Color(0.72, 0.72, 0.72, 1.0)
	lighting_diagnostic_material.roughness = 1.0
	lighting_diagnostic_material.metallic = 0.0
	lighting_diagnostic_material.cull_mode = BaseMaterial3D.CULL_DISABLED
	if terrain_material != null:
		active_terrain_material = terrain_material
	else:
		var fallback := StandardMaterial3D.new()
		fallback.albedo_color = Color(0.68, 0.75, 0.63, 1.0)
		fallback.roughness = 0.96
		fallback.metallic = 0.0
		fallback.cull_mode = BaseMaterial3D.CULL_DISABLED
		active_terrain_material = fallback
	_create_brush_preview()
	# CityBridge loads the world in a sibling's _ready.
	_create_water.call_deferred()
	print("Terrain renderer using the scene material with active scene lighting.")
func set_lighting_diagnostic(enabled: bool) -> void:
	lighting_diagnostic_enabled = enabled
	for instance: MeshInstance3D in tiles.values():
		instance.material_override = lighting_diagnostic_material if enabled else active_terrain_material

func _create_water() -> void:
	if bridge == null:
		return
	var level: float = bridge.get_terrain_water_level()
	var surface: PackedVector3Array = bridge.get_terrain_water_surface()
	var shaded := active_terrain_material as ShaderMaterial
	if shaded != null:
		var extent: Vector4 = bridge.get_terrain_world_extent()
		var imported: bool = extent != bridge.get_terrain_extent()
		shaded.set_shader_parameter("sea_level", level if level >= 0.0 else -100000.0)
		shaded.set_shader_parameter("forest_amount", 1.0 if imported else 0.0)
	var material := _water_material()
	if level >= 0.0:
		var extent: Vector4 = bridge.get_terrain_world_extent()
		var plane := PlaneMesh.new()
		plane.size = Vector2(extent.z - extent.x, extent.w - extent.y)
		_add_water("Sea", plane, material).position = Vector3(
			(extent.x + extent.z) * 0.5, level, (extent.y + extent.w) * 0.5)
	if not surface.is_empty():
		var normals := PackedVector3Array()
		normals.resize(surface.size())
		normals.fill(Vector3.UP)
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = surface
		arrays[Mesh.ARRAY_NORMAL] = normals
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		_add_water("LakesAndRivers", mesh, material)

func _water_material() -> StandardMaterial3D:
	var ripples := NoiseTexture2D.new()
	ripples.noise = FastNoiseLite.new()
	ripples.seamless = true
	ripples.as_normal_map = true
	ripples.bump_strength = 3.0
	var material := StandardMaterial3D.new()
	material.albedo_color = Color(0.07, 0.21, 0.30)
	material.roughness = 0.12
	material.metallic = 0.15
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	material.normal_enabled = true
	material.normal_texture = ripples
	material.normal_scale = 0.25
	material.uv1_triplanar = true
	material.uv1_world_triplanar = true
	material.uv1_scale = Vector3.ONE / 120.0
	return material

func _add_water(node_name: String, mesh: Mesh, material: Material) -> MeshInstance3D:
	var water := MeshInstance3D.new()
	water.name = node_name
	water.mesh = mesh
	water.material_override = material
	water.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(water)
	return water

func _create_brush_preview() -> void:
	var ring_mesh := TorusMesh.new()
	ring_mesh.inner_radius = brush_radius_m - 0.1
	ring_mesh.outer_radius = brush_radius_m
	ring_mesh.rings = 48
	ring_mesh.ring_segments = 8
	var ring_material := StandardMaterial3D.new()
	ring_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	ring_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	ring_material.albedo_color = Color(0.04, 0.18, 0.52, 0.9)
	brush_ring = MeshInstance3D.new()
	brush_ring.name = "TerrainBrushRadius"
	brush_ring.mesh = ring_mesh
	brush_ring.material_override = ring_material
	brush_ring.visible = false
	add_child(brush_ring)

	brush_label = Label3D.new()
	brush_label.name = "TerrainBrushReadout"
	brush_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	brush_label.font_size = 32
	brush_label.pixel_size = 0.02
	brush_label.outline_size = 6
	brush_label.modulate = Color(1.0, 1.0, 1.0, 1.0)
	brush_label.visible = false
	add_child(brush_label)

func set_active(active: bool) -> void:
	terrain_mode_active = active
	if not active:
		_finish_brush_stroke()
	brush_ring.visible = active and last_hit is Vector3
	brush_label.visible = active and last_hit is Vector3

func configure_brush(mode: int, radius_m: float, strength: float) -> void:
	brush_mode = clampi(mode, BRUSH_MODE_RAISE, BRUSH_MODE_LEVEL)
	brush_radius_m = clampf(radius_m, 2.0, 512.0)
	brush_strength = clampf(strength, 0.05, 50.0)
	var ring_mesh := brush_ring.mesh as TorusMesh
	ring_mesh.inner_radius = maxf(0.1, brush_radius_m - 0.1)
	ring_mesh.outer_radius = brush_radius_m
	_update_brush_label()

func undo_last_stroke() -> bool:
	if bridge == null or undo_strokes.is_empty():
		return false
	var stroke_id: int = undo_strokes.pop_back()
	if bridge.undo_terrain_stroke(stroke_id):
		return true
	undo_strokes.push_back(stroke_id)
	return false

func _unhandled_input(event: InputEvent) -> void:
	if not terrain_mode_active:
		return
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			_start_brush_stroke()
		else:
			_finish_brush_stroke()
		get_viewport().set_input_as_handled()
	elif event is InputEventKey and event.pressed and not event.echo:
		if (event.ctrl_pressed or event.meta_pressed) and event.keycode == KEY_Z:
			_finish_brush_stroke()
			undo_last_stroke()
			get_viewport().set_input_as_handled()

func _start_brush_stroke() -> void:
	if bridge == null or not last_hit is Vector3:
		return
	brush_stroke_id += 1
	if not bridge.begin_terrain_stroke(brush_stroke_id):
		return
	brush_active = true
	brush_elapsed = 0.0
	stroke_target_height_m = last_hit.y
	last_brush_position = Vector2(last_hit.x, last_hit.z)
	stroke_changed = false

func _finish_brush_stroke() -> void:
	if not brush_active:
		return
	bridge.finish_terrain_stroke(brush_stroke_id)
	brush_active = false
	if stroke_changed:
		undo_strokes.push_back(brush_stroke_id)
		while undo_strokes.size() > MAX_UNDO_STROKES:
			undo_strokes.pop_front()

func _update_brush_preview() -> void:
	if not terrain_mode_active or camera == null or bridge == null:
		last_hit = null
		brush_ring.visible = false
		brush_label.visible = false
		return
	last_hit = camera.pick_ground(get_viewport().get_mouse_position())
	if not last_hit is Vector3:
		brush_ring.visible = false
		brush_label.visible = false
		return
	brush_ring.visible = true
	brush_label.visible = true
	brush_ring.global_position = Vector3(last_hit.x, last_hit.y + 0.08, last_hit.z)
	brush_label.global_position = Vector3(last_hit.x, last_hit.y + 2.0, last_hit.z)
	_update_brush_label()

func _update_brush_label() -> void:
	if brush_label == null:
		return
	var mode_names := ["Raise", "Lower", "Smooth", "Flatten", "Level"]
	var mode_name: String = mode_names[brush_mode]
	var height: float = stroke_target_height_m
	if last_hit is Vector3:
		height = last_hit.y
	var slope := -1.0
	if last_hit is Vector3 and bridge != null:
		slope = bridge.get_terrain_slope_degrees(last_hit.x, last_hit.z)
	if brush_mode == BRUSH_MODE_FLATTEN or brush_mode == BRUSH_MODE_LEVEL:
		brush_label.text = "%s  •  radius %.1f m  •  target %.2f m  •  cursor %.2f m  •  slope %.1f°" % [
			mode_name, brush_radius_m, stroke_target_height_m if brush_active else height, height, slope
		]
	else:
		brush_label.text = "%s  •  radius %.1f m  •  elevation %.2f m  •  slope %.1f°" % [
			mode_name, brush_radius_m, height, slope
		]

func _apply_brush_dab(delta: float) -> void:
	if bridge == null or not last_hit is Vector3:
		return
	var current_position := Vector2(last_hit.x, last_hit.z)
	var changed: int = bridge.apply_terrain_brush_sweep(
		brush_stroke_id,
		last_brush_position.x,
		last_brush_position.y,
		current_position.x,
		current_position.y,
		brush_radius_m,
		brush_strength * delta,
		brush_mode,
		stroke_target_height_m,
	)
	if changed > 0:
		stroke_changed = true
	last_brush_position = current_position

func _process(_delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/terrain._process")
	_process_profiled(_delta)
	PerformanceMonitor.end_scope("Godot/terrain._process", profile_started)

func _process_profiled(_delta: float) -> void:
	if bridge == null or camera == null:
		return
	var rev: int = bridge.get_terrain_revision()
	if rev != last_rev:
		last_rev = rev
		_queue_dirty_tiles()
		selection_dirty = true
	_update_brush_preview()
	if brush_active:
		if not Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT):
			_finish_brush_stroke()
		else:
			brush_elapsed += _delta
			if brush_elapsed >= BRUSH_DAB_INTERVAL:
				_apply_brush_dab(minf(brush_elapsed, 0.1))
				brush_elapsed = 0.0
	reselect_cooldown -= _delta
	var eye := camera.global_position
	var step := maxf(16.0, camera.orbit_distance() * 0.08)
	if reselect_cooldown <= 0.0 and (selection_dirty or selected_at.distance_to(eye) > step):
		_reselect_tiles(eye)
	_build_queued_tiles()

func _queue_dirty_tiles() -> void:
	var count: Vector2i = bridge.get_terrain_chunk_count()
	if count.x <= 0:
		return
	var dirty_indices: PackedInt32Array = bridge.get_dirty_terrain_chunks()
	for index in dirty_indices:
		var cx := index % count.x
		var cz := index / count.x
		for level in range(MAX_TILE_LEVEL + 1):
			var key := Vector3i(level, cx >> level, cz >> level)
			if tiles.has(key):
				rebuild_queue[key] = true
		bridge.acknowledge_terrain_chunk(cx, cz, bridge.get_terrain_chunk_revision(cx, cz))

func _reselect_tiles(eye: Vector3) -> void:
	var started := PerformanceMonitor.begin_scope("GodotToRust/select_terrain_tiles")
	var picked: PackedInt32Array = bridge.select_terrain_tiles(eye)
	PerformanceMonitor.end_scope("GodotToRust/select_terrain_tiles", started)
	selected_at = eye
	selection_dirty = false
	reselect_cooldown = RESELECT_INTERVAL

	desired = {}
	missing = {}
	missing_above = {}
	hidden = {}
	var wanted: Array[Vector3i] = []
	# Rust orders tiles farthest first, so pop_back() builds the nearest first.
	for i in range(0, picked.size(), 3):
		var key := Vector3i(picked[i], picked[i + 1], picked[i + 2])
		desired[key] = true
		var instance: MeshInstance3D = tiles.get(key)
		if instance == null:
			missing[key] = true
			_count_missing(key, 1)
			wanted.append(key)
		elif not instance.visible:
			hidden[key] = true

	retiring = {}
	for key: Vector3i in tiles.keys():
		if desired.has(key):
			continue
		# A tile that never got shown covers nothing, so drop it straight away.
		if tiles[key].visible:
			retiring[key] = true
		else:
			_drop_tile(key)

	build_queue = wanted
	_swap_finished_tiles()

## The containing tile one level up.
func _parent(key: Vector3i) -> Vector3i:
	return Vector3i(key.x + 1, floori(key.y * 0.5), floori(key.z * 0.5))

func _count_missing(key: Vector3i, change: int) -> void:
	while key.x <= MAX_TILE_LEVEL:
		var count: int = missing_above.get(key, 0) + change
		if count > 0:
			missing_above[key] = count
		else:
			missing_above.erase(key)
		key = _parent(key)

## Whether the tile or a coarser one containing it is in the set.
func _is_under(key: Vector3i, keys: Dictionary) -> bool:
	while key.x <= MAX_TILE_LEVEL:
		if keys.has(key):
			return true
		key = _parent(key)
	return false

## Free retiring tiles whose area is fully built, then show what replaces them.
func _swap_finished_tiles() -> void:
	for key: Vector3i in retiring.keys():
		if not missing_above.has(key) and not _is_under(key, missing):
			retiring.erase(key)
			_drop_tile(key)
	var retiring_above := {}
	for key: Vector3i in retiring:
		while key.x <= MAX_TILE_LEVEL and not retiring_above.has(key):
			retiring_above[key] = true
			key = _parent(key)
	for key: Vector3i in hidden.keys():
		if not retiring_above.has(key) and not _is_under(key, retiring):
			tiles[key].visible = true
			hidden.erase(key)

func _drop_tile(key: Vector3i) -> void:
	tiles[key].queue_free()
	tiles.erase(key)
	rebuild_queue.erase(key)

func _build_queued_tiles() -> void:
	if rebuild_queue.is_empty() and build_queue.is_empty():
		return
	var started_usec := Time.get_ticks_usec()
	var built := 0
	var triangles := 0
	var added := false
	while built < MAX_TILES_PER_FRAME and (built == 0 or Time.get_ticks_usec() - started_usec < BUILD_BUDGET_USEC):
		var key: Vector3i
		if not rebuild_queue.is_empty():
			key = rebuild_queue.keys()[0]
			rebuild_queue.erase(key)
		elif not build_queue.is_empty():
			key = build_queue.pop_back()
			added = true
		else:
			break
		triangles += _build_tile(key)
		if missing.erase(key):
			_count_missing(key, -1)
			hidden[key] = true
		built += 1
	if added:
		_swap_finished_tiles()

	if built > 0:
		PerformanceMonitor.record_event("terrain_chunk_upload", {
			"processed_chunks": built,
			"triangles_uploaded": triangles,
			"upload_ms": float(Time.get_ticks_usec() - started_usec) / 1000.0
		})

## Create or refresh one tile's mesh, returning its triangle count.
func _build_tile(key: Vector3i) -> int:
	var bridge_started := PerformanceMonitor.begin_scope("GodotToRust/get_terrain_tile")
	var data: Dictionary = bridge.get_terrain_tile(key.x, key.y, key.z)
	PerformanceMonitor.end_scope("GodotToRust/get_terrain_tile", bridge_started)
	var positions: PackedVector3Array = data.get("positions", PackedVector3Array())
	var indices: PackedInt32Array = data.get("indices", PackedInt32Array())
	var chunk_origin: Vector3 = data.get("chunk_origin", Vector3.ZERO)

	var instance: MeshInstance3D = tiles.get(key)
	if instance == null:
		instance = MeshInstance3D.new()
		# New tiles stay hidden until _swap_finished_tiles clears their area.
		instance.visible = false
		if key.x >= NO_SHADOW_LEVEL:
			instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(instance)
		tiles[key] = instance
	if positions.is_empty() or indices.is_empty():
		instance.mesh = null
		return 0

	for position_index in range(positions.size()):
		positions[position_index] -= chunk_origin
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = positions
	arrays[Mesh.ARRAY_NORMAL] = data.get("normals", PackedVector3Array())
	arrays[Mesh.ARRAY_TEX_UV] = data.get("uvs", PackedVector2Array())
	arrays[Mesh.ARRAY_INDEX] = indices

	var lods := {}
	var lod2: PackedInt32Array = data.get("lod2_indices", PackedInt32Array())
	var lod4: PackedInt32Array = data.get("lod4_indices", PackedInt32Array())
	var lod2_key := maxf(data.get("lod2_error", 0.0), lod2_min_error)
	if not lod2.is_empty() and lod2.size() < indices.size():
		lods[lod2_key] = lod2
	if not lod4.is_empty() and lod4.size() < lod2.size():
		lods[maxf(data.get("lod4_error", 0.0), maxf(lod4_min_error, lod2_key * 2.0))] = lod4

	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], lods)
	if mesh.get_surface_count() > 0:
		mesh.surface_set_material(0, active_terrain_material)
	instance.mesh = mesh
	instance.position = chunk_origin
	instance.material_override = lighting_diagnostic_material if lighting_diagnostic_enabled else active_terrain_material
	return indices.size() / 3
