extends "res://dev/bench.gd"
## Pictures of sunlight on open ground the map calls wooded, on a felled patch
## and inside a standing wood, each with the sun ahead, beside and behind.
## tools/dev.sh godot res://dev/wood_light.tscn -- --label=wood_light --time=16.5

const SUN_SIDE := {"ahead": 0.0, "side": 90.0, "behind": 180.0}


func _run() -> void:
	var world := _prepare_world()
	if world == "":
		return
	output = Session.absolute("res://../captures").path_join(options["label"].validate_filename())
	DirAccess.make_dir_recursive_absolute(output)
	Quality.persistent = false
	Quality.use_preset(Quality.Preset.MEDIUM)
	Quality.weather = 0
	Quality.commit()
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	get_window().mode = Window.MODE_WINDOWED
	get_window().borderless = true
	get_window().size = Vector2i(1280, 720)
	Session.save_path = world
	main = Main.instantiate()
	main.benchmark = true
	main.fixed_hour = options["time"].to_float()
	add_child(main)
	camera = main.camera
	await main.world_opened
	stats = {"views": {}}
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	var meadow := _open_spot()
	var wood := _wooded_spot()
	_place({"at": [wood.x, wood.y], "above": 4, "look": [wood.x + 9, wood.y], "look_above": 4})
	await main.world_ready
	var to_sun: Vector3 = main.renderers["sky"]._to_sun
	print("wood_light: sun height %.0f deg, meadow %s raster %.2f, wood %s raster %.2f" % [
		rad_to_deg(asin(to_sun.y)), meadow, _raster(meadow), wood, _raster(wood)])
	await _around("meadow", meadow, to_sun, 2.5)
	print("wood_light: crown cover %.2f meadow" % _cover(meadow))
	await _around("wood", wood, to_sun, 2.5)
	print("wood_light: crown cover %.2f standing" % _cover(wood))
	main.bridge.begin_tree_stroke()
	main.bridge.fell_trees(wood, wood, 90.0)
	main.bridge.finish_tree_stroke()
	await _around("felled", wood, to_sun, 2.5)
	print("wood_light: crown cover felled %.2f, 90 m off %.2f, 250 m off %.2f" % [_cover(wood), _cover(wood + Vector2(90, 0)), _cover(wood + Vector2(250, 0))])
	get_tree().quit()


func _around(place: String, at: Vector2, to_sun: Vector3, above: float) -> void:
	for side: String in SUN_SIDE:
		var toward := Vector2(to_sun.x, to_sun.z).normalized().rotated(deg_to_rad(SUN_SIDE[side])) * 60.0
		await _visit(place + "_" + side, {"at": [at.x, at.y], "above": above,
			"look": [at.x + toward.x, at.y + toward.y], "look_above": above + 3.0, "fov": 70})


## Tree cover of the map file, 0..1.
func _raster(at: Vector2) -> float:
	var mask: Dictionary = main.render.get_raster("MASK")
	var cell := Vector2i(((at - mask["origin"]) / mask["spacing"]).round())
	return mask["data"][(cell.y * int(mask["side"]) + cell.x) * 4] / 255.0


func _level(at: Vector2, steepest: float) -> bool:
	return main.bridge.get_terrain_slope_degrees(at.x, at.y) < steepest and main.bridge.get_water_flow(at.x, at.y).is_empty()


## The level treeless place with the most tree cover on the map.
func _open_spot() -> Vector2:
	var best := Vector2.INF
	var most := -1.0
	var mask: Dictionary = main.render.get_raster("MASK")
	var data: PackedByteArray = mask["data"]
	for x in range(2000, 12000, 60):
		for z in range(-2000, 9000, 60):
			var at := Vector2(x, z)
			var cell := Vector2i(((at - mask["origin"]) / mask["spacing"]).round())
			var cover := data[(cell.y * int(mask["side"]) + cell.x) * 4] / 255.0
			if cover > most and _level(at, 4.0) and main.render.find_tree(at.x, at.y, 28.0).is_empty():
				most = cover
				best = at
	return best


func _wooded_spot() -> Vector2:
	for x in range(2000, 12000, 300):
		for z in range(-2000, 9000, 300):
			var good := true
			for off: Vector2 in [Vector2.ZERO, Vector2(70, 0), Vector2(-70, 0), Vector2(0, 50), Vector2(0, -50)]:
				var at := Vector2(x, z) + off
				good = good and _level(at, 8.0) and not main.render.find_tree(at.x, at.y, 9.0).is_empty()
			if good:
				return Vector2(x, z)
	return Vector2.INF


func _cover(at: Vector2) -> float:
	return main.renderers["vegetation"].wood_at(at)
