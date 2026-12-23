extends Node3D

@export var bridge_path: NodePath = "../CityBridge"
@export var snap_nodes_enabled := true
@export var angle_snap_enabled := false
@export var angle_snap_step_deg := 15.0
@export var auto_intersect_enabled := true
@export var curve_snap_enabled := true
@export var tangent_snap_enabled := false

const NODE_SNAP_RADIUS := 8.0
const ROAD_SNAP_RADIUS := 5.0

@onready var bridge: Node = get_node_or_null(bridge_path)

var is_active: bool = false
var curve_kind := 0  # 0=straight, 1=cubic, 2=quadratic
var last_node := -1

var curve_state := 0
var curve_a := -1
var curve_b := -1
var curve_ctrl_a := Vector2.ZERO

var _cursor_marker: MeshInstance3D
var _preview_line: MeshInstance3D

func _ready() -> void:
	_cursor_marker = _make_sphere(Color(1.0, 1.0, 0.0), 1.2)
	_cursor_marker.visible = false
	add_child(_cursor_marker)
	_preview_line = MeshInstance3D.new()
	add_child(_preview_line)

func set_active(active: bool) -> void:
	if active == is_active: return
	is_active = active
	if not active:
		_reset_chain()
		if _cursor_marker: _cursor_marker.visible = false
		if _preview_line: _preview_line.mesh = null

func _make_sphere(color: Color, radius: float) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	sphere.radius = radius
	sphere.height = radius * 2.0
	sphere.radial_segments = 16
	sphere.rings = 8
	mi.mesh = sphere
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.emission_enabled = true
	mat.emission = color
	mat.emission_energy_multiplier = 3.0
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.no_depth_test = true
	mi.material_override = mat
	return mi

func _unhandled_input(event: InputEvent) -> void:
	if not is_active:
		return
	if event is InputEventKey and event.pressed:
		_handle_key(event)
		return
	if event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_LEFT or (event.button_index == MOUSE_BUTTON_RIGHT and event.shift_pressed):
			_handle_mouse(event)
			get_viewport().set_input_as_handled()
		elif event.button_index == MOUSE_BUTTON_RIGHT and not event.shift_pressed:
			_reset_chain()
			print("chain cancelled")
			get_viewport().set_input_as_handled()

