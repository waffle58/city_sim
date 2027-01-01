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
## The new river, in the middle of its water.
var course: PackedVector3Array
## The same place before: trees in the way, and the colours of the ground.
var dry_trees := 0
var dry_look: PackedColorArray


func _ready() -> void:
	Quality.persistent = false
	get_window().size = Vector2i(1920, 1080)
	var path := Session.absolute("res://../target/test_worlds").path_join("river_test")
	TestWorlds.remove(path)
	DirAccess.make_dir_recursive_absolute(path.get_base_dir())
	var made: Dictionary = MapImporter.new().create_preset_world(path, Session.absolute(Session.PRESET_MAP), 40000.0)
	_check(made.get("error", "") == "", "world created")
	Session.save_path = path
	await _open_city()

	var tools: Node3D = main.tools
	tools.use("river")
	var tool: Node3D = tools.tools["river"]
	var panel := RiverOptions.new()
	panel.setup(tool)
	panel.free()

	# The gentlest way over dry land into the Hoko. One along the Hoko would only
	# widen it, and show nothing new.
	var route := PackedVector2Array()
	var gentlest := INF
	var slowest := 0.0
	for turn in 48:
		var out := Vector2.from_angle(TAU * turn / 48.0)
		for reach: float in [250.0, 400.0, 600.0, 800.0]:
			var tried := PackedVector2Array([HOKO + out * reach, HOKO + out.rotated(0.25) * reach * 0.5, HOKO])
			var began := Time.get_ticks_usec()
			var plan: Dictionary = bridge.preview_river(tried, 14.0, 2.0)
			slowest = maxf(slowest, (Time.get_ticks_usec() - began) / 1000.0)
			if plan["ok"] and plan["source"] == "" and plan["mouth"] == "river" and plan["length_m"] > reach * 0.7 \
					and plan["fall_m"] / plan["length_m"] < gentlest and _is_dry(plan["course"]):
				gentlest = plan["fall_m"] / plan["length_m"]
				route = tried
	print("river_test: slowest plan %.1f ms, route %s" % [slowest, route])
	_check(not route.is_empty(), "a river can join the Hoko")
	if route.is_empty():
		return _finish()

	tool.set_option("width", 14.0)
	tool.set_option("depth", 2.0)
	# A spot on the new river itself, well away from the Hoko.
	course = bridge.preview_river(route, 14.0, 2.0)["course"]
	var on_course := course[course.size() / 3]
	var middle := Vector2(on_course.x, on_course.z)
	_check(bridge.get_water_flow(middle.x, middle.y).is_empty(), "the spot is dry before")
	var ground: float = bridge.get_terrain_height(middle.x, middle.y)
	print("river_test: course %d points %s to %s, ground %.1f" % [course.size(), course[0], course[-1], ground])
	await _shoot("river_before")
	dry_trees = _trees_in_channel()
	_check(dry_trees > 0, "%d trees stand in its way" % dry_trees)
	dry_look = await _look(false)
	var click := InputEventMouseButton.new()
	for p in route:
		tool.press(Vector3(p.x, 0.0, p.y), click)
		tool.release()
	tool._plan()
	await _shoot("river_plan")
	var began := Time.get_ticks_usec()
	tool.press(Vector3(HOKO.x, 0.0, HOKO.y), click)
	print("river_test: dug in %.1f ms" % ((Time.get_ticks_usec() - began) / 1000.0))
	var id: int = bridge.get_river_at(middle.x, middle.y, 2.0)
	_check(id > 0, "the tool dug the river")
	_check(bridge.get_terrain_height(middle.x, middle.y) < ground - 1.0, "it has a bed")
	_check(bridge.get_water_flow(middle.x, middle.y).get("kind", "") == "river", "water runs in it")
	_check(main.render.get_player_rivers().size() > 0, "it is drawn")
	await _check_seen("made", true)
	await _shoot("river_close", 0.35)

	tools.undo()
	_check(bridge.get_river_at(middle.x, middle.y, 2.0) == -1, "undo takes it away")
	_check(absf(bridge.get_terrain_height(middle.x, middle.y) - ground) < 0.01, "undo restores the ground")
	await _check_seen("undone", false)
	tools.redo()
	_check(bridge.get_river_at(middle.x, middle.y, 2.0) == id, "redo brings it back")
	await _check_seen("redone", true)
	tool.set_option("removing", true)
	tool.press(Vector3(middle.x, 0.0, middle.y), click)
	_check(bridge.get_river_at(middle.x, middle.y, 2.0) == -1, "remove mode fills it in")
	await _check_seen("removed", false)
	tools.undo()
	_check(bridge.get_river_at(middle.x, middle.y, 2.0) == id, "undo of the removal")
	await _check_seen("unremoved", true)

	_check(bridge.save_world(), "saved")
	main.queue_free()
	await main.tree_exited
	await _open_city()
	_check(bridge.get_river_at(middle.x, middle.y, 2.0) == id, "still there after loading")
	await _check_seen("loaded", true)
	_check(bridge.remove_river(id) and main.render.get_player_rivers().is_empty(), "removed after loading")
	await _check_seen("loaded_removed", false)
	_finish()


func _open_city() -> void:
	main = Main.instantiate()
	add_child(main)
	await main.world_ready
	bridge = main.bridge
	main.camera.controlled = false
	# The sun must not move between two pictures.
	main.set_speed_step(0)
	main.clock_hours = main.START_HOUR
	# The real pointer must not disturb the tool.
	main.tools.set_process(false)


## The game must show what the queries report: the bed, the water in it and no
## trees when it is dug, the old ground and forest when it is not.
func _check_seen(title: String, is_dug: bool) -> void:
	await _shoot("river_" + title)
	var wet := await _look(true)
	var bed := await _look(false)
	var dug := _changed(dry_look, bed)
	var water := _changed(bed, wet)
	var trees := _trees_in_channel()
	print("river_test: %s: ground changed %.2f, water %.2f, trees %d" % [title, dug, water, trees])
	if is_dug:
		_check(dug > 0.7, title + ": the bed shows")
		_check(water > 0.5, title + ": the water shows")
		_check(trees == 0, title + ": the trees are gone")
	else:
		_check(dug < 0.3, title + ": the old ground shows")
		_check(water < 0.05, title + ": no water shows")
		_check(trees == dry_trees, title + ": the trees are back")


## Mean colours along the course on the screen, with or without the water drawn.
func _look(with_water: bool) -> PackedColorArray:
	main.renderers["water"].visible = with_water
	main.ui.visible = false
	for i in 3:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var picture := get_viewport().get_texture().get_image()
	main.renderers["water"].visible = true
	main.ui.visible = true
	var out := PackedColorArray()
	# Short of the end, where the Hoko's own water is.
	for i in range(0, int(course.size() * 0.85), 2):
		var at := Vector2i(main.camera.unproject_position(course[i]))
		var sum := Color(0, 0, 0)
		for x in range(-3, 4):
			for y in range(-3, 4):
				sum += picture.get_pixelv((at + Vector2i(x, y)).clamp(Vector2i.ZERO, picture.get_size() - Vector2i.ONE))
		out.append(sum / 49.0)
	return out


## No water under the course but at its mouth.
func _is_dry(line: PackedVector3Array) -> bool:
	for i in range(0, int(line.size() * 0.85), 3):
		if not bridge.get_water_flow(line[i].x, line[i].z).is_empty():
			return false
	return true


## Share of the spots whose colour differs.
static func _changed(a: PackedColorArray, b: PackedColorArray) -> float:
	var count := 0
	for i in a.size():
		count += 1 if absf(a[i].r - b[i].r) + absf(a[i].g - b[i].g) + absf(a[i].b - b[i].b) > 0.08 else 0
	return float(count) / a.size()


## Trees the game draws within 5 m of the middle of the course.
func _trees_in_channel() -> int:
	var count := 0
	for chunk: Dictionary in main.renderers["vegetation"]._chunks.values():
		for trees: PackedFloat32Array in chunk["species"]:
			for i in range(0, trees.size(), 16):
				var at := Vector2(trees[i + 3], trees[i + 11])
				for p in course:
					if absf(p.x - at.x) < 5.0 and at.distance_to(Vector2(p.x, p.z)) < 5.0:
						count += 1
						break
	return count


## Looks steeply down on the new river, all of it in the frame.
func _shoot(title: String, near := 1.0) -> Image:
	var camera: Camera3D = main.camera
	var first := course[0]
	var last := course[-1]
	var middle := course[course.size() / 2]
	var along := Vector3(last.x - first.x, 0.0, last.z - first.z)
	var back := Vector3(-along.z, 0.0, along.x).normalized()
	var reach := maxf(along.length(), 60.0) * 0.8 * near
	camera.look_at_from_position(middle + back * reach * 0.35 + Vector3.UP * reach, middle)
	camera.near = 1.0
	camera.far = 120000.0
	var calm := 0
	while calm < 20:
		await get_tree().process_frame
		calm = calm + 1 if main.pending_work() == 0 else 0
	await get_tree().create_timer(0.5).timeout
	await RenderingServer.frame_post_draw
	var picture := get_viewport().get_texture().get_image()
	var folder := Session.absolute("res://../captures/tests")
	DirAccess.make_dir_recursive_absolute(folder)
	picture.save_png(folder.path_join(title + ".png"))
	return picture


func _check(passed: bool, what: String) -> void:
	print("river_test: %s  %s" % ["ok  " if passed else "FAIL", what])
	failures += 0 if passed else 1


func _finish() -> void:
	print("river_test: %d failures" % failures)
	get_tree().quit(1 if failures > 0 else 0)
