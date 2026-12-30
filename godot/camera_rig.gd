extends Camera3D

## Perspective city-builder camera. FOV is vertical, in degrees.
@export_range(45.0, 70.0, 1.0) var city_fov := 60.0
@export var move_speed := 60.0
@export var fast_mult := 3.0
@export var yaw_speed := 1.5
@export var mouse_look_sensitivity := 0.0035
@export var pan_sensitivity := 0.0025
@export var zoom_fraction := 0.12
@export var min_distance := 12.0
@export var max_distance := 60000.0
@export var terrain_pick_max_distance := 200000.0
## Far enough to see the horizon scenery of a 300 km map.
@export var view_distance := 400000.0

@onready var city_bridge: Node = get_parent().get_node_or_null("CityBridge")
@export_range(0.0, 20.0, 1.0) var min_pitch_deg := 5.0
@export_range(65.0, 89.0, 1.0) var max_pitch_deg := 85.0

const RIGHT_DRAG_THRESHOLD := 6.0

var _yaw := 0.0
var _pitch_deg := 52.0
var _focus_point := Vector3.ZERO
var _distance := 0.0
var _drag_button := MOUSE_BUTTON_NONE
var _right_press_pending := false
var _right_press_position := Vector2.ZERO
var _previous_mouse_mode := Input.MOUSE_MODE_VISIBLE

func _ready() -> void:
	fov = city_fov
	far = view_distance
	# Derive the initial orbit from the camera's actual forward direction and
	# intersect that ray with the ground plane. This avoids sign mistakes when
	# converting between camera position and its orbit focus.
	var forward := -global_transform.basis.z.normalized()
	_yaw = atan2(-forward.x, -forward.z)
	_pitch_deg = clampf(rad_to_deg(asin(clampf(-forward.y, -1.0, 1.0))), min_pitch_deg, max_pitch_deg)
	var downward := maxf(-forward.y, sin(deg_to_rad(min_pitch_deg)))
	_distance = clampf(global_position.y / downward, min_distance, max_distance)
	_focus_point = global_position + forward * _distance
	_apply_camera_transform()
	# CityBridge readies after the camera, so wait for the world to exist.
	_lift_to_ground.call_deferred()

## The scene places the camera relative to y = 0; lift it onto the terrain.
func _lift_to_ground() -> void:
	if city_bridge == null:
		return
	_focus_point.y += float(city_bridge.get_terrain_height(_focus_point.x, _focus_point.z))
	_apply_camera_transform()

func _process(delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/camera_rig._process")
	_process_profiled(delta)
	PerformanceMonitor.end_scope("Godot/camera_rig._process", profile_started)

func _process_profiled(delta: float) -> void:
	var focus_owner := get_viewport().gui_get_focus_owner()
	if focus_owner is LineEdit or focus_owner is TextEdit:
		return
	var move := Vector3.ZERO
	if Input.is_key_pressed(KEY_W): move.z -= 1.0
	if Input.is_key_pressed(KEY_S): move.z += 1.0
	if Input.is_key_pressed(KEY_A): move.x -= 1.0
	if Input.is_key_pressed(KEY_D): move.x += 1.0
	if move != Vector3.ZERO:
		var speed := move_speed * (_distance / 100.0)
		if Input.is_key_pressed(KEY_SHIFT):
			speed *= fast_mult
		_pan(Basis(Vector3.UP, _yaw) * move.normalized() * speed * delta)

	# R/F raise or lower the orbit focus and camera together. This is separate
	# from mouse pitch, so the camera can gain altitude without changing aim.
	var vertical := 0.0
	if Input.is_key_pressed(KEY_R): vertical += 1.0
	if Input.is_key_pressed(KEY_F): vertical -= 1.0
	if vertical != 0.0:
		var lift_speed := move_speed * maxf(_distance / 100.0, 0.25)
		if Input.is_key_pressed(KEY_SHIFT):
			lift_speed *= fast_mult
		_focus_point.y += vertical * lift_speed * delta
		_apply_camera_transform()

	var turn := 0.0
	if Input.is_key_pressed(KEY_Q): turn += 1.0
	if Input.is_key_pressed(KEY_E): turn -= 1.0
	if turn != 0.0:
		_yaw = wrapf(_yaw + turn * yaw_speed * delta, -PI, PI)
		_apply_camera_transform()

func _input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP and event.pressed:
			_dolly(1.0)
			get_viewport().set_input_as_handled()
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN and event.pressed:
			_dolly(-1.0)
			get_viewport().set_input_as_handled()
		elif event.button_index == MOUSE_BUTTON_RIGHT:
			# Let a plain click reach editor tools. Only claim the gesture once
			# mouse movement proves that the user is rotating the camera.
			if event.shift_pressed:
				return
			if event.pressed:
				if _drag_button == MOUSE_BUTTON_NONE:
					_right_press_pending = true
					_right_press_position = event.position
			elif _drag_button == MOUSE_BUTTON_RIGHT:
				_drag_button = MOUSE_BUTTON_NONE
				Input.mouse_mode = _previous_mouse_mode
				get_viewport().set_input_as_handled()
			else:
				# No drag began: this was an editor right-click, not camera input.
				_right_press_pending = false
		elif event.button_index == MOUSE_BUTTON_MIDDLE:
			if event.pressed:
				if _drag_button == MOUSE_BUTTON_NONE:
					_drag_button = event.button_index
					_previous_mouse_mode = Input.mouse_mode
					Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
				get_viewport().set_input_as_handled()
			elif _drag_button == event.button_index:
				_drag_button = MOUSE_BUTTON_NONE
				Input.mouse_mode = _previous_mouse_mode
				get_viewport().set_input_as_handled()
	elif event is InputEventMouseMotion:
		if _right_press_pending and (event.button_mask & MOUSE_BUTTON_MASK_RIGHT) != 0:
			if event.position.distance_to(_right_press_position) >= RIGHT_DRAG_THRESHOLD:
				_right_press_pending = false
				_drag_button = MOUSE_BUTTON_RIGHT
				_previous_mouse_mode = Input.mouse_mode
				Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
		if _drag_button != MOUSE_BUTTON_NONE:
			if _drag_button == MOUSE_BUTTON_RIGHT:
				_yaw = wrapf(_yaw - event.relative.x * mouse_look_sensitivity, -PI, PI)
				_pitch_deg = clampf(
					_pitch_deg + rad_to_deg(event.relative.y * mouse_look_sensitivity),
					min_pitch_deg,
					max_pitch_deg
				)
				_apply_camera_transform()
			elif _drag_button == MOUSE_BUTTON_MIDDLE:
				var right := Vector3(cos(_yaw), 0.0, -sin(_yaw))
				var forward := Vector3(-sin(_yaw), 0.0, -cos(_yaw))
				var pan_scale := maxf(_distance, 10.0) * pan_sensitivity
				_pan((-right * event.relative.x + forward * event.relative.y) * pan_scale)
			get_viewport().set_input_as_handled()

## Move the focus horizontally, keeping its height above the ground.
func _pan(offset: Vector3) -> void:
	var before := _ground_height(_focus_point)
	_focus_point += offset
	_focus_point.y += _ground_height(_focus_point) - before
	_apply_camera_transform()

func _ground_height(point: Vector3) -> float:
	if city_bridge == null:
		return 0.0
	return float(city_bridge.get_terrain_height(point.x, point.z))

## Distance from the camera to the point it orbits.
func orbit_distance() -> float:
	return _distance

func focus_point() -> Vector3:
	return _focus_point

func _apply_camera_transform() -> void:
	rotation = Vector3(-deg_to_rad(_pitch_deg), _yaw, 0.0)
	# The camera sits behind its focus along local +Z (the camera's backward
	# axis). Subtracting this vector put the camera below the map.
	global_position = _focus_point + global_transform.basis.z * _distance
	global_position.y = maxf(global_position.y, _ground_height(global_position) + 2.0)
	# A larger near plane when zoomed out keeps distant depth precise.
	near = clampf(_distance * 0.002, 0.1, 40.0)

func _dolly(direction: float) -> void:
	var factor := 1.0 - zoom_fraction if direction > 0.0 else 1.0 + zoom_fraction
	_distance = clampf(_distance * factor, min_distance, max_distance)
	_apply_camera_transform()

## World point under the screen position on the rendered terrain surface,
## or null when the ray misses the terrain.
func pick_ground(screen_pos: Vector2):
	if city_bridge == null:
		return null
	var origin := project_ray_origin(screen_pos)
	var ray_dir := project_ray_normal(screen_pos)
	var hit: Dictionary = city_bridge.raycast_terrain(
		origin.x, origin.y, origin.z,
		ray_dir.x, ray_dir.y, ray_dir.z,
		terrain_pick_max_distance,
	)
	if hit.is_empty():
		return null
	return Vector3(hit["x"], hit["y"], hit["z"])
