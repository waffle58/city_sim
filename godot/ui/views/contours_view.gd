extends RefCounted
## Map view: contour lines, alone or over another view.


static func register() -> void:
	UiRegistry.add_overlay("contours", {"icon": "contours", "title": "Contours", "order": 5, "combines": true,
		"legend": [[Color(1.0, 0.95, 0.82), "Height lines every 5 m"]],
		"set_active": func(city: Node, on: bool) -> void: city.tools.aids.show_contours(on)})
