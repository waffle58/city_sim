extends RefCounted
## Map view: arrows pointing where the wind blows, by region.

const ArrowField := preload("res://ui/views/arrow_field.gd")
const WeatherState := preload("res://world/sky/weather_state.gd")
## Strengths, and their colours and names.
const STRENGTHS: PackedFloat32Array = [0.2, 0.5, 1.0]
const COLORS: PackedColorArray = [Color(0.66, 0.84, 1.0), Color(0.62, 1.0, 0.80), Color(1.0, 0.70, 0.35)]
const NAMES := ["Light", "Fresh", "Strong"]


static func register() -> void:
	var legend := []
	for i in STRENGTHS.size():
		legend.append([COLORS[i], "%s, %.0f m/s" % [NAMES[i], STRENGTHS[i] * WeatherState.FULL_WIND]])
	UiRegistry.add_overlay("wind", {"icon": "wind", "title": "Wind", "order": 20, "combines": false, "legend": legend,
		"set_active": func(city: Node, on: bool) -> void: ArrowField.show_in(city, "WindArrows", on, _draw.bind(city), true)})


static func _draw(grid: ArrowGrid, city: Node) -> Dictionary:
	if not city.renderers.has("sky"):
		return {}
	var weather: WeatherState = city.renderers["sky"].weather
	return grid.wind(weather.wind_regions(), WeatherState.SPAN, STRENGTHS, COLORS)


static func color_of(strength: float) -> Color:
	if strength < STRENGTHS[1]:
		return COLORS[0].lerp(COLORS[1], clampf(inverse_lerp(STRENGTHS[0], STRENGTHS[1], strength), 0.0, 1.0))
	return COLORS[1].lerp(COLORS[2], clampf(inverse_lerp(STRENGTHS[1], STRENGTHS[2], strength), 0.0, 1.0))
