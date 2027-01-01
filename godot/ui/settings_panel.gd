extends VBoxContainer
## Graphics and interface settings, shared by the menu and the pause menu.

const Kit := preload("res://ui/ui_kit.gd")
const Q := preload("res://app/quality.gd")

const PRESET_NOTES := [
	"For older cards: lower render resolution, short shadows, fewer distant trees.",
	"Balanced for an RX 580 at 1080p.",
	"Longer shadows, denser distant forest and temporal anti-aliasing.",
	"Your own mix of the settings below.",
]

const CONTROLS := "WASD or screen edges: move\nRight or middle drag: turn and tilt\nQ, E: turn    Page Up, Page Down: tilt, or height of a new road\nWheel: zoom to the cursor\nV, R, T, B: tools    Ctrl+Z: undo    Ctrl+Y: redo\nSpace, 1 to 3: pause and speed\nCtrl+S: save    F3: developer panel"

var _rebuilding := false


func _ready() -> void:
	add_theme_constant_override("separation", 12)
	_rebuild()


func _rebuild() -> void:
	for child in get_children():
		remove_child(child)
		child.queue_free()
	add_child(Kit.label("GRAPHICS", "SectionLabel"))
	var presets := HBoxContainer.new()
	for index in Q.PRESET_NAMES.size():
		var choice := Kit.button(Q.PRESET_NAMES[index], func() -> void:
			Quality.use_preset(index)
			_rebuild_later())
		choice.toggle_mode = true
		choice.button_pressed = Quality.preset == index
		choice.size_flags_horizontal = SIZE_EXPAND_FILL
		choice.focus_mode = FOCUS_NONE
		presets.add_child(choice)
	add_child(presets)
	add_child(Kit.wrapped(PRESET_NOTES[Quality.preset]))
	add_child(_slider("Render scale", "render_scale", 0.5, 1.0, 0.01, _percent))
	add_child(_choice("Anti-aliasing", "antialiasing", Q.ANTIALIASING_NAMES))
	add_child(_choice("Shadows", "shadow_quality", Q.SHADOW_NAMES))
	add_child(_slider("Tree distance", "tree_distance", 0.4, 2.0, 0.05, _percent))
	add_child(_toggle("Sun shafts (god rays)", "god_rays"))
	add_child(HSeparator.new())
	add_child(Kit.label("DISPLAY AND CONTROLS", "SectionLabel"))
	add_child(_choice("Window", "window_mode", Q.WINDOW_NAMES, true))
	add_child(_slider("Interface size", "ui_scale", 0.75, 1.5, 0.05, _percent))
	add_child(_toggle("Vertical sync", "vsync", true))
	add_child(_toggle("Scroll when the cursor touches a screen edge", "edge_scrolling"))
	add_child(_choice("Weather", "weather", Q.WEATHER_NAMES))
	add_child(_toggle("Day and night follow the clock", "day_night_cycle"))
	add_child(_slider("Daylight hour", "daylight_hour", 5.0, 21.0, 0.25, func(hour: float) -> String:
		return "%02d:%02d" % [int(hour), int(fposmod(hour, 1.0) * 60.0)]))
	add_child(HSeparator.new())
	add_child(Kit.label("CONTROLS", "SectionLabel"))
	add_child(Kit.wrapped(CONTROLS))


## The pressed button must survive until its signal has finished.
func _rebuild_later() -> void:
	if not _rebuilding:
		_rebuilding = true
		await get_tree().process_frame
		_rebuilding = false
		_rebuild()


func _change(key: String, value: Variant) -> void:
	var before := Quality.preset
	Quality.change(key, value)
	if Quality.preset != before:
		_rebuild_later()


func _percent(value: float) -> String:
	return "%d %%" % roundi(value * 100.0)


## Dragging applies on release: resizing render targets every pixel would stutter.
func _slider(text: String, key: String, low: float, high: float, step: float, format: Callable) -> Control:
	var out := Kit.slider_row(text, low, high, step, Quality.get(key), format, func(_value: float) -> void: pass, 190)
	var slider: HSlider = out.get_meta("slider")
	slider.drag_ended.connect(func(moved: bool) -> void:
		if moved:
			_change(key, slider.value))
	return out


func _choice(text: String, key: String, names: Array, window := false) -> Control:
	return Kit.row(text, Kit.options(names, Quality.get(key), func(index: int) -> void:
		_change(key, index)
		if window:
			Quality.apply_window()), 190)


func _toggle(text: String, key: String, window := false) -> Control:
	var box := CheckBox.new()
	box.text = text
	box.button_pressed = Quality.get(key)
	box.focus_mode = FOCUS_NONE
	box.toggled.connect(func(on: bool) -> void:
		_change(key, on)
		if window:
			Quality.apply_window())
	return box
