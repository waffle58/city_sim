extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/camera_test.tscn
## Zoom, orbit, pan and clearance over the Cape Flattery terrain.

const TestWorlds := preload("res://dev/test_worlds.gd")

var main: Node3D
var camera: Camera3D
var lowest := INF


func run() -> void:
	Session.save_path = fresh_world("cape")
	main = preload("res://app/main.tscn").instantiate()
	add_child(main)
	await main.world_ready
	camera = main.camera
	await _zoom_to_cursor()
	await _orbit()
	await _pan_rate()
	await _range()
	await _clearance()
	TestWorlds.remove(Session.save_path)


func _hold(code: Key, duration: float) -> void:
	for pressed in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.pressed = pressed
		Input.parse_input_event(event)
		if pressed:
			await frames(2)
			await seconds(duration)


func _zoom_to_cursor() -> void:
	camera.jump_to(Vector2(6000, -2000), 1500.0)
	await frames(3)
	var cursor := Vector2(1300, 640)
	await move_mouse(cursor)
	var point: Vector3 = camera.pick_ground(cursor)
	for step in 6:
		await mouse_button(MOUSE_BUTTON_WHEEL_UP, true, cursor)
	await seconds(1.2)
	var drift := camera.unproject_position(point).distance_to(cursor)
	check(camera.distance < 560.0, "wheel zooms in: %.0f m" % camera.distance)
	check(drift < 12.0, "the point under the cursor stays there: %.1f px" % drift)
	for step in 6:
		await mouse_button(MOUSE_BUTTON_WHEEL_DOWN, true, cursor)
	await seconds(1.2)
	check(absf(camera.distance - 1500.0) < 10.0, "wheel zooms back out: %.0f m" % camera.distance)


func _orbit() -> void:
	for button: MouseButton in [MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE]:
		var yaw: float = camera.yaw
		await drag(Vector2(960, 400), Vector2(1160, 460), button)
		await seconds(0.6)
		check(absf(wrapf(camera.yaw - yaw, -PI, PI) + 0.9) < 0.05, "drag orbits: %.2f rad" % (camera.yaw - yaw))
	var focus: Vector3 = camera.focus
	check(camera.unproject_position(focus).distance_to(get_viewport().get_visible_rect().size * 0.5) < 3.0, "the focus stays centred")
	var before: float = camera.yaw
	await _hold(KEY_Q, 0.5)
	await seconds(0.5)
	check(absf(wrapf(camera.yaw - before, -PI, PI) - 0.8) < 0.12, "Q turns the view: %.2f rad" % (camera.yaw - before))


## The same key press must cover the same ground at any frame rate.
func _pan_rate() -> void:
	var covered := []
	for rate in [30, 0]:
		Engine.max_fps = rate
		camera.jump_to(Vector2(6000, -2000), 1500.0)
		await frames(2)
		await _hold(KEY_D, 1.0)
		await seconds(0.8)
		covered.append(camera.focus.x - 6000.0)
	Engine.max_fps = 0
	check(absf(covered[0] / covered[1] - 1.0) < 0.06, "pan is frame-rate independent: %.0f and %.0f m" % covered)


func _range() -> void:
	camera.jump_to(Vector2(6000, -2000), 1500.0)
	camera.jump_to(Vector2.INF, 1500.0)
	camera.jump_to(Vector2(NAN, 0), NAN)
	await frames(2)
	check(camera.global_position.is_finite() and camera.focus.x == 6000.0, "a jump to nowhere is ignored")
	camera.jump_to(Vector2(6000, -2000), camera.MIN_DISTANCE)
	await frames(2)
	var low: float = camera.global_position.y - camera.surface_height(camera.global_position.x, camera.global_position.z)
	check(low > 3.0 and low < 14.0, "closest view is %.1f m up" % low)
	await shot("camera_close")
	camera.jump_to(Vector2(0, 0), camera.MAX_DISTANCE)
	await frames(2)
	check(camera.global_position.y - 500.0 > 11000.0, "farthest view is %.0f m up" % (camera.global_position.y - 500.0))
	await shot("camera_far")


func _clearance() -> void:
	# Low, level flight over ridges, the coast and Ozette Lake.
	for leg: Array in [[Vector2(1500, -8000), Vector2(5000, -3000)], [Vector2(-9000, -14000), Vector2(-4000, -12000)], [Vector2(-3000, 15000), Vector2(1500, 15500)]]:
		camera.jump_to(leg[0], 120.0)
		camera._target_pitch_offset = -60.0
		for step in 90:
			camera._target_focus = leg[0].lerp(leg[1], step / 90.0)
			camera._target_yaw += 0.04
			await get_tree().process_frame
			var eye: Vector3 = camera.global_position
			lowest = minf(lowest, eye.y - camera.surface_height(eye.x, eye.z))
	check(lowest >= camera.CLEARANCE - 0.05, "never closer than %.2f m to ground or water" % lowest)
