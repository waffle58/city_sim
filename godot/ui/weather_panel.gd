extends PanelContainer
## Developer panel for the time of day and the weather. Nothing set here is saved.

const Kit := preload("res://ui/ui_kit.gd")
const WeatherState := preload("res://world/sky/weather_state.gd")
const WindMap := preload("res://ui/wind_map.gd")
const LABEL_WIDTH := 96.0
const READ_INTERVAL := 0.25
const COMPASS := ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]

var time_row: HBoxContainer
var freeze: CheckBox
var cloud_row: HBoxContainer
var from_row: HBoxContainer
var strength_row: HBoxContainer
var wind_map: Control
var everywhere: CheckBox
var readout: Label
var close: Button

var _main: Node3D
var _weather: WeatherState
var _since_read := 0.0


func setup(main: Node3D) -> void:
	_main = main
	set_anchors_and_offsets_preset(Control.PRESET_TOP_LEFT)
	position = Vector2(390, 64)
	visible = false
	var body := VBoxContainer.new()
	body.custom_minimum_size.x = 310
	body.add_theme_constant_override("separation", 6)
	add_child(body)
	var head := HBoxContainer.new()
	body.add_child(head)
	var title := Kit.label("TIME AND WEATHER", "SectionLabel")
	title.size_flags_horizontal = SIZE_EXPAND_FILL
	head.add_child(title)
	close = Kit.button("X", hide)
	close.tooltip_text = "Close"
	close.focus_mode = FOCUS_NONE
	head.add_child(close)

	time_row = Kit.slider_row("Time", 0.0, 23.95, 0.05, 12.0, _clock_text, _set_time, LABEL_WIDTH)
	body.add_child(time_row)
	freeze = CheckBox.new()
	freeze.text = "Freeze the time"
	freeze.tooltip_text = "Off: back to the time of the city"
	freeze.focus_mode = FOCUS_NONE
	freeze.toggled.connect(_set_frozen)
	body.add_child(freeze)
	cloud_row = Kit.slider_row("Clouds", 0.0, 1.0, 0.01, 0.0, _percent, func(amount: float) -> void:
		_weather.set_cover(amount), LABEL_WIDTH)
	body.add_child(cloud_row)

	body.add_child(HSeparator.new())
	body.add_child(Kit.label("WIND BY REGION", "SectionLabel"))
	wind_map = WindMap.new()
	wind_map.size_flags_horizontal = SIZE_SHRINK_CENTER
	wind_map.picked.connect(func() -> void:
		everywhere.set_pressed_no_signal(false)
		_show_region())
	body.add_child(wind_map)
	everywhere = CheckBox.new()
	everywhere.text = "Change all regions together"
	everywhere.focus_mode = FOCUS_NONE
	everywhere.toggled.connect(func(on: bool) -> void:
		wind_map.all = on
		wind_map.queue_redraw())
	body.add_child(everywhere)
	from_row = Kit.slider_row("Blows from", 0.0, 359.0, 1.0, 0.0, _compass, _set_wind.unbind(1), LABEL_WIDTH)
	body.add_child(from_row)
	strength_row = Kit.slider_row("Strength", 0.0, 1.0, 0.01, 0.0, _speed, _set_wind.unbind(1), LABEL_WIDTH)
	body.add_child(strength_row)

	body.add_child(HSeparator.new())
	readout = Kit.label("")
	readout.add_theme_font_size_override("font_size", 13)
	body.add_child(readout)
	var reset := Kit.button("Back to the weather setting", _reset)
	reset.focus_mode = FOCUS_NONE
	body.add_child(reset)
	visibility_changed.connect(_on_visibility)


func _on_visibility() -> void:
	if not visible or _main == null:
		return
	if _weather == null:
		if not _main.renderers.has("sky"):
			hide()
			return
		_weather = _main.renderers["sky"].weather
		wind_map.setup(_main, _weather)
	wind_map.pick(_weather.region_at(_ground_position()))
	_refresh()


func _process(delta: float) -> void:
	_since_read += delta
	if visible and _weather != null and _since_read >= READ_INTERVAL:
		_refresh()


func _ground_position() -> Vector2:
	var at: Vector3 = _main.camera.global_position
	return Vector2(at.x, at.z)


func _hour() -> float:
	if _main.fixed_hour >= 0.0:
		return _main.fixed_hour
	return _main.clock_hours if Quality.day_night_cycle else Quality.daylight_hour


func _set_time(hour: float) -> void:
	_main.fixed_hour = hour
	freeze.set_pressed_no_signal(true)


func _set_frozen(on: bool) -> void:
	_main.fixed_hour = _hour() if on else -1.0


func _set_wind() -> void:
	# The compass runs clockwise from north, which is -z; the state holds where the wind blows to.
	var wind := Vector2.DOWN.rotated(deg_to_rad(_value(from_row))) * _value(strength_row)
	_weather.set_winds(range(WeatherState.SIDE * WeatherState.SIDE) if everywhere.button_pressed else [wind_map.region], wind)
	wind_map.queue_redraw()


func _reset() -> void:
	_weather.reset()
	_show_region()
	_refresh()


func _show_region() -> void:
	var wind: Vector2 = _weather.wind_regions()[wind_map.region]
	# A calm keeps the direction last shown.
	if wind.length() > 0.001:
		_show(from_row, fposmod(rad_to_deg(Vector2.DOWN.angle_to(wind)), 360.0), _compass)
	_show(strength_row, wind.length(), _speed)
	wind_map.queue_redraw()


## Shows what is in force; other panels can change it too.
func _refresh() -> void:
	_since_read = 0.0
	_show(time_row, _hour(), _clock_text)
	freeze.set_pressed_no_signal(_main.fixed_hour >= 0.0)
	_show(cloud_row, _weather.cover, _percent)
	wind_map.refresh()
	var environment: Environment = _main.camera.get_world_3d().environment
	var exposure := environment.tonemap_exposure
	var to_sun: Vector3 = _main.renderers["sky"].get_sun_direction()
	var wind := _weather.wind_at(_ground_position())
	readout.text = "Sun %.0f° %s the horizon\nExposure %.2f  (%+.1f stops)\nHaze halves the view at %.0f km\nValley mist %s\nWind here %.1f m/s" % [
		absf(rad_to_deg(asin(to_sun.y))), "above" if to_sun.y >= 0.0 else "below",
		exposure, log(exposure) / log(2.0),
		log(2.0) / maxf(environment.fog_density, 1e-7) / 1000.0,
		"none" if environment.fog_height_density < 1e-5 else "%.1f%% per metre" % (environment.fog_height_density * 100.0),
		wind.length() * WeatherState.FULL_WIND]


func _value(row: HBoxContainer) -> float:
	return row.get_meta("slider").value


## Moves a slider without acting on it.
func _show(row: HBoxContainer, value: float, format: Callable) -> void:
	row.get_meta("slider").set_value_no_signal(value)
	(row.get_child(-1) as Label).text = format.call(value)


func _clock_text(hour: float) -> String:
	var minutes := int(roundf(hour * 60.0)) % 1440
	return "%02d:%02d" % [minutes / 60, minutes % 60]


func _percent(amount: float) -> String:
	return "%.0f%%" % (amount * 100.0)


func _compass(degrees: float) -> String:
	return "%s %.0f°" % [COMPASS[int(roundf(degrees / 45.0)) % 8], degrees]


func _speed(strength: float) -> String:
	return "%.1f m/s" % (strength * WeatherState.FULL_WIND)
