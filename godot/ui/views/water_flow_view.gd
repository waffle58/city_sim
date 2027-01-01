extends RefCounted
## Map view: which way water moves and how fast; dots where it stands still.

const ArrowField := preload("res://ui/views/arrow_field.gd")
const STILL := Color(0.35, 0.55, 0.85)
const SLOW := Color(0.35, 0.90, 0.95)
const FAST := Color(1.0, 0.45, 0.30)


static func register() -> void:
	UiRegistry.add_overlay("water_flow", {"icon": "flow", "title": "Water flow", "order": 30, "combines": false,
		"legend": [[STILL, "Still water"], [SLOW, "Slow current"], [FAST, "Fast, 2 m/s and over"]],
		"set_active": func(city: Node, on: bool) -> void: ArrowField.show_in(city, "FlowArrows", on, _sample.bind(city), 4)})


static func _sample(x: float, z: float, city: Node) -> Dictionary:
	var water: Dictionary = city.bridge.get_water_flow(x, z)
	if water.is_empty():
		return {}
	var speed: float = water["speed"]
	var moving: bool = speed > 0.05
	return {"direction": water["direction"] if moving else Vector2.ZERO,
		"color": SLOW.lerp(FAST, clampf(speed / 2.0, 0.0, 1.0)) if moving else STILL, "y": water["surface_y"]}
