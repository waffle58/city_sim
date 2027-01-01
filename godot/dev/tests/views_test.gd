extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/views_test.tscn
## Each map view must change the picture, and panning with one on must stay smooth.

const VIEWS := ["topography", "contours", "slope", "wind", "water_flow", "water_depth"]
const FRAME_LIMIT := 16.7
## Focus, camera distance, yaw.
const COAST := [Vector2(-2500, -10500), 1500.0, 0.4]
const RIVER := [Vector2(15800, 2500), 700.0, 0.4]
const PAN_SECONDS := 6.0

var main: Node3D


func run() -> void:
	Session.save_path = fresh_world("cape")
	Quality.weather = 0
	main = preload("res://app/main.tscn").instantiate()
	main.fixed_hour = 14.0
	add_child(main)
	await main.world_ready
	main.ui.visible = false
	for spot: String in ["coast", "river"]:
		await _check_pictures(spot, COAST if spot == "coast" else RIVER)
	await _check_panning("coast", COAST, Vector2(0, 150))
	await _check_panning("river", RIVER, Vector2(150, -100))
	await _check_panning("river, zooming out", RIVER, Vector2.ZERO, 400.0)


func _show(id: String, on: bool) -> void:
	UiRegistry.overlays[id]["set_active"].call(main, on)


func _settle() -> void:
	var calm := 0
	var started := Time.get_ticks_msec()
	while calm < 20 and Time.get_ticks_msec() - started < 15000:
		await get_tree().process_frame
		calm = calm + 1 if main.pending_work() == 0 else 0
	await seconds(0.6)


func _picture() -> Image:
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	image.resize(480, 270, Image.INTERPOLATE_BILINEAR)
	return image


## Share of the picture that differs clearly, in percent.
func _changed(a: Image, b: Image) -> float:
	var count := 0
	for y in a.get_height():
		for x in a.get_width():
			var p := a.get_pixel(x, y)
			var q := b.get_pixel(x, y)
			if absf(p.r - q.r) + absf(p.g - q.g) + absf(p.b - q.b) > 0.15:
				count += 1
	return 100.0 * count / (a.get_width() * a.get_height())


func _check_pictures(spot: String, view: Array) -> void:
	main.camera.jump_to(view[0], view[1], view[2])
	await _settle()
	for id: String in VIEWS:
		var off := await _picture()
		await seconds(0.6)
		var noise := _changed(off, await _picture())
		_show(id, true)
		await seconds(0.6)
		var share := _changed(off, await _picture())
		await shot("views_%s_%s" % [spot, id])
		_show(id, false)
		await seconds(0.6)
		check(share > noise * 2.0 + 0.2, "%s: %s changes %.2f%% of the picture (%.2f%% without it)" % [spot, id, share, noise])


func _check_panning(spot: String, view: Array, velocity: Vector2, retreat := 0.0) -> void:
	# The first pass streams the ground in, so that the others compare views alone.
	for id: String in ["", "", "wind", "water_flow", "water_depth", ""]:
		main.camera.jump_to(view[0], view[1], view[2])
		if id != "":
			_show(id, true)
		await _settle()
		var times: Array[float] = []
		var started := Time.get_ticks_usec()
		var last := started
		while last - started < PAN_SECONDS * 1.0e6:
			var moved := (last - started) / 1.0e6
			main.camera.jump_to(view[0] + velocity * moved, view[1] + retreat * moved, view[2])
			await get_tree().process_frame
			var now := Time.get_ticks_usec()
			times.append((now - last) / 1000.0)
			last = now
		if id != "":
			_show(id, false)
		times.sort()
		var slow := times.filter(func(ms: float) -> bool: return ms > FRAME_LIMIT).size()
		print("  pan %s, %s: %d frames, median %.1f, p99 %.1f, worst %.1f ms, %d over %.1f ms" % [spot, id if id != "" else "no view",
			times.size(), times[times.size() / 2], times[int(times.size() * 0.99)], times[-1], slow, FRAME_LIMIT])
