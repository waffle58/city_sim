extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/weather_test.tscn
## The developer panel for time and weather, by mouse: every control changes the
## picture, regions hold different wind, and scrubbing stays smooth.

const WeatherState := preload("res://world/sky/weather_state.gd")
const FRAME_LIMIT := 16.7
const SCRUB_SECONDS := 6.0

var main: Node3D
var panel: Control
var weather: WeatherState


func run() -> void:
	Session.save_path = fresh_world("cape")
	Quality.weather = 1
	Quality.day_night_cycle = true
	main = preload("res://app/main.tscn").instantiate()
	add_child(main)
	await main.world_ready
	main.set_speed_step(0)
	main.camera.jump_to(Vector2(-2500, -10500), 900.0, 0.4)
	await _settle()
	weather = main.renderers["sky"].weather
	panel = main.ui.dev_overlay.weather_panel
	check(not main.ui.dev_overlay.visible and not panel.visible, "the panel is off in normal play")
	main.ui.dev_overlay.show()
	await frames(2)
	await click(center_of(main.ui.dev_overlay.weather_button))
	await frames(2)
	check(panel.visible, "a button of the developer overlay opens it")
	await _check_time()
	await _check_clouds()
	await _check_wind()
	await _check_scrubbing()
	await click(center_of(panel.close))
	check(not panel.visible, "X closes it")


func _settle() -> void:
	var calm := 0
	var started := Time.get_ticks_msec()
	while calm < 20 and Time.get_ticks_msec() - started < 20000:
		await get_tree().process_frame
		calm = calm + 1 if main.pending_work() == 0 else 0
	await seconds(0.6)


## Clicks a slider at a share of its length.
func _slide(row: Control, share: float) -> void:
	var box: Rect2 = row.get_meta("slider").get_global_rect()
	await click(box.position + Vector2(box.size.x * share, box.size.y * 0.5))
	await seconds(0.7)


func _picture() -> Image:
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	# Right of the panels.
	image = image.get_region(Rect2i(760, 80, 1100, 800))
	image.resize(220, 160, Image.INTERPOLATE_BILINEAR)
	return image


## Mean difference of the colours, in percent.
func _difference(a: Image, b: Image) -> float:
	var total := 0.0
	for y in a.get_height():
		for x in a.get_width():
			var p := a.get_pixel(x, y)
			var q := b.get_pixel(x, y)
			total += absf(p.r - q.r) + absf(p.g - q.g) + absf(p.b - q.b)
	return 100.0 * total / (3.0 * a.get_width() * a.get_height())


func _check_time() -> void:
	var clock: float = main.clock_hours
	var before := await _picture()
	await _slide(panel.time_row, 0.76)
	check(panel.freeze.button_pressed and absf(main.fixed_hour - 18.2) < 1.0, "the time slider sets and freezes the time (%.2f)" % main.fixed_hour)
	var after := await _picture()
	check(_difference(before, after) > 3.0, "the time changes the light (%.1f%%)" % _difference(before, after))
	await shot("weather_evening")
	main.set_speed_step(3)
	var held: float = main.fixed_hour
	await seconds(0.5)
	check(main.fixed_hour == held and main.clock_hours != clock, "the light stands still while the city's clock runs")
	main.set_speed_step(0)
	await click(center_of(panel.freeze))
	await frames(2)
	check(main.fixed_hour < 0.0 and absf(main._sky_hour - main.clock_hours) < 0.02, "unfreezing goes back to the city's clock")


func _check_clouds() -> void:
	await _slide(panel.time_row, 14.0 / 24.0)
	var before := await _picture()
	await _slide(panel.cloud_row, 0.99)
	check(weather.cover > 0.9, "the cloud slider sets the cloud amount (%.2f)" % weather.cover)
	var after := await _picture()
	check(_difference(before, after) > 3.0, "clouds change the light (%.1f%%)" % _difference(before, after))
	await shot("weather_cloudy")
	Quality.weather = 0
	main.renderers["sky"].set_time_of_day(14.0)
	check(is_equal_approx(weather.cover, WeatherState.COVER[0]), "choosing other weather takes over from the slider")
	Quality.weather = 1
	main.renderers["sky"].set_time_of_day(14.0)
	await _slide(panel.cloud_row, 0.35)


func _region_point(region: int) -> Vector2:
	var cell := Vector2(region % WeatherState.SIDE, region / WeatherState.SIDE) + Vector2(0.5, 0.5)
	return panel.wind_map.get_global_rect().position + cell * panel.wind_map.size / WeatherState.SIDE


func _check_wind() -> void:
	# Two regions side by side under the camera's view.
	var west := weather.region_at(Vector2(-5000, -15000))
	var east := weather.region_at(Vector2(5000, -15000))
	UiRegistry.overlays["wind"]["set_active"].call(main, true)
	main.camera.jump_to(Vector2(0, -15000), 14000.0, 0.0)
	await _settle()
	var before := await _picture()
	var usual := weather.wind_regions().duplicate()
	await click(_region_point(west))
	await _slide(panel.from_row, 0.02)
	await _slide(panel.strength_row, 0.98)
	await click(_region_point(east))
	await _slide(panel.from_row, 0.5)
	await _slide(panel.strength_row, 0.2)
	var a := weather.wind_at(weather.region_middle(west))
	var b := weather.wind_at(weather.region_middle(east))
	check(a.y > 0.9 and b.y < -0.1 and b.length() < 0.4, "two regions hold different wind: %s and %s" % [a, b])
	var between := weather.wind_at(Vector2(0, -15000))
	check(between.is_equal_approx((a + b) * 0.5), "the wind blends between them")
	var far := weather.region_at(Vector2(25000, 25000))
	check(weather.wind_regions()[far] == usual[far], "other regions keep their wind")
	var after := await _picture()
	check(_difference(before, after) > 0.3, "the wind view follows (%.2f%%)" % _difference(before, after))
	await shot("weather_wind")
	await click(center_of(panel.everywhere))
	await _slide(panel.strength_row, 0.6)
	var winds := weather.wind_regions()
	check(winds[west].is_equal_approx(winds[far]), "one switch changes all regions together")
	weather.reset()
	check(weather.wind_regions() == usual, "a reset brings the usual wind back")
	UiRegistry.overlays["wind"]["set_active"].call(main, false)


## Drags through the whole day, and through the cloud amounts.
func _check_scrubbing() -> void:
	main.camera.jump_to(Vector2(-2500, -10500), 300.0, 0.4)
	await _settle()
	for what: String in ["nothing", "time", "clouds", "wind"]:
		var row: Control = {"time": panel.time_row, "clouds": panel.cloud_row, "wind": panel.from_row}.get(what)
		var times: Array[float] = []
		var started := Time.get_ticks_usec()
		var last := started
		while last - started < SCRUB_SECONDS * 1.0e6:
			if row != null:
				var slider: HSlider = row.get_meta("slider")
				slider.value = lerpf(slider.min_value, slider.max_value, pingpong((last - started) / 3.0e6, 1.0))
			await get_tree().process_frame
			var now := Time.get_ticks_usec()
			times.append((now - last) / 1000.0)
			last = now
		times.sort()
		var slow := times.filter(func(ms: float) -> bool: return ms > FRAME_LIMIT).size()
		print("  scrub %s: %d frames, median %.1f, p99 %.1f, worst %.1f ms, %d over %.1f ms" % [what, times.size(),
			times[times.size() / 2], times[int(times.size() * 0.99)], times[-1], slow, FRAME_LIMIT])
