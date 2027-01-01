extends RefCounted
## Map view: arrows pointing where the wind blows.

const ArrowField := preload("res://ui/views/arrow_field.gd")
const COLOR := Color(0.72, 0.90, 1.0)


static func register() -> void:
	UiRegistry.add_overlay("wind", {"icon": "wind", "title": "Wind", "order": 20, "combines": false,
		"legend": [[COLOR, "Arrows point downwind"]],
		"set_active": func(city: Node, on: bool) -> void: ArrowField.show_in(city, "WindArrows", on, _sample.bind(city))})


static func _sample(x: float, z: float, city: Node) -> Dictionary:
	if not city.renderers.has("sky"):
		return {}
	return {"direction": city.renderers["sky"].WIND_TOWARD, "color": COLOR, "y": city.bridge.get_terrain_height(x, z)}
