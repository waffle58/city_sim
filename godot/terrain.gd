extends Node3D

## Per-chunk terrain renderer. Rust owns height data and chunk revisions;
## Godot retains unchanged MeshInstances and only rebuilds dirty chunks.

@export var bridge_path: NodePath = "../CityBridge"
@export var terrain_material: Material
@export var lod2_distance: float = 120.0
@export var lod4_distance: float = 300.0

const MAX_TERRAIN_CHUNKS_PER_FRAME := 4
const BRUSH_MODE_RAISE := 0
const BRUSH_MODE_LOWER := 1
const BRUSH_MODE_SMOOTH := 2
const BRUSH_MODE_FLATTEN := 3

@onready var bridge: Node = get_node_or_null(bridge_path)
@onready var camera: Camera3D = get_viewport().get_camera_3d()
var last_rev := -1
var last_chunk_count := Vector2i(-1, -1)
var chunks: Dictionary = {} # Vector2i -> MeshInstance3D
var chunk_revisions: Dictionary = {} # Vector2i -> int
var queued_chunks: Array[Vector2i] = []
var queued_chunk_set: Dictionary = {}
var active_terrain_material: Material
var lighting_diagnostic_material: StandardMaterial3D
var lighting_diagnostic_enabled := false
var terrain_mode_active := false
var brush_mode := BRUSH_MODE_RAISE
var brush_radius_m := 12.0
var brush_strength := 1.0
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
	# SunField remains in the Rust/Godot source as a legacy experiment, but
	# production terrain uses the scene's standard PBR material and PSSM only.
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
	print("Terrain renderer using standard PBR material and PSSM shadows.")
func set_lighting_diagnostic(enabled: bool) -> void:
	lighting_diagnostic_enabled = enabled
	for instance: MeshInstance3D in chunks.values():
		instance.material_override = lighting_diagnostic_material if enabled else active_terrain_material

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
	brush_mode = clampi(mode, BRUSH_MODE_RAISE, BRUSH_MODE_FLATTEN)
	brush_radius_m = clampf(radius_m, 2.0, 256.0)
	brush_strength = clampf(strength, 0.05, 10.0)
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
	var mode_names := ["Raise", "Lower", "Smooth", "Flatten"]
	var mode_name: String = mode_names[brush_mode]
	var height: float = stroke_target_height_m
	if last_hit is Vector3:
		height = last_hit.y
	var slope := -1.0
	if last_hit is Vector3 and bridge != null:
		slope = bridge.get_terrain_slope_degrees(last_hit.x, last_hit.z)
	if brush_mode == BRUSH_MODE_FLATTEN:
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
	var distance := last_brush_position.distance_to(current_position)
	var sample_spacing := maxf(0.5, minf(2.0, brush_radius_m * 0.35))
	var sample_count := clampi(int(ceil(distance / sample_spacing)), 1, 16)
	var amount := brush_strength * delta / float(sample_count)
	for sample_index in range(1, sample_count + 1):
		var center := last_brush_position.lerp(current_position, float(sample_index) / sample_count)
		var changed: int = bridge.apply_terrain_brush(
			brush_stroke_id,
			center.x,
			center.y,
			brush_radius_m,
			amount,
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
	if bridge == null:
		return
	var rev: int = bridge.get_terrain_revision()
	var count: Vector2i = bridge.get_terrain_chunk_count()
	if rev != last_rev or count != last_chunk_count:
		last_rev = rev
		last_chunk_count = count
		_queue_changed_chunks(count)
	_update_brush_preview()
	if brush_active:
		if not Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT):
			_finish_brush_stroke()
		else:
			brush_elapsed += _delta
			if brush_elapsed >= BRUSH_DAB_INTERVAL:
				_apply_brush_dab(minf(brush_elapsed, 0.1))
				brush_elapsed = 0.0
	_rebuild_queued_chunks()

func _rebuild_changed_chunks(count: Vector2i) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/terrain._rebuild_changed_chunks")
	_rebuild_changed_chunks_profiled(count)
	PerformanceMonitor.end_scope("Godot/terrain._rebuild_changed_chunks", profile_started)

func _rebuild_changed_chunks_profiled(count: Vector2i) -> void:
	_queue_changed_chunks(count)
	_rebuild_queued_chunks()

func _queue_changed_chunks(count: Vector2i) -> void:
	if count.x <= 0 or count.y <= 0:
		return
	var dirty_indices: PackedInt32Array = bridge.get_dirty_terrain_chunks()
	for index in dirty_indices:
		var key := Vector2i(index % count.x, int(index / count.x))
		if not queued_chunk_set.has(key):
			queued_chunks.push_back(key)
			queued_chunk_set[key] = true

func _rebuild_queued_chunks() -> void:
	var started_usec := Time.get_ticks_usec()
	var rebuilt := 0
	var triangles := 0
	while rebuilt < MAX_TERRAIN_CHUNKS_PER_FRAME and not queued_chunks.is_empty():
		var key: Vector2i = queued_chunks.pop_front()
		queued_chunk_set.erase(key)
		var revision: int = bridge.get_terrain_chunk_revision(key.x, key.y)
		if chunk_revisions.get(key, -1) == revision:
			continue

		var bridge_started := PerformanceMonitor.begin_scope("GodotToRust/get_terrain_chunk")
		var data: Dictionary = bridge.get_terrain_chunk(key.x, key.y)
		PerformanceMonitor.end_scope("GodotToRust/get_terrain_chunk", bridge_started)
		var positions: PackedVector3Array = data.get("positions", PackedVector3Array())
		var indices: PackedInt32Array = data.get("indices", PackedInt32Array())
		var chunk_origin: Vector3 = data.get("chunk_origin", Vector3.ZERO)
		if positions.is_empty() or indices.is_empty():
			if chunks.has(key):
				chunks[key].queue_free()
				chunks.erase(key)
			chunk_revisions[key] = revision
			bridge.acknowledge_terrain_chunk(key.x, key.y, revision)
			continue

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
		instance.position = chunk_origin
		instance.material_override = lighting_diagnostic_material if lighting_diagnostic_enabled else active_terrain_material
		instance.set_surface_override_material(0, active_terrain_material)

		chunk_revisions[key] = revision
		bridge.acknowledge_terrain_chunk(key.x, key.y, revision)
		rebuilt += 1
		triangles += int(indices.size() / 3)

	if rebuilt > 0:
		var elapsed_ms := float(Time.get_ticks_usec() - started_usec) / 1000.0
		PerformanceMonitor.record_event("terrain_chunk_upload", {
			"processed_chunks": rebuilt,
			"triangles_uploaded": triangles,
			"upload_ms": elapsed_ms
		})
