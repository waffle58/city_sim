extends "res://dev/bench.gd"
## The change from single trees to the forest skin, seen from several heights and hours.
## Each view is taken as played, with single trees all the way ("trees") and with the skin from 900 m ("skin"),
## so tools/seam_tone.py can compare both at the same distance. Distances per pixel go to <view>.dist.
## tools/dev.sh godot res://dev/seam.tscn -- --label=seam --views=ridge,over --preset=medium

const HOURS := [14.0, 17.2] # or --hours=14,18
const MODES := ["now", "trees", "skin"] # or --modes=now,trees
const PLACES := {
	"ridge": {"at": [300, -7400], "above": 420, "look": [3200, -4600], "look_above": 0, "fov": 50},
	"over": {"at": [13600, 1200], "above": 1000, "look": [13600, -1400], "look_above": 0, "fov": 50},
	"high": {"at": [13600, 600], "above": 1900, "look": [13600, -900], "look_above": 0, "fov": 50},
	"valley": {"at": [3600, 5600], "above": 150, "look": [1200, 3000], "look_above": 0, "fov": 50},
	# Trees are felled and planted here first, see _edit_woods().
	"edited": {"at": [13600, 1200], "above": 450, "look": [13600, -300], "look_above": 0, "fov": 50},
}
const GRID := Vector2i(192, 108)

var trees: Node3D


func _init() -> void:
	options.merge({"modes": "", "hours": "", "steps": ""})


func _run() -> void:
	var world := _prepare_world()
	if world == "":
		return
	output = Session.absolute("res://../captures").path_join(options["label"].validate_filename())
	DirAccess.make_dir_recursive_absolute(output)
	Quality.persistent = false
	Quality.use_preset(["low", "medium", "high"].find(options["preset"]) as Quality.Preset)
	if options["weather"] != "":
		Quality.weather = maxi(["clear", "broken", "overcast"].find(options["weather"]), 0)
	Quality.commit()
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	get_window().mode = Window.MODE_WINDOWED
	get_window().borderless = true
	get_window().size = Vector2i(1920, 1080)
	Session.save_path = world
	main = Main.instantiate()
	main.benchmark = true
	main.fixed_hour = HOURS[0]
	add_child(main)
	camera = main.camera
	await main.world_opened
	var wanted: PackedStringArray = PLACES.keys()
	if options["views"] != "":
		wanted = options["views"].split(",", false)
	_place(PLACES[wanted[0]])
	await main.world_ready
	stats = {"views": {}}
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	trees = main.renderers["vegetation"]
	var modes := MODES if options["modes"] == "" else Array(options["modes"].split(","))
	var hours := HOURS if options["hours"] == "" else Array(options["hours"].split(",")).map(func(hour: String) -> float: return hour.to_float())
	var usual: float = Quality.tree_distance
	if "edited" in wanted:
		_edit_woods()
	for view in wanted:
		_place(PLACES[view])
		_save_distances(view)
		for mode: String in modes:
			Quality.tree_distance = 1.6 if mode == "trees" else usual
			trees._apply_quality()
			await _settle()
			if mode == "trees":
				trees._far_material.set_shader_parameter("thin_out", Vector2(1.0e9, 1.1e9))
				for chunk: Dictionary in trees._chunks.values():
					if chunk["node"] != null:
						chunk["node"].multimesh.visible_instance_count = -1
			elif mode == "skin":
				trees._far_material.set_shader_parameter("fade_out_start", 700.0)
				trees._far_material.set_shader_parameter("fade_out_end", 900.0)
				trees._canopy.set_start(900.0)
			for hour: float in hours:
				main.fixed_hour = hour
				main._update_sky()
				await get_tree().create_timer(0.5).timeout
				await _visit("%s_%d_%s" % [view, hour, mode], PLACES[view])
				for step in options["steps"].to_int():
					await _step("%s_%d_%s_step%02d" % [view, hour, mode, step], PLACES[view], step)
				print("seam: sun height %.0f" % rad_to_deg(asin(main.renderers["sky"]._to_sun.y)))
	get_tree().quit()


## --steps=12: pictures while flying ahead by 10 m each, for popping and flicker.
func _step(title: String, place: Dictionary, step: int) -> void:
	_place(place)
	var ahead := -camera.global_basis.z
	camera.global_position += Vector3(ahead.x, 0.0, ahead.z).normalized() * 10.0 * step
	for frame in 6:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(output.path_join(title + ".png"))


## Clearings at 400, 800 and 1400 m in front of "edited", with new trees in half of the last two.
func _edit_woods() -> void:
	var at := Vector2(PLACES["edited"]["at"][0], PLACES["edited"]["at"][1])
	main.bridge.begin_tree_stroke()
	for away: float in [400.0, 800.0, 1400.0]:
		for side: float in [-0.12, 0.12]:
			var middle := at + Vector2(side * away, -away)
			main.bridge.fell_trees(middle, middle, 60.0)
			if side > 0.0 and away > 500.0:
				main.bridge.plant_trees(middle, middle, 60.0, 1.0, PackedFloat32Array([1, 1, 1, 0, 0]))
	main.bridge.finish_tree_stroke()
	print("seam: planted ", main.bridge.get_planted_tree_count())


## Metres from the camera to the ground, for a grid of pixels.
func _save_distances(view: String) -> void:
	var out := PackedFloat32Array()
	for y in GRID.y:
		for x in GRID.x:
			var pixel := (Vector2(x, y) + Vector2(0.5, 0.5)) / Vector2(GRID) * get_viewport().get_visible_rect().size
			var from := camera.project_ray_origin(pixel)
			var ray := camera.project_ray_normal(pixel)
			var far := 50.0
			while far < 9000.0:
				var at := from + ray * far
				var above := at.y - _ground(Vector2(at.x, at.z))
				if above < 3.0:
					break
				far += maxf(above * 0.5, 4.0)
			out.append(far)
	FileAccess.open(output.path_join(view + ".dist"), FileAccess.WRITE).store_buffer(out.to_byte_array())
