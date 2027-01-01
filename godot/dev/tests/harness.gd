extends Node
## Shared helpers for interface and tool tests: synthetic input, checks,
## screenshots and a throwaway world. Tests extend this and implement run().

const Session := preload("res://app/session.gd")

var failures := 0
var shots := ""


func _ready() -> void:
	Quality.persistent = false
	Quality.edge_scrolling = false
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	get_window().borderless = true
	set_window(Vector2i(1920, 1080))
	get_window().position = Vector2i.ZERO
	Session.saves_root = Session.absolute("res://../target/test_worlds")
	DirAccess.make_dir_recursive_absolute(Session.saves_root)
	shots = Session.absolute("res://../captures/tests")
	DirAccess.make_dir_recursive_absolute(shots)
	# The autoload and window settle during the first frames.
	await frames(3)
	await run()
	print("TEST %s: %s" % [name, "passed" if failures == 0 else "%d FAILED" % failures])
	get_tree().quit(mini(failures, 1))


func run() -> void:
	pass


func check(ok: bool, what: String) -> void:
	print(("  ok    " if ok else "  FAIL  ") + what)
	if not ok:
		failures += 1


func set_window(size: Vector2i) -> void:
	get_window().mode = Window.MODE_WINDOWED
	get_window().size = size


func frames(count: int) -> void:
	for index in count:
		await get_tree().process_frame


func seconds(duration: float) -> void:
	await get_tree().create_timer(duration).timeout


func shot(file: String) -> void:
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(shots.path_join(file + ".png"))


## A world no earlier run has touched.
func fresh_world(kind: String) -> String:
	var path := Session.saves_root.path_join("test_%s_%d" % [kind, Time.get_unix_time_from_system()])
	var importer := MapImporter.new()
	var result: Dictionary
	if kind == "cape":
		result = importer.create_preset_world(path, Session.absolute(Session.PRESET_MAP), 40000.0)
	else:
		result = importer.create_flat_world(path, 4000.0)
	check(result.get("error", "") == "", "create %s world" % kind)
	return path


## Synthetic events take window pixels; interface positions are in scaled units.
func _to_window(at: Vector2) -> Vector2:
	return get_viewport().get_screen_transform() * at


func move_mouse(at: Vector2, buttons := 0) -> void:
	var event := InputEventMouseMotion.new()
	event.position = _to_window(at)
	event.global_position = event.position
	event.relative = event.position - _to_window(_last_mouse)
	event.button_mask = buttons
	_last_mouse = at
	Input.parse_input_event(event)
	await frames(2)

var _last_mouse := Vector2.ZERO


func mouse_button(button: MouseButton, pressed: bool, at: Vector2, modifiers := {}) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = button
	event.pressed = pressed
	event.position = _to_window(at)
	event.global_position = event.position
	event.factor = 1.0
	for key: String in modifiers:
		event.set(key, modifiers[key])
	Input.parse_input_event(event)
	await frames(2)


func click(at: Vector2, button := MOUSE_BUTTON_LEFT, modifiers := {}) -> void:
	await move_mouse(at)
	await mouse_button(button, true, at, modifiers)
	await mouse_button(button, false, at, modifiers)


func drag(from: Vector2, to: Vector2, button := MOUSE_BUTTON_LEFT, steps := 12) -> void:
	await move_mouse(from)
	await mouse_button(button, true, from)
	for step in range(1, steps + 1):
		await move_mouse(from.lerp(to, float(step) / steps), 1 << (button - 1))
	await mouse_button(button, false, to)


func key(code: Key, ctrl := false) -> void:
	for pressed in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.pressed = pressed
		event.ctrl_pressed = ctrl
		Input.parse_input_event(event)
		await frames(2)


func type_text(text: String) -> void:
	for letter in text:
		for pressed in [true, false]:
			var event := InputEventKey.new()
			event.unicode = letter.unicode_at(0)
			event.keycode = OS.find_keycode_from_string(letter.to_upper())
			event.physical_keycode = event.keycode
			event.pressed = pressed
			Input.parse_input_event(event)
			await frames(1)


func center_of(control: Control) -> Vector2:
	return control.get_global_rect().get_center()
