extends RefCounted
## Map view: how deep the water is, from its surface down to the terrain heightmap.

const ArrowField := preload("res://ui/views/arrow_field.gd")
const SHALLOW := Color(0.60, 0.95, 0.90)
const MIDDLE := Color(0.20, 0.55, 0.90)
const DEEP := Color(0.18, 0.12, 0.55)
## Depths in metres with their colours.
const DEPTHS: PackedFloat32Array = [1.0, 5.0, 15.0]
const COLORS: PackedColorArray = [SHALLOW, MIDDLE, DEEP]


static func register() -> void:
	UiRegistry.add_overlay("water_depth", {"icon": "flow", "title": "Water depth", "order": 35, "combines": false,
		"legend": [[SHALLOW, "Shallow, under 1 m"], [MIDDLE, "5 m"], [DEEP, "Deep, 15 m and over"]],
		"set_active": func(city: Node, on: bool) -> void: ArrowField.show_in(city, "DepthDots", on, _draw)})


static func _draw(grid: ArrowGrid) -> Dictionary:
	return grid.water(true, DEPTHS, COLORS)
