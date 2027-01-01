extends "res://dev/bench.gd"
## Pictures of the water looks that no benchmark view reaches, with their GPU
## time: under the surface, and a low sun with its shafts on and off.
## tools/dev.sh godot res://dev/tests/water_look.tscn


func _run() -> void:
	var world := _prepare_world()
	if world == "":
		return
	output = Session.absolute("res://../captures").path_join("water_look")
	DirAccess.make_dir_recursive_absolute(output)
	Quality.persistent = false
	Quality.use_preset(Quality.Preset.MEDIUM)
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	get_window().mode = Window.MODE_WINDOWED
	get_window().borderless = true
	get_window().size = Vector2i(1920, 1080)
	get_window().position = Vector2i.ZERO
	Session.save_path = world
	main = Main.instantiate()
	main.benchmark = true
	main.fixed_hour = 14.0
	add_child(main)
	camera = main.camera
	await main.world_opened
	stats = {"views": {}}
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	# Off Hobuck beach: under the surface, looking in to the shore.
	var under := {"at": [-2800, -10900], "above": -0.8, "look": [-2600, -10900], "look_above": 0.5, "fov": 70}
	_place(under)
	await main.world_ready
	await _visit("underwater", under)
	# A clear evening, looking at the low sun past the hills.
	Quality.weather = 1
	Quality.commit()
	var sky: Node = main.renderers["sky"]
	sky.set_time_of_day(17.4)
	var toward: Vector2 = Vector2(sky._to_sun.x, sky._to_sun.z).normalized() * 900.0
	print("sun ", sky._to_sun)
	var from := Vector2(-1700, -10900)
	var evening := {"at": [from.x, from.y], "above": 12, "look": [from.x + toward.x, from.y + toward.y], "look_above": 180, "fov": 70}
	await _visit("rays_on", evening)
	print("sun rays ", sky._rays.visible, " ", sky._ray_strength, " ", sky._to_sun, " draws", Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME))
	Quality.god_rays = false
	await _visit("rays_off", evening)
	get_tree().quit()
