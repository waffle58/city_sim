extends RefCounted
## The features in the interface, one entry each. Removing an entry removes the
## feature from the toolbar or statistics strip.

const RoadOptions := preload("res://ui/road_options.gd")
const RoadTypeEditor := preload("res://ui/road_type_editor.gd")
const TerrainOptions := preload("res://ui/terrain_options.gd")


static func register() -> void:
	UiRegistry.add_tool("select", {"icon": "select", "title": "Select and move", "tooltip": "Select and move  (V)", "order": 0})
	UiRegistry.add_tool("road", {"icon": "road", "title": "Roads", "tooltip": "Roads  (R)", "order": 10,
		"options_panel": _road_options})
	UiRegistry.add_tool("terrain", {"icon": "terrain", "title": "Terrain", "tooltip": "Terrain  (T)", "order": 20,
		"options_panel": _terrain_options})
	UiRegistry.add_tool("bulldoze", {"icon": "bulldoze", "title": "Bulldoze", "tooltip": "Bulldoze  (B)", "order": 90})
	UiRegistry.add_stat("population", {"icon": "people", "title": "Population", "order": 0,
		"value": func(city: Node) -> String: return str(city.bridge.get_civ_count())})

	UiRegistry.add_overlay("contours", {"icon": "contours", "title": "Contours", "order": 0, "combines": true,
		"legend": [[Color(1.0, 0.95, 0.82), "Height lines every 5 m"]],
		"set_active": func(city: Node, on: bool) -> void: city.tools.aids.show_contours(on)})
	UiRegistry.add_overlay("slope", {"icon": "slope", "title": "Slope", "order": 10, "combines": false,
		"legend": [[Color(0.25, 0.70, 0.35), "Easy, under 6 degrees"], [Color(0.93, 0.74, 0.20), "Difficult, 14 degrees"],
			[Color(0.80, 0.18, 0.16), "Too steep, over 26 degrees"]],
		"set_active": func(city: Node, on: bool) -> void: city.tools.aids.show_slope(on)})


static func _road_options(city: Node, ui: CanvasLayer) -> Control:
	var editor := RoadTypeEditor.new()
	ui.add_panel(editor)
	editor.setup(city.tools.tools["road"])
	var panel := RoadOptions.new()
	panel.setup(city.tools.tools["road"], editor)
	return panel


static func _terrain_options(city: Node, _ui: CanvasLayer) -> Control:
	var panel := TerrainOptions.new()
	panel.setup(city.tools.tools["terrain"])
	return panel
