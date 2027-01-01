extends CanvasLayer
## Photo camera: the game interface goes away, the camera flies freely and the
## light can be set for a picture. Leaving puts everything back as it was.
## Changes only the camera, the Environment, the lighting hour and the weather
## (never saved to the settings).

const Kit := preload("res://ui/ui_kit.gd")
const FreeCamera := preload("res://tools/free_camera.gd")
const FOLDER := "user://screenshots"
## Environment values put back on leaving.
const KEPT := ["ambient_light_energy", "tonemap_exposure", "fog_density", "adjustment_enabled",
	"adjustment_contrast", "adjustment_saturation", "glow_enabled"]

var hour := 14.0
var exposure_stops := 0.0
var darkness := 0.0
var haze := 1.0
var saturation := 1.0
var contrast := 1.0
var blur := 0.0
var focus_distance := 60.0
## Path of the last picture saved, empty before the first.
var last_saved := ""

var _city: Node3D
var _environment: Environment
var _attributes := CameraAttributesPractical.new()
var _fly: Node
var _panel: PanelContainer
var _status: Label
var _close: Button
var _save: Button
var _hide: Button
var _before := {}


static func register() -> void:
	UiRegistry.add_tool("photo", {"group": "camera", "icon": "camera", "title": "Photo", "tooltip": "Photo camera", "order": 95,
		"action": func(city: Node) -> void:
			var mode: CanvasLayer = load("res://ui/photo/photo_mode.gd").new()
			mode.name = "PhotoMode"
			city.add_child(mode)
			mode.enter(city)})


func enter(city: Node3D) -> void:
	_city = city
	var camera: Camera3D = city.camera
	_environment = camera.get_world_3d().environment
	var environment := {}
	for key: String in KEPT:
		environment[key] = _environment.get(key)
	_before = {"transform": camera.global_transform, "fov": camera.fov, "near": camera.near,
		"far": camera.far, "attributes": camera.attributes, "controlled": camera.controlled,
		"fixed_hour": city.fixed_hour, "weather": Quality.weather, "paused": city.bridge.is_paused(),
		"environment": environment}
	hour = city.fixed_hour if city.fixed_hour >= 0.0 else \
		(city.clock_hours if Quality.day_night_cycle else Quality.daylight_hour)
	city.tools.use("select")
	city.tools.process_mode = Node.PROCESS_MODE_DISABLED
	city.ui.process_mode = Node.PROCESS_MODE_DISABLED
	city.ui.visible = false
	city.bridge.set_paused(true)
	camera.controlled = false
	camera.attributes = _attributes
	camera.near = 0.1
	_fly = FreeCamera.new()
	_fly.setup(camera, city.bridge)
	add_child(_fly)
	_fly.clicked.connect(func() -> void: _panel.show())
	_build()
	apply_look()


func leave() -> void:
	var camera: Camera3D = _city.camera
	camera.global_transform = _before["transform"]
	for key: String in ["fov", "near", "far", "attributes", "controlled"]:
		camera.set(key, _before[key])
	Quality.weather = _before["weather"]
	_city.fixed_hour = _before["fixed_hour"]
	_restore_environment()
	_relight()
	_city.bridge.set_paused(_before["paused"])
	_city.tools.process_mode = Node.PROCESS_MODE_INHERIT
	_city.ui.process_mode = Node.PROCESS_MODE_INHERIT
	_city.ui.visible = true
	# Freed after this frame; the name is wanted again at once.
	name = "PhotoModeClosing"
	queue_free()


## Relights for the chosen hour and weather, then lays the look on top.
func apply_look() -> void:
	_restore_environment()
	_city.fixed_hour = hour
	_relight()
	var night := 0.0
	if _city.renderers.has("sky"):
		night = 1.0 - smoothstep(-0.12, 0.15, float(_city.renderers["sky"].get("_to_sun").y))
	var dark := darkness * night
	_environment.ambient_light_energy *= 1.0 - 0.95 * dark
	_environment.tonemap_exposure *= 1.0 - 0.75 * dark
	_environment.fog_density *= haze
	_environment.adjustment_enabled = true
	_environment.adjustment_saturation *= saturation
	_environment.adjustment_contrast *= contrast
	_attributes.exposure_multiplier = pow(2.0, exposure_stops)
	_attributes.dof_blur_far_enabled = blur > 0.0
	_attributes.dof_blur_far_distance = focus_distance
	_attributes.dof_blur_far_transition = focus_distance * 0.5
	_attributes.dof_blur_amount = blur * 0.2


func save_picture() -> void:
	var shown := _panel.visible
	_panel.hide()
	await RenderingServer.frame_post_draw
	await RenderingServer.frame_post_draw
	var picture := get_viewport().get_texture().get_image()
	_panel.visible = shown
	DirAccess.make_dir_recursive_absolute(FOLDER)
	var path := "%s/city_%s.png" % [FOLDER, Time.get_datetime_string_from_system().replace(":", "-")]
	var count := 2
	while FileAccess.file_exists(path):
		path = "%s_%d.png" % [path.trim_suffix(".png").get_slice("_%d" % (count - 1), 0), count]
		count += 1
	if picture.save_png(path) == OK:
		last_saved = path
		_status.text = "Saved to " + ProjectSettings.globalize_path(path)
	else:
		_status.text = "The picture could not be saved"


func _restore_environment() -> void:
	for key: String in _before["environment"]:
		_environment.set(key, _before["environment"][key])


func _relight() -> void:
	_city.set("_sky_hour", -1.0)
	_city.call("_update_sky")


func _unhandled_key_input(event: InputEvent) -> void:
	if event.pressed and not event.echo and event.physical_keycode == KEY_ESCAPE:
		get_viewport().set_input_as_handled()
		leave()


func _build() -> void:
	_panel = PanelContainer.new()
	_panel.theme = _city.ui._root.theme
	_panel.theme_type_variation = "BarPanel"
	_panel.set_anchors_and_offsets_preset(Control.PRESET_RIGHT_WIDE)
	_panel.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	_panel.offset_left = -372
	_panel.offset_right = -12
	_panel.offset_top = 12
	_panel.offset_bottom = -12
	add_child(_panel)
	var column := VBoxContainer.new()
	_panel.add_child(column)
	var head := HBoxContainer.new()
	var title := Kit.label("Photo camera")
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(title)
	_close = Kit.button("X", leave)
	_close.tooltip_text = "Back to the city"
	head.add_child(_close)
	column.add_child(head)
	column.add_child(Kit.wrapped("Drag to look, right-drag to move, scroll to fly forward."))
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	column.add_child(scroll)
	var list := VBoxContainer.new()
	list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(Kit.beside_bar(list))
	_slider(list, "Field of view", 10.0, 110.0, 1.0, _city.camera.fov,
		func(value: float) -> void: _city.camera.fov = value)
	_slider(list, "Flying speed", 1.0, 200.0, 1.0, _fly.speed,
		func(value: float) -> void: _fly.speed = value)
	_slider(list, "Time of day", 0.0, 23.9, 0.1, hour, _set_look.bind("hour"))
	var weather := Kit.options(Quality.WEATHER_NAMES, Quality.weather, func(index: int) -> void:
		Quality.weather = index
		apply_look())
	list.add_child(Kit.row("Weather", weather, 120.0))
	_slider(list, "Exposure", -3.0, 3.0, 0.1, exposure_stops, _set_look.bind("exposure_stops"))
	list.add_child(HSeparator.new())
	list.add_child(Kit.label("Realism", "Caption"))
	_slider(list, "Darker nights", 0.0, 1.0, 0.05, darkness, _set_look.bind("darkness"))
	_slider(list, "Haze", 0.0, 6.0, 0.1, haze, _set_look.bind("haze"))
	_slider(list, "Colour", 0.0, 1.5, 0.05, saturation, _set_look.bind("saturation"))
	_slider(list, "Contrast", 0.8, 1.3, 0.01, contrast, _set_look.bind("contrast"))
	_slider(list, "Background blur", 0.0, 1.0, 0.05, blur, _set_look.bind("blur"))
	_slider(list, "Sharp up to (m)", 5.0, 1000.0, 5.0, focus_distance, _set_look.bind("focus_distance"))
	_status = Kit.wrapped("")
	column.add_child(_status)
	_save = Kit.button("Save picture", save_picture)
	column.add_child(_save)
	_hide = Kit.button("Hide panel", func() -> void: _panel.hide())
	_hide.tooltip_text = "Click the view to bring it back"
	column.add_child(_hide)


func _set_look(value: float, key: String) -> void:
	set(key, value)
	apply_look()


func _slider(list: Control, text: String, low: float, high: float, step: float, value: float,
		on_change: Callable) -> void:
	var places := 2 if step < 0.1 else (1 if step < 1.0 else 0)
	var out := Kit.slider_row(text, low, high, step, value,
		func(shown: float) -> String: return String.num(shown, places), on_change, 120.0)
	var slider: HSlider = out.get_meta("slider")
	slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	list.add_child(out)
