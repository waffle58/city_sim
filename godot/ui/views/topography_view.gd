extends RefCounted
## Map view: height tint with contour lines.


static func register() -> void:
	UiRegistry.add_overlay("topography", {"icon": "contours", "title": "Topography", "order": 0, "combines": false,
		"legend": [[Color(0.20, 0.50, 0.28), "Low ground"], [Color(0.82, 0.72, 0.38), "Hills, 150 m"],
			[Color(0.55, 0.34, 0.22), "Mountains, 400 m"], [Color(0.95, 0.95, 0.95), "Peaks, 800 m and up"]],
		"set_active": func(city: Node, on: bool) -> void: city.tools.aids.show_topography(on, city.bridge.get_terrain_water_level())})
