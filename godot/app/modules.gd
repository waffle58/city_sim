extends RefCounted
## The features in the interface, one entry each. Removing an entry removes the
## feature from the toolbar or statistics strip.

const RoadOptions := preload("res://ui/road_options.gd")
const RoadTypeEditor := preload("res://ui/road_type_editor.gd")
const LakeOptions := preload("res://ui/lake_options.gd")
const TerrainOptions := preload("res://ui/terrain_options.gd")
const PhotoMode := preload("res://ui/photo/photo_mode.gd")
## Map views; each registers its own overlay.
const VIEWS: Array[Script] = [
	preload("res://ui/views/topography_view.gd"),
	preload("res://ui/views/contours_view.gd"),
	preload("res://ui/views/slope_view.gd"),
	preload("res://ui/views/wind_view.gd"),
	preload("res://ui/views/water_flow_view.gd"),
	preload("res://ui/views/road_grade_view.gd"),
	preload("res://ui/views/water_depth_view.gd"),
]


static func register() -> void:
	UiRegistry.add_tool("select", {"icon": "select", "title": "Select and move", "tooltip": "Select and move  (V)", "order": 0})
	UiRegistry.add_tool("road", {"icon": "road", "title": "Roads", "tooltip": "Roads  (R)", "order": 10,
		"options_panel": _road_options})
	UiRegistry.add_tool("terrain", {"icon": "terrain", "title": "Terrain", "tooltip": "Terrain  (T)", "order": 20,
		"options_panel": _terrain_options})
	UiRegistry.add_tool("lake", {"icon": "lake", "title": "Lakes", "tooltip": "Lakes", "order": 30,
		"options_panel": _lake_options})
	UiRegistry.add_tool("bulldoze", {"icon": "bulldoze", "title": "Bulldoze", "tooltip": "Bulldoze  (B)", "order": 90})
	UiRegistry.add_stat("population", {"icon": "people", "title": "Population", "order": 0,
		"value": func(city: Node) -> String: return str(city.bridge.get_civ_count())})

	PhotoMode.register()

	for view: Script in VIEWS:
		view.register()


static func _road_options(city: Node, ui: CanvasLayer) -> Control:
	var editor := RoadTypeEditor.new()
	ui.add_panel(editor)
	editor.setup(city.tools.tools["road"])
	var panel := RoadOptions.new()
	panel.setup(city.tools.tools["road"], editor)
	return panel


static func _lake_options(city: Node, _ui: CanvasLayer) -> Control:
	var panel := LakeOptions.new()
	panel.setup(city.tools.tools["lake"])
	return panel


static func _terrain_options(city: Node, _ui: CanvasLayer) -> Control:
	var panel := TerrainOptions.new()
	panel.setup(city.tools.tools["terrain"])
	return panel
