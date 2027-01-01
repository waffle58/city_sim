extends RefCounted
## Map view: which way water moves and how fast; dots where it stands still.

const ArrowField := preload("res://ui/views/arrow_field.gd")
const STILL := Color(0.35, 0.55, 0.85)
const SLOW := Color(0.35, 0.90, 0.95)
const FAST := Color(1.0, 0.45, 0.30)
## Speeds in m/s with their colours. Up to the first one water counts as still.
const SPEEDS: PackedFloat32Array = [0.05, 0.05, 2.0]
const COLORS: PackedColorArray = [STILL, SLOW, FAST]


static func register() -> void:
	UiRegistry.add_overlay("water_flow", {"icon": "flow", "title": "Water flow", "order": 30, "combines": false,
		"legend": [[STILL, "Still, under 0.05 m/s"], [SLOW, "Slow, 0.1 m/s"], [FAST, "Fast, 2 m/s and over"]],
		"set_active": func(city: Node, on: bool) -> void: ArrowField.show_in(city, "FlowArrows", on, _draw)})


static func _draw(grid: ArrowGrid) -> Dictionary:
	return grid.water(false, SPEEDS, COLORS)
