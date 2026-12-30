extends Node3D

## Neon overlays for road traffic lanes (orange) and sidewalks (cyan).
## These show the technical pathing geometry — not decorative lane markings.
## Toggle visibility with P.

@export var bridge_path: NodePath = "../CityBridge"
@export var road_editor_path: NodePath = "../RoadEditor"
@export var show_paths := false
@export var show_contours := false
@export var contour_interval_m := 2.0

@onready var bridge: Node = get_node_or_null(bridge_path)
@onready var road_editor: Node = get_node_or_null(road_editor_path)

var lane_mi: MeshInstance3D
var sidewalk_mi: MeshInstance3D
var arrow_mi: MeshInstance3D
var contour_mi: MeshInstance3D
var last_rev := -1
var last_terrain_rev := -1
var contour_refresh_usec := 0
var contour_center := Vector2.INF

func _ready() -> void:
	lane_mi = _make_lines_node(Color(1.0, 0.55, 0.0))
	sidewalk_mi = _make_lines_node(Color(0.0, 1.0, 1.0))
	add_child(lane_mi)
	add_child(sidewalk_mi)
	arrow_mi = _make_lines_node(Color(0.92, 0.96, 1.0, 0.82))
	add_child(arrow_mi)
	var arrow_material := arrow_mi.material_override as StandardMaterial3D
	arrow_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	arrow_material.emission = Color(0.62, 0.72, 0.9)
	arrow_material.emission_energy_multiplier = 1.4
	contour_mi = _make_lines_node(Color(0.16, 0.2, 0.12, 0.78))
	var contour_material := contour_mi.material_override as StandardMaterial3D
	contour_material.emission_enabled = false
	contour_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	add_child(contour_mi)
	lane_mi.visible = show_paths
	sidewalk_mi.visible = show_paths
	arrow_mi.visible = show_paths
	contour_mi.visible = show_contours

func _make_lines_node(color: Color) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.emission_enabled = true
	mat.emission = color
	mat.emission_energy_multiplier = 6.0
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.no_depth_test = true
	mi.material_override = mat
	return mi

func _process(_delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/debug_paths._process")
	_process_profiled(_delta)
	PerformanceMonitor.end_scope("Godot/debug_paths._process", profile_started)

func _process_profiled(_delta: float) -> void:
	if bridge == null:
		return
	var editor_active: bool = road_editor != null and road_editor.is_active
	arrow_mi.visible = show_paths or editor_active
	lane_mi.visible = show_paths
	sidewalk_mi.visible = show_paths
	if show_paths or editor_active:
		var rev: int = bridge.get_roads_revision()
		if rev != last_rev:
			last_rev = rev
			_rebuild()
	if show_contours:
		var terrain_rev: int = bridge.get_terrain_revision()
		var now_usec := Time.get_ticks_usec()
		var camera := get_viewport().get_camera_3d()
		var focus: Vector3 = camera.focus_point() if camera != null else Vector3.ZERO
		# Contours only cover a window around the view, so follow the camera.
		var moved := Vector2(focus.x, focus.z).distance_to(contour_center) > 256.0
		if (terrain_rev != last_terrain_rev or moved) and now_usec - contour_refresh_usec >= 500_000:
			last_terrain_rev = terrain_rev
			contour_center = Vector2(focus.x, focus.z)
			contour_refresh_usec = now_usec
			_apply_lines(contour_mi, bridge.get_terrain_contour_lines(contour_interval_m, focus.x, focus.z))

func _rebuild() -> void:
	var data: Dictionary = bridge.get_debug_paths_buffer()
	_apply_lines(lane_mi, data.get("lane_lines", PackedVector3Array()))
	_apply_lines(sidewalk_mi, data.get("sidewalk_lines", PackedVector3Array()))
	_apply_lines(arrow_mi, data.get("one_way_arrows", PackedVector3Array()))

func _apply_lines(mi: MeshInstance3D, verts: PackedVector3Array) -> void:
	if verts.is_empty():
		mi.mesh = null
		return
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = verts
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_LINES, arrays)
	mi.mesh = mesh

func _input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_P:
			show_paths = not show_paths
			if show_paths:
				last_rev = -1
			lane_mi.visible = show_paths
			sidewalk_mi.visible = show_paths
			arrow_mi.visible = show_paths or (road_editor != null and road_editor.is_active)
			print("paths visible: ", show_paths)
		elif event.keycode == KEY_C and not event.alt_pressed:
			show_contours = not show_contours
			contour_mi.visible = show_contours
			if show_contours:
				last_terrain_rev = -1
			print("terrain contours visible: ", show_contours)
