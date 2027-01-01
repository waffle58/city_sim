extends RefCounted
## Map view: how steep the ground is.


static func register() -> void:
	UiRegistry.add_overlay("slope", {"icon": "slope", "title": "Slope", "order": 10, "combines": false,
		"legend": [[Color(0.25, 0.70, 0.35), "Easy, under 6 degrees"], [Color(0.93, 0.74, 0.20), "Difficult, 14 degrees"],
			[Color(0.80, 0.18, 0.16), "Too steep, over 26 degrees"]],
		"set_active": func(city: Node, on: bool) -> void: city.tools.aids.show_slope(on)})
