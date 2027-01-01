extends Node
## Draws, undoes, saves and removes rivers in a copy of the benchmark world,
## through the river tool. Pictures: captures/tests/river_*.png.

const Main := preload("res://app/main.tscn")
const Session := preload("res://app/session.gd")
const TestWorlds := preload("res://dev/test_worlds.gd")
const RiverOptions := preload("res://ui/river_options.gd")
## On the Hoko River, which the new river joins.
const HOKO := Vector2(15842, 2446)

var main: Node3D
var bridge: Node
var failures := 0


func _ready() -> void:
	Quality.persistent = false
	get_window().size = Vector2i(1920, 1080)
	var path := Session.absolute("res://../target/test_worlds").path_join("river_test")
	TestWorlds.remove(path)
	DirAccess.make_dir_recursive_absolute(path.get_base_dir())
	var made: Dictionary = MapImporter.new().create_preset_world(path, Session.absolute(Session.PRESET_MAP), 40000.0)
	_check(made.get("error", "") == "", "world created")
	Session.save_path = path
	main = Main.instantiate()
	add_child(main)
	await main.world_ready
	bridge = main.bridge
	main.camera.controlled = false
	# The real pointer must not disturb the tool.
	main.tools.set_process(false)

	var tools: Node3D = main.tools
	tools.use("river")
	var tool: Node3D = tools.tools["river"]
	var panel := RiverOptions.new()
	panel.setup(tool)
	panel.free()

	# The longest way into the Hoko that the ground allows, in any direction.
	var route := PackedVector2Array()
	var slowest := 0.0
	for turn in 24:
		var out := Vector2.from_angle(TAU * turn / 24.0)
		for reach: float in [300.0, 500.0, 800.0]:
			var tried := PackedVector2Array([HOKO + out * reach, HOKO + out.rotated(0.25) * reach * 0.5, HOKO])
			var began := Time.get_ticks_usec()
			var plan: Dictionary = bridge.preview_river(tried, 14.0, 2.0)
			slowest = maxf(slowest, (Time.get_ticks_usec() - began) / 1000.0)
			if plan["ok"] and plan["mouth"] == "river" and plan["cut_m"] < 9.0 and (route.is_empty() or reach > route[0].distance_to(HOKO) + 1.0):
				route = tried
	print("river_test: slowest plan %.1f ms, route %s" % [slowest, route])
	_check(not route.is_empty(), "a river can join the Hoko")
	if route.is_empty():
		return _finish()

	tool.set_option("width", 14.0)
	tool.set_option("depth", 2.0)
	# A spot on the new river itself, well away from the Hoko.
	var course: PackedVector3Array = bridge.preview_river(route, 14.0, 2.0)["course"]
	var on_course := course[course.size() / 3]
	var middle := Vector2(on_course.x, on_course.z)
	_check(bridge.get_water_flow(middle.x, middle.y).is_empty(), "the spot is dry before")
	var ground: float = bridge.get_terrain_height(middle.x, middle.y)
	await _shoot("river_before", route)
	var click := InputEventMouseButton.new()
	for p in route:
		tool.press(Vector3(p.x, 0.0, p.y), click)
		tool.release()
	tool._plan()
	await _shoot("river_plan", route)
	var began := Time.get_ticks_usec()
	tool.press(Vector3(HOKO.x, 0.0, HOKO.y), click)
	print("river_test: dug in %.1f ms" % ((Time.get_ticks_usec() - began) / 1000.0))
	var id: int = bridge.get_river_at(middle.x, middle.y, 2.0)
	_check(id > 0, "the tool dug the river")
	_check(bridge.get_terrain_height(middle.x, middle.y) < ground - 1.0, "it has a bed")
	_check(bridge.get_water_flow(middle.x, middle.y).get("kind", "") == "river", "water runs in it")
	_check(main.render.get_player_rivers().size() > 0, "it is drawn")
	await _shoot("river_made", route)
	await _shoot("river_close", route, 0.35)

	tools.undo()
	_check(bridge.get_river_at(middle.x, middle.y, 2.0) == -1, "undo takes it away")
	_check(absf(bridge.get_terrain_height(middle.x, middle.y) - ground) < 0.01, "undo restores the ground")
	tools.redo()
	_check(bridge.get_river_at(middle.x, middle.y, 2.0) == id, "redo brings it back")
	tool.set_option("removing", true)
	tool.press(Vector3(middle.x, 0.0, middle.y), click)
	_check(bridge.get_river_at(middle.x, middle.y, 2.0) == -1, "remove mode fills it in")
	tools.undo()
	_check(bridge.get_river_at(middle.x, middle.y, 2.0) == id, "undo of the removal")

	_check(bridge.save_world(), "saved")
	bridge.init_world(Session.save_path)
	_check(bridge.get_river_at(middle.x, middle.y, 2.0) == id, "still there after loading")
	_check(bridge.remove_river(id) and main.render.get_player_rivers().is_empty(), "removed after loading")
	_finish()


func _shoot(title: String, route: PackedVector2Array, near := 1.0) -> void:
	var camera: Camera3D = main.camera
	var middle := route[1]
	var side := (HOKO - route[0]).orthogonal().normalized()
	var reach := (HOKO - route[0]).length() * 0.75 * near
	var ground: float = bridge.get_terrain_height(middle.x, middle.y)
	var eye := middle + side * reach
	var high: float = maxf(bridge.get_terrain_height(eye.x, eye.y), ground) + reach * 0.55
	camera.look_at_from_position(Vector3(eye.x, high, eye.y), Vector3(middle.x, ground, middle.y))
	camera.near = 1.0
	camera.far = 120000.0
	var calm := 0
	while calm < 20:
		await get_tree().process_frame
		calm = calm + 1 if main.pending_work() == 0 else 0
	await get_tree().create_timer(0.5).timeout
	var folder := Session.absolute("res://../captures/tests")
	DirAccess.make_dir_recursive_absolute(folder)
	get_viewport().get_texture().get_image().save_png(folder.path_join(title + ".png"))


func _check(passed: bool, what: String) -> void:
	print("river_test: %s  %s" % ["ok  " if passed else "FAIL", what])
	failures += 0 if passed else 1


func _finish() -> void:
	print("river_test: %d failures" % failures)
	get_tree().quit(1 if failures > 0 else 0)
