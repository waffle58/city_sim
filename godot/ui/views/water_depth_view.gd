extends RefCounted
## Map view: how deep the water is, from its surface down to the terrain heightmap.

const ArrowField := preload("res://ui/views/arrow_field.gd")
const SHALLOW := Color(0.60, 0.95, 0.90)
const MIDDLE := Color(0.20, 0.55, 0.90)
const DEEP := Color(0.18, 0.12, 0.55)


static func register() -> void:
	UiRegistry.add_overlay("water_depth", {"icon": "flow", "title": "Water depth", "order": 35, "combines": false,
		"legend": [[SHALLOW, "Shallow, under 1 m"], [MIDDLE, "5 m"], [DEEP, "Deep, 15 m and over"]],
		"set_active": func(city: Node, on: bool) -> void: ArrowField.show_in(city, "DepthDots", on, _sample.bind(city), 4)})


static func _sample(x: float, z: float, city: Node) -> Dictionary:
	var water: Dictionary = city.bridge.get_water_flow(x, z)
	if water.is_empty():
		return {}
	var depth: float = water["surface_y"] - city.bridge.get_terrain_height(x, z)
	if depth <= 0.0:
		return {}
	var color := SHALLOW.lerp(MIDDLE, clampf((depth - 1.0) / 4.0, 0.0, 1.0)) if depth < 5.0 \
		else MIDDLE.lerp(DEEP, clampf((depth - 5.0) / 10.0, 0.0, 1.0))
	return {"direction": Vector2.ZERO, "color": color, "y": water["surface_y"]}
