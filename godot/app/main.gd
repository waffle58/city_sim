extends Node3D
## The running city: opens the save, attaches every renderer that exists, keeps
## the clock and owns save and exit.

## The save is open and heights can be read; renderers are not attached yet.
signal world_opened
signal world_ready

const Session := preload("res://app/session.gd")
const Saves := preload("res://app/saves.gd")
const LoadingScreen := preload("res://ui/loading_screen.gd")
const Citizens := preload("res://app/citizens.gd")

const RENDERERS := {
	"sky": ["res://world/sky/sky.gd", "Lighting the sky"],
	"terrain": ["res://world/terrain/terrain_renderer.gd", "Shaping the land"],
	"water": ["res://world/water/water_renderer.gd", "Filling rivers and lakes"],
	"roads": ["res://world/roads/road_renderer.gd", "Laying roads"],
	"road_structures": ["res://world/roads/road_structures.gd", "Raising bridges"],
	"vegetation": ["res://world/vegetation/vegetation_renderer.gd", "Growing the forest"],
}
const SPEEDS := [1.0, 2.0, 4.0]
const START_HOUR := 10.0
## At normal speed a day lasts 24 minutes.
const HOURS_PER_SECOND := 1.0 / 60.0
const SETTLE_TIMEOUT := 30.0
const AUTOSAVE_SECONDS := 300.0
## Running time that counts as progress worth asking about.
const PLAYED_UNSAVED_SECONDS := 60.0
## Kept beside the city's own files.
const CLOCK_FILE := "clock.json"

@onready var bridge: Node = $CityBridge
@onready var camera: Camera3D = $Camera
@onready var world: Node3D = $World
@onready var tools: Node3D = $Tools
@onready var ui: CanvasLayer = $GameUI

## Set before entering the tree: no interface, no simulation, camera left alone.
var benchmark := false
## Set before entering the tree to override the lighting hour; negative follows the settings.
var fixed_hour := -1.0

var render: RefCounted
var renderers := {}
var is_open := false
var clock_hours := START_HOUR
var day := 1

var _sky_hour := -1.0
var _saved_state: Array = []
var _played_unsaved := 0.0
var _since_save := 0.0
## Real time in milliseconds when the city was opened or last saved.
var _saved_at := 0


func _ready() -> void:
	var loading := LoadingScreen.new()
	add_child(loading)
	ui.visible = false
	camera.controlled = not benchmark
	set_process(false)
	await loading.step("Reading the map", 0.05)
	bridge.init_world(Session.save_path)
	if bridge.get_loaded_path() != Session.save_path:
		loading.fail("\"%s\" could not be opened:\n%s" % [city_name(), bridge.get_load_error()], exit_to_menu)
		return
	_load_clock()
	await loading.step("Preparing the land", 0.25)
	if bridge.has_method("get_world_render"):
		render = bridge.get_world_render()
	camera.setup(bridge, render)
	if not benchmark:
		_place_camera()
	world_opened.emit()
	var done := 0
	for key: String in RENDERERS:
		await loading.step(RENDERERS[key][1], 0.3 + 0.35 * done / RENDERERS.size())
		await _attach(key)
		done += 1
	if not renderers.has("sky"):
		_add_plain_light()
	var citizens := Citizens.new()
	world.add_child(citizens)
	citizens.setup(bridge)
	Quality.changed.connect(_update_sky)
	_update_sky()
	await _wait_for_streaming(loading)
	if not benchmark:
		tools.setup(bridge, camera)
		ui.setup(self)
		ui.visible = true
	is_open = true
	_mark_saved()
	# Closing the window goes through _notification, which can ask first.
	if not benchmark:
		get_tree().auto_accept_quit = false
	set_process(true)
	await loading.finish()
	world_ready.emit()


## Requests and uploads the renderers still have outstanding.
func pending_work() -> int:
	var total := 0
	for renderer: Node in renderers.values():
		if renderer.has_method("pending_work"):
			total += int(renderer.pending_work())
	return total


func _attach(key: String) -> void:
	var path: String = RENDERERS[key][0]
	# Every renderer but the roads draws from WorldRender.
	if not ResourceLoader.exists(path) or (render == null and key != "roads"):
		return
	ResourceLoader.load_threaded_request(path)
	while ResourceLoader.load_threaded_get_status(path) == ResourceLoader.THREAD_LOAD_IN_PROGRESS:
		await get_tree().process_frame
	var script := ResourceLoader.load_threaded_get(path) as GDScript
	if script == null or not script.can_instantiate():
		push_error("Renderer failed to load: " + path)
		return
	var renderer: Node3D = script.new()
	renderer.name = key.to_pascal_case()
	world.add_child(renderer)
	renderer.setup(bridge, render, camera)
	renderers[key] = renderer


func _wait_for_streaming(loading: LoadingScreen) -> void:
	var started := Time.get_ticks_msec()
	var most := 1
	var calm_frames := 0
	while calm_frames < 10 and Time.get_ticks_msec() - started < SETTLE_TIMEOUT * 1000.0:
		await get_tree().process_frame
		var pending := pending_work()
		most = maxi(most, pending)
		calm_frames = calm_frames + 1 if pending == 0 else 0
		loading.show_progress("Streaming the surroundings", 0.65 + 0.35 * (1.0 - float(pending) / most))


## Back to the start area, as when the city was opened.
func recentre() -> void:
	_place_camera()


func _place_camera() -> void:
	var start: Vector3 = bridge.get_start_area()
	if start.z > 0.0:
		camera.jump_to(Vector2(start.x, start.y), 600.0)
		return
	var nodes: PackedFloat32Array = bridge.get_road_nodes_buffer()
	if nodes.size() >= 3:
		camera.jump_to(Vector2(nodes[0], nodes[1]), 600.0)
	else:
		camera.jump_to(_level_spot(), 1400.0)


## The flattest dry place near the middle of the map, so a new city opens on buildable land.
func _level_spot() -> Vector2:
	var best := Vector2.ZERO
	var best_score := INF
	for ring in range(0, 13):
		for turn in range(0, maxi(1, ring * 6)):
			var spot := Vector2.from_angle(TAU * turn / maxi(1, ring * 6)) * ring * 400.0
			var low := INF
			var high := -INF
			var wet := false
			for offset: Vector2 in [Vector2.ZERO, Vector2(150, 0), Vector2(-150, 0), Vector2(0, 150), Vector2(0, -150)]:
				var at := spot + offset
				var height: float = bridge.get_terrain_height(at.x, at.y)
				wet = wet or camera.surface_height(at.x, at.y) > height
				low = minf(low, height)
				high = maxf(high, height)
			var score := high - low + ring * 1.5
			if not wet and score < best_score:
				best_score = score
				best = spot
	return best


func _add_plain_light() -> void:
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-48, 35, 0)
	sun.light_color = Color(1.0, 0.96, 0.9)
	sun.light_energy = 1.1
	sun.shadow_enabled = Quality.shadow_quality > 0
	sun.directional_shadow_max_distance = maxf(Quality.shadow_distance, 1.0)
	world.add_child(sun)
	var sky := Sky.new()
	var gradient := ProceduralSkyMaterial.new()
	gradient.sky_top_color = Color(0.24, 0.42, 0.65)
	gradient.sky_horizon_color = Color(0.70, 0.78, 0.84)
	gradient.ground_horizon_color = gradient.sky_horizon_color
	gradient.ground_bottom_color = Color(0.3, 0.35, 0.37)
	sky.sky_material = gradient
	var environment := Environment.new()
	environment.background_mode = Environment.BG_SKY
	environment.sky = sky
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	environment.tonemap_mode = Environment.TONE_MAPPER_AGX
	environment.fog_enabled = true
	environment.fog_light_color = gradient.sky_horizon_color
	environment.fog_density = 0.00001
	var holder := WorldEnvironment.new()
	holder.environment = environment
	world.add_child(holder)


func _process(delta: float) -> void:
	if benchmark:
		return
	bridge.tick(delta)
	if not bridge.is_paused():
		clock_hours += delta * HOURS_PER_SECOND * bridge.get_speed()
		if clock_hours >= 24.0:
			clock_hours -= 24.0
			day += 1
		_played_unsaved += delta
	_update_sky()
	_autosave(delta)


func _exit_tree() -> void:
	get_tree().auto_accept_quit = true


func _notification(what: int) -> void:
	if what != NOTIFICATION_WM_CLOSE_REQUEST or benchmark:
		return
	if is_open and has_unsaved_changes():
		ui.pause_menu.ask_quit()
	else:
		get_tree().quit()


func has_unsaved_changes() -> bool:
	return _played_unsaved >= PLAYED_UNSAVED_SECONDS or _state() != _saved_state


## Minutes of real time since the city was opened or last saved.
func minutes_since_save() -> int:
	return int((Time.get_ticks_msec() - _saved_at) / 60000.0)


## What an edit changes; compared against the last save.
func _state() -> Array:
	var lakes := 0
	if render != null and render.has_method("get_player_lakes_revision"):
		lakes = render.get_player_lakes_revision()
	return [bridge.get_roads_revision(), bridge.get_terrain_revision(), hash(bridge.get_road_profiles()), lakes,
		bridge.get_forest_revision()]


func _mark_saved() -> void:
	_saved_at = Time.get_ticks_msec()
	_saved_state = _state()
	_played_unsaved = 0.0
	_since_save = 0.0


## Waits while a mouse button is held, so a stroke or drag is not saved halfway.
func _autosave(delta: float) -> void:
	_since_save += delta
	if _since_save < AUTOSAVE_SECONDS or Input.get_mouse_button_mask() != 0 or not Quality.persistent:
		return
	if not has_unsaved_changes():
		_since_save = 0.0
	elif _write_save():
		ui.show_notice("City autosaved")
	else:
		_since_save = 0.0
		ui.show_notice("Autosave failed")


## Saves the city under a new name and goes on with that one; the old one stays as it
## was last saved. Returns why it could not, or "".
func save_city_as(city: String) -> String:
	var why := Saves.refusal(city)
	if why != "":
		return why
	tools.cancel_all()
	bridge.prune_orphan_road_nodes()
	var path := Session.saves_root.path_join(city)
	if not bridge.save_world_as(path):
		return "The city could not be saved."
	Session.save_path = path
	# The game is on the new name by now, so this is a notice and not a refusal.
	if not _write_clock():
		ui.show_notice("The city was saved, but not its clock")
	return ""


func _write_save() -> bool:
	return bridge.save_world() and _write_clock()


func _write_clock() -> bool:
	var file := FileAccess.open(Session.save_path.path_join(CLOCK_FILE), FileAccess.WRITE)
	if file == null:
		return false
	file.store_string(JSON.stringify({"day": day, "hours": clock_hours}))
	_mark_saved()
	return true


func _load_clock() -> void:
	var path := Session.save_path.path_join(CLOCK_FILE)
	if not FileAccess.file_exists(path):
		return
	var data: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
	if data is Dictionary:
		day = maxi(1, int(data.get("day", 1)))
		clock_hours = fposmod(float(data.get("hours", START_HOUR)), 24.0)


func _update_sky() -> void:
	var hour := fixed_hour
	if hour < 0.0:
		hour = clock_hours if Quality.day_night_cycle else Quality.daylight_hour
	# Moving the sun refreshes sky lighting, so do it in steps of about a minute.
	if absf(hour - _sky_hour) < 0.015:
		return
	_sky_hour = hour
	if renderers.has("sky") and renderers["sky"].has_method("set_time_of_day"):
		renderers["sky"].set_time_of_day(hour)


## 0 pauses, 1 to 3 run at the matching speed.
func set_speed_step(step: int) -> void:
	bridge.set_paused(step == 0)
	if step > 0:
		bridge.set_speed(SPEEDS[step - 1])


func speed_step() -> int:
	return 0 if bridge.is_paused() else SPEEDS.find(bridge.get_speed()) + 1


func city_name() -> String:
	return Session.save_path.get_file()


func save_city() -> bool:
	tools.cancel_all()
	bridge.prune_orphan_road_nodes()
	return _write_save()


func exit_to_menu() -> void:
	get_tree().change_scene_to_file("res://app/menu.tscn")
