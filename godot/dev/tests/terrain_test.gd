extends "res://dev/bench.gd"
## Looks for cracks: the sky turns magenta, so any of it below a ground pixel is a hole.
## Also prints what the terrain and its shadows cost at 1080p.
## Checks every benchmark view at rest, then a low, fast flight while windows stream in.
## tools/dev.sh godot res://dev/tests/terrain_test.tscn

const SKY := Color(1.0, 0.0, 1.0)
const FLY_FRAMES := 240

var _sky_pixels := 0


func _run() -> void:
	var views: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://dev/views.json"))["views"]
	var world := _prepare_world()
	if world == "":
		return
	Quality.persistent = false
	Quality.use_preset(Quality.Preset.MEDIUM)
	Quality.change("antialiasing", Quality.AntiAliasing.OFF)
	get_window().size = Vector2i(1280, 720)
	Session.save_path = world
	main = Main.instantiate()
	main.benchmark = true
	main.fixed_hour = 14.0
	add_child(main)
	camera = main.camera
	await main.world_opened
	_place(views["coast_cliffs"])
	await main.world_ready
	for key: String in main.renderers:
		main.renderers[key].visible = key in ["terrain", "sky"]
	var environment := get_viewport().find_world_3d().environment
	environment.background_mode = Environment.BG_COLOR
	environment.background_color = SKY
	environment.fog_enabled = false
	environment.adjustment_enabled = false
	environment.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	environment.tonemap_exposure = 1.0
	# Light shafts are added over the whole picture and would tint the magenta.
	Quality.change("god_rays", false)

	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	get_window().size = Vector2i(1920, 1080)
	for view: String in ["coast_cliffs", "forest_mid", "ridge_oblique", "clearcut_mid"]:
		_place(views[view])
		await _settle()
		var spent := PackedFloat32Array()
		for shown: bool in [true, false]:
			main.renderers["terrain"].visible = shown
			await get_tree().create_timer(0.3).timeout
			var gpu := PackedFloat32Array()
			await _sample(1.5, PackedFloat32Array(), gpu, PackedFloat32Array(), Callable())
			spent.append(_spread(gpu)["mean"])
		main.renderers["terrain"].visible = true
		print("terrain_test: %s terrain %.2f ms" % [view, spent[0] - spent[1]])
	get_window().size = Vector2i(1280, 720)

	var total := 0
	for view: String in views:
		_place(views[view])
		await _settle()
		total += await _holes(view)
	var eye := Vector3(-3000, 0, -9000)
	for frame in FLY_FRAMES:
		eye += Vector3(7, 0, 7)
		eye.y = _ground(Vector2(eye.x, eye.z)) + 40.0
		_aim(eye, eye + Vector3(300, -40, 260))
		await get_tree().process_frame
		if frame % 12 == 0:
			total += await _holes("flight frame %d" % frame)
	if _sky_pixels == 0:
		print("terrain_test: FAILED, the sky never showed as magenta, so holes cannot be seen")
		total += 1
	print("terrain_test: ", "ok, no cracks" if total == 0 else "FAILED, %d hole pixels" % total)
	get_tree().quit(0 if total == 0 else 1)


func _holes(label: String) -> int:
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	image.convert(Image.FORMAT_RGB8)
	var data := image.get_data()
	var width := image.get_width()
	var count := 0
	for x in range(0, width, 2):
		var on_ground := false
		for y in image.get_height():
			var at := (y * width + x) * 3
			var is_sky := data[at] > 240 and data[at + 1] < 16 and data[at + 2] > 240
			if is_sky:
				_sky_pixels += 1
			if is_sky and on_ground:
				count += 1
			on_ground = on_ground or not is_sky
	if count > 0:
		print("terrain_test: %s has %d hole pixels" % [label, count])
		image.save_png(Session.absolute("res://../captures/tests/terrain_holes.png"))
	return count
