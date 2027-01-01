extends Node
## Benchmark and screenshot run. See "Godot layout" in docs/ARCHITECTURE.md.
## User arguments: --label=name  --map=file.csmap  --views=a,b  --no-fly  --time=14.0  --seconds=3  --preset=low|medium|high  --weather=clear|broken|overcast

const Main := preload("res://app/main.tscn")
const Session := preload("res://app/session.gd")
const TestWorlds := preload("res://dev/test_worlds.gd")
const WORLD_PREFIX := "bench_cape_"
const SETTLE_TIMEOUT := 12.0
const FLY_SECONDS := 20.0
const FLY_WARM_UP := 5.0

var main: Node3D
var camera: Camera3D
var options := {"label": "bench", "views": "", "time": "14.0", "seconds": "3", "preset": "medium", "weather": "", "map": ""}
var fly := true
var output := ""
var stats := {}

var _frame_began := 0
## Main-thread time from the start of a frame's scripts to the start of drawing.
var _script_ms := 0.0


func _ready() -> void:
	for argument in OS.get_cmdline_user_args():
		var parts := argument.trim_prefix("--").split("=", true, 1)
		if argument == "--no-fly":
			fly = false
		elif parts.size() == 2 and options.has(parts[0]):
			options[parts[0]] = parts[1]
		else:
			return _fail("unknown argument " + argument)
	get_tree().process_frame.connect(func() -> void: _frame_began = Time.get_ticks_usec())
	RenderingServer.frame_pre_draw.connect(func() -> void:
		_script_ms = (Time.get_ticks_usec() - _frame_began) / 1000.0)
	_run()


func _fail(text: String) -> void:
	printerr("bench: ", text)
	get_tree().quit(1)


func _run() -> void:
	var data: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://dev/views.json"))
	var views: Dictionary = data["views"]
	var wanted := PackedStringArray(views.keys())
	if options["views"] != "":
		wanted = options["views"].split(",", false)
	for view in wanted:
		if not views.has(view):
			return _fail("no view named " + view)
	var world := _prepare_world()
	if world == "":
		return
	output = Session.absolute("res://../captures").path_join(options["label"].validate_filename())
	DirAccess.make_dir_recursive_absolute(output)

	Quality.persistent = false
	Quality.use_preset(["low", "medium", "high"].find(options["preset"].to_lower()) as Quality.Preset)
	if options["weather"] != "":
		Quality.weather = maxi(["clear", "broken", "overcast"].find(options["weather"]), 0)
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	get_window().mode = Window.MODE_WINDOWED
	get_window().borderless = true
	get_window().size = Vector2i(1920, 1080)
	get_window().position = Vector2i.ZERO

	Session.save_path = world
	var opened := Time.get_ticks_msec()
	main = Main.instantiate()
	main.benchmark = true
	main.fixed_hour = options["time"].to_float()
	add_child(main)
	camera = main.camera
	# Streaming then starts around the first view.
	await main.world_opened
	_place(views[wanted[0]])
	await main.world_ready
	stats = {
		"label": options["label"], "hour": options["time"].to_float(), "preset": options["preset"],
		"gpu": RenderingServer.get_video_adapter_name(), "load_s": (Time.get_ticks_msec() - opened) / 1000.0,
		"renderers": main.renderers.keys(), "size": [get_viewport().size.x, get_viewport().size.y], "views": {},
	}
	print("bench: open in %.1f s, renderers %s" % [stats["load_s"], stats["renderers"]])
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	for view in wanted:
		await _visit(view, views[view])
	if fly:
		await _fly(data["fly"])
	var file := FileAccess.open(output.path_join("stats.json"), FileAccess.WRITE)
	file.store_string(JSON.stringify(stats, "  "))
	file.close()
	print("bench: wrote ", output)
	get_tree().quit()


## Reuses the world made from the current preset file, and replaces older ones.
func _prepare_world() -> String:
	var root := Session.absolute("res://../target/test_worlds")
	DirAccess.make_dir_recursive_absolute(root)
	var preset: String = options["map"] if options["map"] != "" else Session.absolute(Session.PRESET_MAP)
	var size := FileAccess.get_size(preset)
	var name_now := "%s%d_%d" % [WORLD_PREFIX, FileAccess.get_modified_time(preset), size]
	var path := root.path_join(name_now)
	for folder in DirAccess.get_directories_at(root):
		if folder.begins_with(WORLD_PREFIX) and folder != name_now:
			TestWorlds.remove(root.path_join(folder))
	if FileAccess.file_exists(path.path_join("meta.json")):
		return path
	var result: Dictionary = MapImporter.new().create_preset_world(path, preset, 40000.0)
	if result.get("error", "") != "":
		_fail("could not create the world: " + result["error"])
		return ""
	print("bench: created ", path)
	return path


func _ground(at: Vector2) -> float:
	return camera.surface_height(at.x, at.y)


func _eye(stop: Dictionary) -> Vector3:
	return Vector3(stop["at"][0], _ground(Vector2(stop["at"][0], stop["at"][1])) + stop["above"], stop["at"][1])


func _target(stop: Dictionary) -> Vector3:
	return Vector3(stop["look"][0], _ground(Vector2(stop["look"][0], stop["look"][1])) + stop.get("look_above", 0.0), stop["look"][1])


func _place(stop: Dictionary) -> void:
	camera.fov = stop.get("fov", 50.0)
	_aim(_eye(stop), _target(stop))


func _aim(eye: Vector3, target: Vector3) -> void:
	camera.look_at_from_position(eye, target)
	camera.near = clampf((eye.y - _ground(Vector2(eye.x, eye.z))) * 0.02, 0.1, 40.0)
	camera.far = 120000.0


func _settle() -> Dictionary:
	var started := Time.get_ticks_msec()
	var calm := 0
	while calm < 20 and Time.get_ticks_msec() - started < SETTLE_TIMEOUT * 1000.0:
		await get_tree().process_frame
		calm = calm + 1 if main.pending_work() == 0 else 0
	# Temporal effects and shader compilation need a moment after streaming ends.
	await get_tree().create_timer(0.4).timeout
	return {"settle_s": (Time.get_ticks_msec() - started) / 1000.0, "settled": calm >= 20}


func _visit(view: String, stop: Dictionary) -> void:
	_place(stop)
	var settled := await _settle()
	var frames := PackedFloat32Array()
	var gpu := PackedFloat32Array()
	var cpu := PackedFloat32Array()
	await _sample(options["seconds"].to_float(), frames, gpu, cpu, Callable())
	var entry := _summary(frames, gpu, cpu)
	entry.merge(settled)
	stats["views"][view] = entry
	get_viewport().get_texture().get_image().save_png(output.path_join(view + ".png"))
	print("bench: %-18s %5.0f fps  gpu %5.2f ms  cpu %5.2f ms  p99 %5.1f ms  %5d draws  %5.2f Mtri  %4d MB%s" % [
		view, entry["fps"], entry["gpu_ms"]["mean"], entry["cpu_ms"]["mean"], entry["frame_ms"]["p99"],
		entry["draw_calls"], entry["primitives"] / 1.0e6, entry["vram_mb"], "" if settled["settled"] else "  NOT SETTLED"])


## Collects per-frame times. `each_frame` receives the elapsed seconds.
func _sample(seconds: float, frames: PackedFloat32Array, gpu: PackedFloat32Array, cpu: PackedFloat32Array, each_frame: Callable) -> void:
	var viewport := get_viewport().get_viewport_rid()
	var started := Time.get_ticks_usec()
	var last := started
	while last - started < seconds * 1.0e6:
		if each_frame.is_valid():
			each_frame.call((last - started) / 1.0e6)
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		frames.append((now - last) / 1000.0)
		gpu.append(RenderingServer.viewport_get_measured_render_time_gpu(viewport))
		cpu.append(RenderingServer.viewport_get_measured_render_time_cpu(viewport)
			+ RenderingServer.get_frame_setup_time_cpu() + _script_ms)
		last = now


func _summary(frames: PackedFloat32Array, gpu: PackedFloat32Array, cpu: PackedFloat32Array) -> Dictionary:
	return {
		"fps": 1000.0 / maxf(_spread(frames)["mean"], 0.001),
		"frame_ms": _spread(frames), "gpu_ms": _spread(gpu), "cpu_ms": _spread(cpu),
		"draw_calls": Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
		"primitives": Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME),
		"vram_mb": roundi(Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED) / 1048576.0),
	}


func _spread(values: PackedFloat32Array) -> Dictionary:
	var sorted := values.duplicate()
	sorted.sort()
	var total := 0.0
	for value in sorted:
		total += value
	var last := sorted.size() - 1
	return {
		"mean": total / maxi(sorted.size(), 1), "p95": sorted[int(last * 0.95)],
		"p99": sorted[int(last * 0.99)], "max": sorted[last],
	}


## Flies a smooth path and lists the slowest frames after the warm-up.
func _fly(stops: Array) -> void:
	_place(stops[0])
	await _settle()
	var eyes: Array[Vector3] = []
	var targets: Array[Vector3] = []
	for stop: Dictionary in stops:
		eyes.append(_eye(stop))
		targets.append(_target(stop))
	var frames := PackedFloat32Array()
	var gpu := PackedFloat32Array()
	var cpu := PackedFloat32Array()
	var moments := PackedFloat32Array()
	await _sample(FLY_SECONDS, frames, gpu, cpu, func(elapsed: float) -> void:
		moments.append(elapsed)
		var eye := _along(eyes, elapsed / FLY_SECONDS)
		eye.y = maxf(eye.y, _ground(Vector2(eye.x, eye.z)) + 60.0)
		_aim(eye, _along(targets, elapsed / FLY_SECONDS)))
	var order := range(frames.size())
	order = order.filter(func(index: int) -> bool: return moments[index] >= FLY_WARM_UP)
	order.sort_custom(func(a: int, b: int) -> bool: return frames[a] > frames[b])
	var worst := []
	for index: int in order.slice(0, 10):
		worst.append({"at_s": snappedf(moments[index], 0.01), "frame_ms": frames[index], "gpu_ms": gpu[index], "cpu_ms": cpu[index]})
	var entry := _summary(frames, gpu, cpu)
	entry["worst_frames"] = worst
	entry["frames_over_25_ms"] = order.filter(func(index: int) -> bool: return frames[index] > 25.0).size()
	stats["fly"] = entry
	print("bench: fly  %.0f fps  p99 %.1f ms  worst after warm-up %.1f ms at %.1f s  %d frames over 25 ms" % [
		entry["fps"], entry["frame_ms"]["p99"], worst[0]["frame_ms"], worst[0]["at_s"], entry["frames_over_25_ms"]])


func _along(points: Array[Vector3], fraction: float) -> Vector3:
	var at := clampf(fraction, 0.0, 1.0) * (points.size() - 1)
	var index := mini(int(at), points.size() - 2)
	return points[index].cubic_interpolate(points[index + 1], points[maxi(index - 1, 0)],
		points[mini(index + 2, points.size() - 1)], at - index)
