extends Camera3D

@export var pan_speed := 60.0
@export var fast_mult := 3.0
@export var rotate_speed := 1.5
@export var zoom_step := 8.0
@export var min_height := 10.0
@export var max_height := 300.0

func _process(delta: float) -> void:
	var dir := Vector3.ZERO
	if Input.is_key_pressed(KEY_W): dir.z -= 1.0
	if Input.is_key_pressed(KEY_S): dir.z += 1.0
	if Input.is_key_pressed(KEY_A): dir.x -= 1.0
	if Input.is_key_pressed(KEY_D): dir.x += 1.0
	if dir != Vector3.ZERO:
		var yaw_basis := Basis(Vector3.UP, rotation.y)
		var speed := pan_speed * (fast_mult if Input.is_key_pressed(KEY_SHIFT) else 1.0)
		global_position += yaw_basis * dir.normalized() * speed * delta

	var turn := 0.0
	if Input.is_key_pressed(KEY_Q): turn += 1.0
	if Input.is_key_pressed(KEY_E): turn -= 1.0
	if turn != 0.0:
		rotate_y(turn * rotate_speed * delta)

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed:
		var step := 0.0
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			step = zoom_step
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			step = -zoom_step
		if step != 0.0:
			var p := global_position - global_transform.basis.z * step
			p.y = clampf(p.y, min_height, max_height)
			global_position = p
		elif event.button_index == MOUSE_BUTTON_LEFT:
			var hit = pick_ground(event.position)
			if hit != null:
				# Sim coordinates are (x, y) = Godot (x, z).
				print("pick sim=(%.1f, %.1f)" % [hit.x, hit.z])

## World point under the screen position on the plane y = plane_y, or null.
## TODO REplace with a terrain raycast once terrain has elevation.
func pick_ground(screen_pos: Vector2, plane_y := 0.0):
	var origin := project_ray_origin(screen_pos)
	var dir := project_ray_normal(screen_pos)
	if absf(dir.y) < 0.0001:
		return null
	var t := (plane_y - origin.y) / dir.y
	if t < 0.0:
		return null
	return origin + dir * t
