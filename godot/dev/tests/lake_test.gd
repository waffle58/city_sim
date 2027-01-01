extends Node
## Makes, changes, saves and removes a lake in a copy of the benchmark world and
## takes pictures of it. Pictures: captures/tests/lake_*.png.

const Main := preload("res://app/main.tscn")
const Session := preload("res://app/session.gd")
const TestWorlds := preload("res://dev/test_worlds.gd")

var main: Node3D
var bridge: Node
var failures := 0


func _ready() -> void:
	Quality.persistent = false
	get_window().size = Vector2i(1920, 1080)
	var path := Session.absolute("res://../target/test_worlds").path_join("lake_test")
	TestWorlds.remove(path)
	DirAccess.make_dir_recursive_absolute(path.get_base_dir())
	var made: Dictionary = MapImporter.new().create_preset_world(path, Session.absolute(Session.PRESET_MAP), 40000.0)
	_check(made.get("error", "") == "", "world created")
	Session.save_path = path
	main = Main.instantiate()
	main.benchmark = true
	add_child(main)
	await main.world_ready
	bridge = main.bridge

	# A pit on level ground, away from water.
	var spot := _level_spot()
	var ground: float = bridge.get_terrain_height(spot.x, spot.y)
	_check(not bridge.probe_lake(0.0, -39000.0)["ok"], "no lake outside the city")
	bridge.begin_terrain_stroke(900)
	for i in 6:
		bridge.apply_terrain_brush_sweep(900, spot.x - 60, spot.y, spot.x + 60, spot.y + 40, 70.0, 1.5, 1, 0.0)
	bridge.finish_terrain_stroke(900)
	var began := Time.get_ticks_usec()
	var probe: Dictionary = bridge.probe_lake(spot.x, spot.y)
	print("lake_test: probe %.1f ms  %s" % [(Time.get_ticks_usec() - began) / 1000.0, probe])
	_check(probe["ok"], "the pit holds water")
	if not probe["ok"]:
		return _finish()
	var level: float = probe["max_y"] - 0.6
	began = Time.get_ticks_usec()
	var preview: Dictionary = bridge.preview_lake(spot.x, spot.y, level)
	print("lake_test: preview %.1f ms, %.0f m2, %.1f m deep" % [(Time.get_ticks_usec() - began) / 1000.0, preview["area_m2"], preview["depth_m"]])
	_check(preview["outline"].size() > 10, "the preview has an outline")
	var id: int = bridge.create_lake(spot.x, spot.y, level)
	_check(id > 0 and bridge.get_lake_at(spot.x, spot.y) == id, "created")
	_check(absf(bridge.get_lake_surface(spot.x, spot.y) - level) < 0.01, "surface at the chosen level")
	_check(bridge.get_water_flow(spot.x, spot.y).get("kind", "") == "player_lake", "flow query finds it")
	await _shoot("lake_made", spot, ground)

	# An outlet drains it; undo brings it back.
	bridge.begin_terrain_stroke(901)
	bridge.apply_terrain_brush_sweep(901, spot.x, spot.y, spot.x + 170, spot.y, 25.0, 3.0, 1, 0.0)
	bridge.finish_terrain_stroke(901)
	began = Time.get_ticks_usec()
	main.render.get_player_lakes_revision()
	print("lake_test: refill %.1f ms" % ((Time.get_ticks_usec() - began) / 1000.0))
	var lowered: float = bridge.get_lake_surface(spot.x, spot.y)
	print("lake_test: level %.2f, after digging %.2f" % [level, lowered])
	await _shoot("lake_dug", spot, ground)
	bridge.undo_terrain_stroke(901)
	main.render.get_player_lakes_revision()
	_check(absf(bridge.get_lake_surface(spot.x, spot.y) - level) < 0.01, "undo restores the level")

	_check(bridge.save_world(), "saved")
	bridge.init_world(path)
	_check(bridge.get_lake_at(spot.x, spot.y) == id, "still there after loading")
	_check(absf(bridge.get_lake_surface(spot.x, spot.y) - level) < 0.1, "same level after loading")
	_check(bridge.remove_lake(id) and bridge.get_lake_at(spot.x, spot.y) == -1, "removed")
	_check(main.render.get_player_lakes().is_empty(), "nothing left to draw")

	for place: Array in [["hoko", 15842.0, 2446.0, "river"], ["ozette", -600.0, 14200.0, "lake"], ["ocean", -12000.0, -15000.0, "sea"]]:
		var flow: Dictionary = bridge.get_water_flow(place[1], place[2])
		print("lake_test: flow at %s %s" % [place[0], flow])
		_check(flow.get("kind", "") == place[3], "flow at " + place[0])
	_finish()


func _level_spot() -> Vector2:
	var best := Vector2.ZERO
	var best_slope := INF
	for x in range(4000, 12000, 400):
		for z in range(-2000, 8000, 400):
			var worst := 0.0
			for step: Vector2 in [Vector2.ZERO, Vector2(120, 0), Vector2(-120, 0), Vector2(0, 120), Vector2(0, -120)]:
				if not bridge.get_water_flow(x + step.x, z + step.y).is_empty():
					worst = INF
				worst = maxf(worst, bridge.get_terrain_slope_degrees(x + step.x, z + step.y))
			if worst < best_slope:
				best_slope = worst
				best = Vector2(x, z)
	print("lake_test: spot %s, %.1f degrees" % [best, best_slope])
	return best


func _shoot(title: String, spot: Vector2, ground: float) -> void:
	var camera: Camera3D = main.camera
	camera.look_at_from_position(Vector3(spot.x - 130, ground + 75, spot.y + 190), Vector3(spot.x, ground - 4, spot.y))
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
	print("lake_test: %s  %s" % ["ok  " if passed else "FAIL", what])
	failures += 0 if passed else 1


func _finish() -> void:
	print("lake_test: %d failures" % failures)
	get_tree().quit(1 if failures > 0 else 0)
