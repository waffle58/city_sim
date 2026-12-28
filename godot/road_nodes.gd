extends Node3D

@export var bridge_path: NodePath = "../CityBridge"
@export var road_editor_path: NodePath = "../RoadEditor"
@export var select_editor_path: NodePath = "../SelectEditor"
@export var debug_paths_path: NodePath = "../DebugPaths"
@export var node_radius := 1.5

@onready var bridge: Node = get_node_or_null(bridge_path)
@onready var road_editor: Node = get_node_or_null(road_editor_path)
@onready var select_editor: Node = get_node_or_null(select_editor_path)
@onready var debug_paths: Node = get_node_or_null(debug_paths_path)
var last_rev := -1
var node_mi: MultiMeshInstance3D
var _last_node_buffer := PackedFloat32Array()

func _ready() -> void:
	node_mi = _make_mm(SphereMesh.new(), node_radius, Color(1.0, 0.9, 0.2))
	add_child(node_mi)
	node_mi.visible = false

func _make_mm(sphere: SphereMesh, radius: float, color: Color) -> MultiMeshInstance3D:
	var mi := MultiMeshInstance3D.new()
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	sphere.radius = radius
	sphere.height = radius * 2.0
	sphere.radial_segments = 24
	sphere.rings = 12
	mm.mesh = sphere
	mi.multimesh = mm
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.emission_enabled = true
	mat.emission = color
	mat.emission_energy_multiplier = 1.5
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mi.material_override = mat
	return mi

func _process(_delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/road_nodes._process")
	_process_profiled(_delta)
	PerformanceMonitor.end_scope("Godot/road_nodes._process", profile_started)

func _process_profiled(_delta: float) -> void:
	if bridge == null: return
	var editor_active: bool = (road_editor != null and road_editor.is_active) or (select_editor != null and select_editor.is_active)
	var debug_visible: bool = debug_paths != null and debug_paths.show_paths
	node_mi.visible = editor_active or debug_visible
	if not node_mi.visible: return
	var rev: int = bridge.get_roads_revision()
	if rev == last_rev: return
	last_rev = rev
	_rebuild()

func _rebuild() -> void:
	var buf: PackedFloat32Array = bridge.get_road_nodes_buffer()
	# Segment/profile edits also advance the road revision, but do not necessarily
	# move nodes. Avoid rebuilding the MultiMesh and re-querying terrain heights
	# unless the node buffer itself changed.
	if buf == _last_node_buffer:
		return
	_last_node_buffer = buf
	var count := int(buf.size() / 3.0)
	var mm := node_mi.multimesh
	mm.instance_count = count
	mm.visible_instance_count = count
	if count == 0:
		return
	var transforms := PackedFloat32Array()
	transforms.resize(count * 12)
	for i in count:
		var x := buf[i * 3 + 0]
		var z := buf[i * 3 + 1]
		var y: float = bridge.get_terrain_height(x, z) + 1.0
		transforms[i * 12 + 0] = 1.0
		transforms[i * 12 + 1] = 0.0
		transforms[i * 12 + 2] = 0.0
		transforms[i * 12 + 3] = x
		transforms[i * 12 + 4] = 0.0
		transforms[i * 12 + 5] = 1.0
		transforms[i * 12 + 6] = 0.0
		transforms[i * 12 + 7] = y
		transforms[i * 12 + 8] = 0.0
		transforms[i * 12 + 9] = 0.0
		transforms[i * 12 + 10] = 1.0
		transforms[i * 12 + 11] = z
	mm.buffer = transforms
