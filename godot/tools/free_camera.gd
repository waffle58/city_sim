extends Node
## Flies the city camera freely for photo mode: drag to look, right-drag to move,
## scroll to go forward. It may go under water, but not under the ground.

## A click on the view that was not a drag.
signal clicked

const ABOVE_GROUND := 0.3
const LOOK_RADIANS_PER_PIXEL := 0.0035
const DRAG_THRESHOLD := 4.0

## Metres per scroll step and per second of held movement.
var speed := 20.0

var _camera: Camera3D
var _bridge: Node
var _button := MOUSE_BUTTON_NONE
var _travel := 0.0


func setup(camera: Camera3D, bridge: Node) -> void:
	_camera = camera
	_bridge = bridge


func move(offset: Vector3) -> void:
	var at := _camera.global_position + offset
	at.y = maxf(at.y, _bridge.get_terrain_height(at.x, at.z) + ABOVE_GROUND)
	_camera.global_position = at


func look(relative: Vector2) -> void:
	var turn := _camera.global_rotation
	turn.y -= relative.x * LOOK_RADIANS_PER_PIXEL
	turn.x = clampf(turn.x - relative.y * LOOK_RADIANS_PER_PIXEL, -1.55, 1.55)
	turn.z = 0.0
	_camera.global_rotation = turn


func _process(delta: float) -> void:
	var keys := Vector3(
		_axis(KEY_A, KEY_D), _axis(KEY_Q, KEY_E), _axis(KEY_W, KEY_S))
	if keys != Vector3.ZERO:
		var flat := Basis(Vector3.UP, _camera.global_rotation.y)
		move(flat * keys.limit_length() * speed * 2.0 * delta)


func _axis(negative: Key, positive: Key) -> float:
	return float(Input.is_physical_key_pressed(positive)) - float(Input.is_physical_key_pressed(negative))


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		if event.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]:
			if event.pressed:
				var way := -1.0 if event.button_index == MOUSE_BUTTON_WHEEL_UP else 1.0
				move(_camera.global_basis.z * way * speed * 0.5)
		elif event.pressed:
			if _button == MOUSE_BUTTON_NONE:
				_button = event.button_index
				_travel = 0.0
		elif event.button_index == _button:
			if _travel < DRAG_THRESHOLD:
				clicked.emit()
			_button = MOUSE_BUTTON_NONE
	elif event is InputEventMouseMotion and _button != MOUSE_BUTTON_NONE:
		_travel += event.relative.length()
		if _button == MOUSE_BUTTON_LEFT:
			look(event.relative)
		else:
			var step: float = speed * 0.02
			move(_camera.global_basis.x * -event.relative.x * step + Vector3.UP * event.relative.y * step)
