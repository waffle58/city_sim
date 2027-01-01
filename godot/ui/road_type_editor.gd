extends PanelContainer
## Road type editor: new, edit in place or duplicate, with a live cross-section.
## Each side has its own widths; the total width follows from the parts.

const Kit := preload("res://ui/ui_kit.gd")
const CrossSection := preload("res://ui/cross_section.gd")
const LINE_STYLES := ["none", "dashed", "solid", "double"]
const LINE_COLORS := ["white", "yellow"]
const SURFACES := ["asphalt", "concrete", "gravel", "dirt", "cobblestone"]
const DIRECTIONS := ["two_way", "one_way_a_to_b", "one_way_b_to_a"]
const DIRECTION_NAMES := ["Two-way", "One-way, drawn direction", "One-way, against it"]

var _tool: Node3D
## Type being edited in place, or -1 for a new one.
var _edited := -1
var _median := 0.0
var _filling := false

var _title: Label
var _section: CrossSection
var _width_label: Label
var _name: LineEdit
var _category: LineEdit
var _direction: OptionButton
var _ahead: SpinBox
var _back: SpinBox
var _lane_width: SpinBox
var _speed: SpinBox
var _mirror: CheckBox
var _sidewalk: SpinBox
var _shoulder: SpinBox
var _right_sidewalk: SpinBox
var _right_shoulder: SpinBox
var _surface: OptionButton
var _curb_height: SpinBox
var _curb_width: SpinBox
var _blend: SpinBox
var _offset: SpinBox
var _center_style: OptionButton
var _center_color: OptionButton
var _lane_style: OptionButton
var _lane_color: OptionButton
var _edge_color: OptionButton
var _problem: Label
var _save: Button
var _add: Button
var _actions: HBoxContainer
var _confirm: VBoxContainer


func setup(tool: Node3D) -> void:
	_tool = tool
	visible = false
	var body := VBoxContainer.new()
	body.custom_minimum_size.x = 330
	body.add_theme_constant_override("separation", 3)
	add_child(body)
	_title = Kit.label("", "Heading")
	body.add_child(_title)
	_section = CrossSection.new()
	_section.labels = true
	_section.custom_minimum_size.y = 58
	body.add_child(_section)
	_width_label = Kit.label("", "Caption")
	_width_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	body.add_child(_width_label)

	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.custom_minimum_size.y = 120
	body.add_child(scroll)
	var form := VBoxContainer.new()
	form.size_flags_horizontal = SIZE_EXPAND_FILL
	form.add_theme_constant_override("separation", 3)
	scroll.add_child(Kit.beside_bar(form))

	_name = _text(form, "Name", "Name")
	_category = _text(form, "Category", "Custom")
	form.add_child(Kit.label("LANES", "SectionLabel"))
	_direction = _choice(form, "Direction", DIRECTION_NAMES)
	_ahead = _field(form, "Lanes ahead", 0, 16, 1, 1)
	_back = _field(form, "Lanes back", 0, 16, 1, 1)
	_lane_width = _field(form, "Lane width", 2.0, 6.0, 0.01, 3.25, " m")
	_speed = _field(form, "Speed limit", 5, 200, 1, 50, " km/h")

	form.add_child(Kit.label("SIDES", "SectionLabel"))
	_mirror = CheckBox.new()
	_mirror.text = "Mirror sides"
	_mirror.button_pressed = true
	_mirror.focus_mode = FOCUS_NONE
	_mirror.toggled.connect(func(_on: bool) -> void: _preview())
	form.add_child(_mirror)
	_sidewalk = _field(form, "Left sidewalk", 0, 12, 0.01, 1.5, " m")
	_shoulder = _field(form, "Left shoulder", 0, 8, 0.01, 0.25, " m")
	_right_sidewalk = _field(form, "Right sidewalk", 0, 12, 0.01, 1.5, " m")
	_right_shoulder = _field(form, "Right shoulder", 0, 8, 0.01, 0.25, " m")

	form.add_child(Kit.label("SURFACE AND EDGES", "SectionLabel"))
	_surface = _choice(form, "Surface", _names(SURFACES))
	_curb_height = _field(form, "Curb height", 0, 0.5, 0.01, 0.15, " m")
	_curb_width = _field(form, "Curb width", 0, 1, 0.01, 0.15, " m")
	_blend = _field(form, "Terrain blend", 0, 20, 0.1, 1.5, " m")
	_offset = _field(form, "Height offset", -10, 20, 0.01, 0.0, " m")

	form.add_child(Kit.label("MARKINGS", "SectionLabel"))
	_center_style = _choice(form, "Centre line", _names(LINE_STYLES))
	_center_color = _choice(form, "Centre colour", _names(LINE_COLORS))
	_lane_style = _choice(form, "Lane lines", _names(LINE_STYLES))
	_lane_color = _choice(form, "Lane colour", _names(LINE_COLORS))
	_edge_color = _choice(form, "Edge line colour", _names(LINE_COLORS))

	_problem = Kit.wrapped("")
	_problem.add_theme_color_override("font_color", Color(1.0, 0.76, 0.42))
	body.add_child(_problem)
	_actions = HBoxContainer.new()
	body.add_child(_actions)
	_save = Kit.button("Save", save, "PrimaryButton")
	_save.size_flags_horizontal = SIZE_EXPAND_FILL
	_actions.add_child(_save)
	_add = Kit.button("Save as new", create)
	_add.size_flags_horizontal = SIZE_EXPAND_FILL
	_actions.add_child(_add)
	_actions.add_child(Kit.button("Close", hide))
	_confirm = VBoxContainer.new()
	body.add_child(_confirm)
	_confirm.add_child(Kit.wrapped("Roads already built with this type would change too."))
	var answers := HBoxContainer.new()
	_confirm.add_child(answers)
	for entry: Array in [["Update all roads", _update, "PrimaryButton"], ["Save as new", create, ""],
			["Back", _ask.bind(false), ""]]:
		var button := Kit.button(entry[0], entry[1], entry[2])
		button.size_flags_horizontal = SIZE_EXPAND_FILL
		answers.add_child(button)
	_defaults()


func open_new() -> void:
	_defaults()
	show()


## Edit in place: saving changes every road of this type.
func open_edit(profile: Dictionary) -> void:
	_fill(profile)
	_edited = int(profile["id"])
	_title.text = "Edit road type"
	_preview()
	show()


func open_duplicate(profile: Dictionary) -> void:
	_fill(profile)
	_name.text = ("%s copy" % profile["name"]).left(_name.max_length)
	_title.text = "Copy of " + profile["name"]
	_preview()
	show()


func _defaults() -> void:
	_fill({
		"name": "", "category": "Custom", "direction": "two_way", "left_lanes": 1, "right_lanes": 1,
		"lane_width": 3.25, "speed_limit": 50.0 / 3.6, "surface": "asphalt",
		"left_sidewalk_width": 1.5, "right_sidewalk_width": 1.5,
		"left_shoulder_width": 0.25, "right_shoulder_width": 0.25, "median_width": 0.0,
		"curb_height": 0.15, "curb_width": 0.15, "terrain_blend_width": 1.5, "terrain_offset": 0.0,
		"center_marking_style": "dashed", "center_marking_color": "yellow",
		"lane_marking_style": "dashed", "lane_marking_color": "white", "edge_marking_color": "white",
	})
	_title.text = "New road type"
	_preview()


func _fill(profile: Dictionary) -> void:
	_filling = true
	_edited = -1
	_median = profile["median_width"]
	_name.text = profile["name"]
	_category.text = profile["category"]
	_direction.selected = DIRECTIONS.find(profile["direction"])
	_back.value = profile["left_lanes"]
	_ahead.value = profile["right_lanes"]
	_lane_width.value = profile["lane_width"]
	_speed.value = roundf(profile["speed_limit"] * 3.6)
	_sidewalk.value = profile["left_sidewalk_width"]
	_shoulder.value = profile["left_shoulder_width"]
	_right_sidewalk.value = profile["right_sidewalk_width"]
	_right_shoulder.value = profile["right_shoulder_width"]
	_mirror.button_pressed = is_equal_approx(_sidewalk.value, _right_sidewalk.value) \
		and is_equal_approx(_shoulder.value, _right_shoulder.value)
	_select(_surface, SURFACES, profile["surface"])
	_curb_height.value = profile["curb_height"]
	_curb_width.value = profile["curb_width"]
	_blend.value = profile["terrain_blend_width"]
	_offset.value = profile["terrain_offset"]
	_select(_center_style, LINE_STYLES, profile["center_marking_style"])
	_select(_center_color, LINE_COLORS, profile["center_marking_color"])
	_select(_lane_style, LINE_STYLES, profile["lane_marking_style"])
	_select(_lane_color, LINE_COLORS, profile["lane_marking_color"])
	_select(_edge_color, LINE_COLORS, profile["edge_marking_color"])
	_filling = false


## A value this form does not list (from an older save) is kept, not replaced.
func _select(box: OptionButton, values: Array, value: String) -> void:
	while box.item_count > values.size():
		box.remove_item(box.item_count - 1)
	var index := values.find(value)
	if index < 0:
		box.add_item(value.capitalize())
		box.set_item_metadata(box.item_count - 1, value)
		index = box.item_count - 1
	box.selected = index


func _value(box: OptionButton, values: Array) -> String:
	return values[box.selected] if box.selected < values.size() else box.get_item_metadata(box.selected)


func _names(values: Array) -> Array:
	return values.map(func(value: String) -> String: return value.capitalize())


func _text(form: VBoxContainer, text: String, placeholder: String) -> LineEdit:
	var edit := LineEdit.new()
	edit.placeholder_text = placeholder
	edit.max_length = 32
	form.add_child(Kit.row(text, edit, 160))
	return edit


func _choice(form: VBoxContainer, text: String, names: Array) -> OptionButton:
	var box := Kit.options(names, 0, func(_index: int) -> void: _preview())
	form.add_child(Kit.row(text, box, 160))
	return box


func _field(form: VBoxContainer, text: String, low: float, high: float, step: float, value: float, suffix := "") -> SpinBox:
	var spin := Kit.spin(low, high, step, value, suffix)
	spin.value_changed.connect(func(_value: float) -> void: _preview())
	form.add_child(Kit.row(text, spin, 160))
	return spin


## Everything the bridge takes, read from the form.
func _profile() -> Dictionary:
	var direction: String = DIRECTIONS[_direction.selected]
	var back := 0 if direction == "one_way_a_to_b" else int(_back.value)
	var ahead := 0 if direction == "one_way_b_to_a" else int(_ahead.value)
	var walk := Vector2(_sidewalk.value, _sidewalk.value if _mirror.button_pressed else _right_sidewalk.value)
	var shoulder := Vector2(_shoulder.value, _shoulder.value if _mirror.button_pressed else _right_shoulder.value)
	return {
		"width": (ahead + back) * _lane_width.value + walk.x + walk.y + shoulder.x + shoulder.y + _median,
		"lanes": ahead + back, "left_lanes": back, "right_lanes": ahead, "direction": direction,
		"lane_width": _lane_width.value, "sidewalks": walk, "shoulders": shoulder,
		"left_sidewalk_width": walk.x, "right_sidewalk_width": walk.y,
		"left_shoulder_width": shoulder.x, "right_shoulder_width": shoulder.y,
		"center_marking_style": _value(_center_style, LINE_STYLES),
		"center_marking_color": _value(_center_color, LINE_COLORS),
	}


func _preview() -> void:
	if _filling or _problem == null:
		return
	var profile := _profile()
	var mirrored := _mirror.button_pressed
	_back.get_parent().visible = profile["direction"] != "one_way_a_to_b"
	_ahead.get_parent().visible = profile["direction"] != "one_way_b_to_a"
	_right_sidewalk.get_parent().visible = not mirrored
	_right_shoulder.get_parent().visible = not mirrored
	(_sidewalk.get_parent().get_child(0) as Label).text = "Sidewalks" if mirrored else "Left sidewalk"
	(_shoulder.get_parent().get_child(0) as Label).text = "Shoulders" if mirrored else "Left shoulder"
	_section.profile = profile
	_section.queue_redraw()
	_width_label.text = "%.1f m wide" % profile["width"]
	_problem.text = "Add at least one lane." if profile["lanes"] == 0 else ""
	if profile["lanes"] > 32:
		_problem.text = "Too many lanes: %d, limit 32." % profile["lanes"]
	_problem.visible = _problem.text != ""
	_save.visible = _edited >= 0
	_add.text = "Save as new" if _edited >= 0 else "Add"
	_add.theme_type_variation = "" if _edited >= 0 else "PrimaryButton"
	_save.disabled = _problem.visible
	_add.disabled = _problem.visible
	_ask(false)


func _ask(on: bool) -> void:
	_confirm.visible = on
	_actions.visible = not on


func save() -> void:
	if _tool.bridge.get_road_profile_usage(_edited) > 0:
		_ask(true)
	else:
		_update()


func _update() -> void:
	_store(_edited)


## Adds the form as a new road type and chooses it.
func create() -> void:
	_store(-1)


func _store(id: int) -> void:
	var profile := _profile()
	var title := _name.text.strip_edges()
	if title.is_empty():
		title = "Custom %d-lane" % profile["lanes"]
	var category := _category.text.strip_edges()
	var values := [title, category if not category.is_empty() else "Custom", profile["width"],
		profile["left_lanes"], profile["right_lanes"], profile["direction"], _speed.value / 3.6,
		_value(_surface, SURFACES), profile["sidewalks"], profile["shoulders"],
		PackedStringArray([profile["center_marking_style"], profile["center_marking_color"],
			_value(_lane_style, LINE_STYLES), _value(_lane_color, LINE_COLORS), _value(_edge_color, LINE_COLORS)]),
		Vector2(_curb_height.value, _curb_width.value), Vector2(_blend.value, _offset.value)]
	var ok: bool
	if id < 0:
		id = _tool.bridge.callv("create_road_profile", values)
		ok = id >= 0
	else:
		ok = _tool.bridge.callv("update_road_profile", [id] + values)
	if not ok:
		_ask(false)
		_tool.manager.notice.emit("This road type is not valid")
		return
	hide()
	_tool.reload_profiles()
	_tool.set_profile(id)


func delete_selected() -> void:
	if _tool.bridge.delete_road_profile(_tool.profile_id):
		hide()
		_tool.reload_profiles()
		_tool.set_profile(0)
	else:
		_tool.manager.notice.emit("Roads of this type still exist")
