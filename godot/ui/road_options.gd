extends PanelContainer
## Road tool options: shape, snapping and the road type to build.

const Kit := preload("res://ui/ui_kit.gd")
const CrossSection := preload("res://ui/cross_section.gd")
const RoadTypeEditor := preload("res://ui/road_type_editor.gd")

const MODES := [
	["straight", "Straight"], ["curve", "Curve: start, bend, end"],
	["cubic", "Double curve: start, two bends, end"], ["freeform", "Continuous: smooth sections, click by click"],
]
const GRID_SIZES := [5.0, 10.0, 20.0, 40.0]
const CARD_WIDTH := 118.0
const BUILT_IN_TYPES := 4

var _tool: Node3D
var _mode_buttons: Array[Button] = []
var _profile_cards := {}
var _grid_size: OptionButton
var _elevation: Label
var _cards: HBoxContainer
var _scroll: ScrollContainer
var _delete: Button
var _tabs: TabBar
## Category shown; empty shows every type.
var _category := ""
var _editor: RoadTypeEditor


func setup(tool: Node3D, editor: RoadTypeEditor) -> void:
	_tool = tool
	_editor = editor
	var columns := HBoxContainer.new()
	columns.add_theme_constant_override("separation", 10)
	add_child(columns)

	var left := VBoxContainer.new()
	left.add_theme_constant_override("separation", 3)
	columns.add_child(left)
	left.add_child(Kit.label("SHAPE", "SectionLabel"))
	var modes := HBoxContainer.new()
	modes.add_theme_constant_override("separation", 4)
	left.add_child(modes)
	for index in MODES.size():
		var button := Kit.icon_button(MODES[index][0], MODES[index][1], 30)
		button.toggle_mode = true
		button.pressed.connect(func() -> void: _tool.set_mode(index))
		modes.add_child(button)
		_mode_buttons.append(button)
	left.add_child(Kit.label("SNAP TO", "SectionLabel"))
	var snaps := HBoxContainer.new()
	snaps.add_theme_constant_override("separation", 4)
	left.add_child(snaps)
	for entry: Array in [["snap", "snap_to_roads", "Roads and junctions"],
			["angle", "snap_to_angles", "15° angles and 5 m lengths"], ["grid", "snap_to_grid", "Map grid"]]:
		var button := Kit.icon_button(entry[0], entry[2], 30)
		button.toggle_mode = true
		button.button_pressed = _tool.get(entry[1])
		button.toggled.connect(func(on: bool) -> void: _tool.set_option(entry[1], on))
		snaps.add_child(button)
	_grid_size = Kit.options(GRID_SIZES.map(func(size: float) -> String: return "%d m" % int(size)),
		GRID_SIZES.find(_tool.grid_size), func(index: int) -> void: _tool.set_option("grid_size", GRID_SIZES[index]))
	_grid_size.tooltip_text = "Grid spacing"
	snaps.add_child(_grid_size)

	left.add_child(Kit.label("ELEVATION", "SectionLabel"))
	var heights := HBoxContainer.new()
	heights.add_theme_constant_override("separation", 8)
	left.add_child(heights)
	var lower := Button.new()
	var raise := Button.new()
	_elevation = Kit.label("")
	_elevation.custom_minimum_size.x = 52
	_elevation.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	for entry: Array in [[lower, "-", "Lower the road", -1], [raise, "+", "Raise the road: embankment, then bridge", 1]]:
		var button: Button = entry[0]
		button.text = entry[1]
		button.tooltip_text = entry[2]
		button.custom_minimum_size = Vector2(42, 30)
		button.focus_mode = FOCUS_NONE
		var steps: int = entry[3]
		button.pressed.connect(func() -> void: _tool.change_elevation(steps))
	heights.add_child(lower)
	heights.add_child(_elevation)
	heights.add_child(raise)

	columns.add_child(VSeparator.new())
	var right := VBoxContainer.new()
	right.add_theme_constant_override("separation", 3)
	columns.add_child(right)
	right.add_child(Kit.label("ROAD TYPE", "SectionLabel"))
	_tabs = TabBar.new()
	_tabs.focus_mode = FOCUS_NONE
	_tabs.tab_clicked.connect(func(index: int) -> void:
		_category = "" if index == 0 else _tabs.get_tab_title(index)
		_rebuild_cards.call_deferred())
	right.add_child(_tabs)
	var types := HBoxContainer.new()
	right.add_child(types)
	_scroll = ScrollContainer.new()
	_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	types.add_child(_scroll)
	_cards = HBoxContainer.new()
	_cards.add_theme_constant_override("separation", 3)
	_scroll.add_child(_cards)
	var manage := GridContainer.new()
	manage.columns = 2
	manage.size_flags_vertical = SIZE_SHRINK_CENTER
	types.add_child(manage)
	var add := Kit.icon_button("plus", "New road type", 30)
	add.pressed.connect(func() -> void: _editor.open_new())
	manage.add_child(add)
	var edit := Kit.icon_button("edit", "Edit this road type", 30)
	edit.pressed.connect(func() -> void: _editor.open_edit(_tool.profile()))
	manage.add_child(edit)
	var copy := Kit.icon_button("duplicate", "Duplicate this road type", 30)
	copy.pressed.connect(func() -> void: _editor.open_duplicate(_tool.profile()))
	manage.add_child(copy)
	_delete = Kit.icon_button("trash", "Delete this road type", 30)
	_delete.pressed.connect(_editor.delete_selected)
	manage.add_child(_delete)
	visibility_changed.connect(func() -> void:
		if not visible:
			_editor.hide())
	_tool.options_changed.connect(_refresh)
	_tool.profiles_changed.connect(_rebuild_cards)
	_rebuild_cards()


func _rebuild_cards() -> void:
	for card in _cards.get_children():
		_cards.remove_child(card)
		card.queue_free()
	_profile_cards.clear()
	var profiles: Array = _tool.bridge.get_road_profiles()
	var categories := PackedStringArray()
	for profile: Dictionary in profiles:
		if not categories.has(profile["category"]):
			categories.append(profile["category"])
	if not categories.has(_category):
		_category = ""
	_tabs.clear_tabs()
	_tabs.add_tab("All")
	for category in categories:
		_tabs.add_tab(category)
	_tabs.current_tab = categories.find(_category) + 1
	var shown := profiles.filter(func(profile: Dictionary) -> bool:
		return _category == "" or profile["category"] == _category)
	for profile: Dictionary in shown:
		_cards.add_child(_card(profile))
	# Five cards at most; the rest scroll.
	_scroll.custom_minimum_size = Vector2(minf(shown.size(), 5.0) * (CARD_WIDTH + 3.0) - 3.0, 84)
	reset_size()
	_refresh()


func _card(profile: Dictionary) -> Button:
	var id := int(profile["id"])
	var card := Button.new()
	card.toggle_mode = true
	card.theme_type_variation = "SaveRow"
	card.focus_mode = FOCUS_NONE
	card.custom_minimum_size = Vector2(CARD_WIDTH, 80)
	card.tooltip_text = "%s\n%.1f m wide, %d lanes, %d km/h" % [
		profile["name"], profile["width"], profile["lanes"], roundi(profile["speed_limit"] * 3.6)]
	card.pressed.connect(func() -> void: _tool.set_profile(id))
	var body := VBoxContainer.new()
	body.add_theme_constant_override("separation", 0)
	body.mouse_filter = MOUSE_FILTER_IGNORE
	var section := CrossSection.new()
	section.profile = profile
	section.custom_minimum_size.y = 30
	body.add_child(section)
	var title := Kit.label(profile["name"])
	title.add_theme_font_size_override("font_size", 12)
	title.clip_text = true
	title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	body.add_child(title)
	var facts := Kit.label("%d lanes  %.0f m" % [profile["lanes"], profile["width"]], "Caption")
	facts.add_theme_color_override("font_color", Color(0.95, 0.97, 1.0))
	facts.add_theme_font_size_override("font_size", 11)
	body.add_child(facts)
	var inset := Kit.margin(body, 5)
	inset.mouse_filter = MOUSE_FILTER_IGNORE
	inset.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	card.add_child(inset)
	_profile_cards[id] = card
	return card


func _refresh() -> void:
	for index in _mode_buttons.size():
		_mode_buttons[index].set_pressed_no_signal(index == _tool.mode)
	for id: int in _profile_cards:
		_profile_cards[id].set_pressed_no_signal(id == _tool.profile_id)
	_elevation.text = "Ground" if _tool.elevation == 0.0 else "%d m" % int(_tool.elevation)
	_grid_size.visible = _tool.snap_to_grid
	_delete.disabled = _tool.profile_id < BUILT_IN_TYPES
