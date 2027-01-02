extends RefCounted
## The features in the interface, one entry each. Removing an entry removes the
## feature from the toolbar or statistics strip.

const RoadOptions := preload("res://ui/road_options.gd")
const RoadTypeEditor := preload("res://ui/road_type_editor.gd")
const LakeOptions := preload("res://ui/lake_options.gd")
const RiverOptions := preload("res://ui/river_options.gd")
const TreeOptions := preload("res://ui/tree_options.gd")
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
	UiRegistry.add_tool("river", {"icon": "flow", "title": "Rivers", "tooltip": "Rivers, creeks and canals", "order": 31,
		"options_panel": _river_options})
	UiRegistry.add_tool("trees", {"icon": "trees", "title": "Trees", "tooltip": "Trees: plant and remove", "order": 40,
		"options_panel": _tree_options})
	UiRegistry.add_tool("bulldoze", {"icon": "bulldoze", "title": "Bulldoze", "tooltip": "Bulldoze  (B)", "order": 90,
		"group": "clear"})
	UiRegistry.add_stat("population", {"icon": "people", "title": "Population", "order": 0,
		"value": func(city: Node) -> String: return str(city.bridge.get_civ_count()),
		"trend": _population_change})
	# The simulation has no economy or demand yet: dashes, never made-up numbers.
	UiRegistry.add_stat("money", {"icon": "money", "title": "Money: not simulated yet", "order": 1,
		"value": func(_city: Node) -> String: return "-"})
	UiRegistry.add_stat("demand", {"icon": "demand", "title": "Demand (homes, shops, industry): not simulated yet",
		"order": 2, "widget": _demand_bars, "value": func(_city: Node) -> String: return "-"})

	UiRegistry.add_tool("recentre", {"group": "camera", "icon": "recentre", "title": "Recentre",
		"tooltip": "Recentre on the start area", "order": 94,
		"action": func(city: Node) -> void: city.recentre()})
	PhotoMode.register()

	for view: Script in VIEWS:
		view.register()


## People gained or lost since the game day began.
static var _day := -1
static var _at_day_start := 0


static func _population_change(city: Node) -> float:
	var count: int = city.bridge.get_civ_count()
	if city.day != _day or not city.has_meta("counted"):
		city.set_meta("counted", true)
		_day = city.day
		_at_day_start = count
	return float(count - _at_day_start)


## Three empty demand bars, labelled so colour is not the only cue.
static func _demand_bars(_city: Node) -> Control:
	var out := HBoxContainer.new()
	out.add_theme_constant_override("separation", 5)
	for letter: String in ["R", "C", "I"]:
		var label := Label.new()
		label.text = letter + " -"
		label.theme_type_variation = "Caption"
		out.add_child(label)
	return out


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


static func _river_options(city: Node, _ui: CanvasLayer) -> Control:
	var panel := RiverOptions.new()
	panel.setup(city.tools.tools["river"])
	return panel


static func _tree_options(city: Node, _ui: CanvasLayer) -> Control:
	var panel := TreeOptions.new()
	panel.setup(city.tools.tools["trees"])
	return panel


static func _terrain_options(city: Node, _ui: CanvasLayer) -> Control:
	var panel := TerrainOptions.new()
	panel.setup(city.tools.tools["terrain"])
	return panel
