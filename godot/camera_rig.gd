extends Camera3D

## Perspective city-builder camera. FOV is vertical, in degrees.
@export_range(35.0, 75.0, 1.0) var city_fov := 55.0
@export var move_speed := 60.0
@export var fast_mult := 3.0
@export var yaw_speed := 1.5
@export var mouse_look_sensitivity := 0.0035
@export var pan_sensitivity := 0.0025
@export var zoom_fraction := 0.12
@export var min_height := 3.0
@export var max_height := 500.0
@export_range(5.0, 35.0, 1.0) var min_pitch_deg := 12.0
@export_range(65.0, 89.0, 1.0) var max_pitch_deg := 82.0

var _yaw := 0.0
var _pitch_deg := 52.0
var _drag_button := MOUSE_BUTTON_NONE
var _previous_mouse_mode := Input.MOUSE_MODE_VISIBLE

func _ready() -> void:
	fov = city_fov
	_yaw = rotation.y
	_pitch_deg = clampf(rad_to_deg(-rotation.x), min_pitch_deg, max_pitch_deg)
	_apply_rotation()

func _process(delta: float) -> void:
	var move := Vector3.ZERO
	if Input.is_key_pressed(KEY_W): move.z -= 1.0
	if Input.is_key_pressed(KEY_S): move.z += 1.0
	if Input.is_key_pressed(KEY_A): move.x -= 1.0
	if Input.is_key_pressed(KEY_D): move.x += 1.0
	if move != Vector3.ZERO:
		var speed := move_speed * (fast_mult if Input.is_key_pressed(KEY_SHIFT) else 1.0)
		# Movement stays on the ground plane and follows the current camera yaw.
		global_position += Basis(Vector3.UP, _yaw) * move.normalized() * speed * delta

	var turn := 0.0
	if Input.is_key_pressed(KEY_Q): turn += 1.0
	if Input.is_key_pressed(KEY_E): turn -= 1.0
	if turn != 0.0:
		_yaw = wrapf(_yaw + turn * yaw_speed * delta, -PI, PI)
		_apply_rotation()

func _input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP and event.pressed:
			_dolly(1.0)
			get_viewport().set_input_as_handled()
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN and event.pressed:
			_dolly(-1.0)
			get_viewport().set_input_as_handled()
		elif event.button_index == MOUSE_BUTTON_RIGHT or event.button_index == MOUSE_BUTTON_MIDDLE:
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
	elif event is InputEventMouseMotion and _drag_button != MOUSE_BUTTON_NONE:
		if _drag_button == MOUSE_BUTTON_RIGHT:
			_yaw = wrapf(_yaw - event.relative.x * mouse_look_sensitivity, -PI, PI)
			_pitch_deg = clampf(
				_pitch_deg + event.relative.y * mouse_look_sensitivity *  rad_to_deg(1.0),
				min_pitch_deg,
				max_pitch_deg
			)
			_apply_rotation()
		elif _drag_button == MOUSE_BUTTON_MIDDLE:
			var basis := global_transform.basis
			var screen_right := Vector3(basis.x.x, 0.0, basis.x.z).normalized()
			var screen_up := Vector3(basis.y.x, 0.0, basis.y.z).normalized()
			var scale := maxf(global_position.y, 10.0) * pan_sensitivity
			global_position += (-screen_right * event.relative.x + screen_up * event.relative.y) * scale
		get_viewport().set_input_as_handled()

func _apply_rotation() -> void:
	rotation = Vector3(-deg_to_rad(_pitch_deg), _yaw, 0.0)

func _dolly(direction: float) -> void:
	var step := maxf(global_position.y * zoom_fraction, 2.0)
	var target := global_position - global_transform.basis.z * step * direction
	target.y = clampf(target.y, min_height, max_height)
	global_position = target

## World point under the screen position on the plane y = plane_y, or null.
## TODO: Replace with a terrain raycast once terrain has elevation.
func pick_ground(screen_pos: Vector2, plane_y := 0.0):
	var origin := project_ray_origin(screen_pos)
	var ray_dir := project_ray_normal(screen_pos)
	if absf(ray_dir.y) < 0.0001:
		return null
	var distance := (plane_y - origin.y) / ray_dir.y
	if distance < 0.0:
		return null
	return origin + ray_dir * distance
