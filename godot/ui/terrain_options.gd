extends PanelContainer
## Terrain brush options.

const Kit := preload("res://ui/ui_kit.gd")
const MODES := [
	["raise", "Raise"], ["lower", "Lower"], ["smooth", "Smooth"],
	["flatten", "Flatten towards the height where the drag starts"],
	["level", "Level to a chosen height"],
]

var _tool: Node3D
var _buttons: Array[Button] = []
var _radius: HSlider
var _level_row: Control
var _level: SpinBox
var _sea := 0.0


func setup(tool: Node3D) -> void:
	_tool = tool
	_sea = maxf(tool.bridge.get_terrain_water_level(), 0.0)
	var columns := HBoxContainer.new()
	columns.add_theme_constant_override("separation", 10)
	add_child(columns)
	var left := VBoxContainer.new()
	left.add_theme_constant_override("separation", 3)
	columns.add_child(left)
	left.add_child(Kit.label("BRUSH", "SectionLabel"))
	var modes := HBoxContainer.new()
	modes.add_theme_constant_override("separation", 4)
	left.add_child(modes)
	for index in MODES.size():
		var button := Kit.icon_button(MODES[index][0], MODES[index][1], 32)
		button.toggle_mode = true
		button.pressed.connect(func() -> void: _tool.set_option("mode", index))
		modes.add_child(button)
		_buttons.append(button)
	var aids := HBoxContainer.new()
	left.add_child(aids)
	for entry: Array in [["Contours", "show_contours"], ["Slope", "show_slope"]]:
		var box := CheckBox.new()
		box.text = entry[0]
		box.focus_mode = FOCUS_NONE
		box.toggled.connect(func(on: bool) -> void: _tool.set_option(entry[1], on))
		aids.add_child(box)
	columns.add_child(VSeparator.new())
	var right := VBoxContainer.new()
	right.custom_minimum_size.x = 270
	right.add_theme_constant_override("separation", 3)
	columns.add_child(right)
	# The slider is logarithmic so small brushes stay easy to set.
	var size_row := Kit.slider_row("Size", log(_tool.MIN_RADIUS), log(_tool.MAX_RADIUS), 0.01, log(_tool.radius),
		func(value: float) -> String: return "%d m" % roundi(exp(value) * 2.0),
		func(value: float) -> void:
			if not is_equal_approx(value, log(_tool.radius)):
				_tool.set_option("radius", exp(value)), 64)
	_radius = size_row.get_meta("slider")
	right.add_child(size_row)
	right.add_child(Kit.slider_row("Strength", 0.05, 1.0, 0.05, _tool.strength,
		func(value: float) -> String: return "%d %%" % roundi(value * 100.0),
		func(value: float) -> void: _tool.set_option("strength", value), 64))
	_level = Kit.spin(-500.0, 2600.0, 0.5, _tool.level_height - _sea, " m")
	_level.value_changed.connect(func(value: float) -> void: _tool.set_option("level_height", value + _sea))
	_level_row = Kit.row("Height", _level, 64)
	right.add_child(_level_row)
	_tool.options_changed.connect(_refresh)
	_refresh()


func _refresh() -> void:
	for index in _buttons.size():
		_buttons[index].set_pressed_no_signal(index == _tool.mode)
	_radius.value = log(_tool.radius)
	_level_row.visible = _tool.mode == _tool.Mode.LEVEL
	_level.set_value_no_signal(_tool.level_height - _sea)
