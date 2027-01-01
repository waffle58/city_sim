extends PanelContainer
## River tool options: draw or remove, ready sizes, width and depth.

const Kit := preload("res://ui/ui_kit.gd")
const SIZES := [["Creek", 3.0, 0.8], ["Stream", 8.0, 1.2], ["River", 30.0, 3.0], ["Wide", 70.0, 5.0]]

var _tool: Node3D
var _draw: Button
var _remove: Button
var _width: HSlider
var _depth: HSlider


func setup(tool: Node3D) -> void:
	_tool = tool
	var column := VBoxContainer.new()
	column.custom_minimum_size.x = 360
	column.add_theme_constant_override("separation", 6)
	add_child(column)
	column.add_child(Kit.label("RIVER", "SectionLabel"))
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 4)
	column.add_child(row)
	_draw = Kit.button("Draw", func() -> void: _tool.set_option("removing", false))
	_remove = Kit.button("Remove", func() -> void: _tool.set_option("removing", true))
	for button: Button in [_draw, _remove]:
		button.toggle_mode = true
		row.add_child(button)
	row.add_child(VSeparator.new())
	for size: Array in SIZES:
		row.add_child(Kit.button(size[0], func() -> void:
			_tool.set_option("removing", false)
			_tool.set_option("depth", size[2])
			_tool.set_option("width", size[1])))
	# Logarithmic, so that creeks are as easy to set as wide rivers.
	var width_row := Kit.slider_row("Width", log(_tool.MIN_WIDTH), log(_tool.MAX_WIDTH), 0.01, log(_tool.width),
		func(value: float) -> String: return "%d m" % roundi(exp(value)),
		func(value: float) -> void:
			if not is_equal_approx(value, log(_tool.width)):
				_tool.set_option("width", exp(value)), 70)
	_width = width_row.get_meta("slider")
	column.add_child(width_row)
	var depth_row := Kit.slider_row("Depth", _tool.MIN_DEPTH, _tool.MAX_DEPTH, 0.1, _tool.depth,
		func(value: float) -> String: return "%.1f m" % value,
		func(value: float) -> void:
			if not is_equal_approx(value, _tool.depth):
				_tool.set_option("depth", value), 70)
	_depth = depth_row.get_meta("slider")
	column.add_child(depth_row)
	_tool.options_changed.connect(_show)
	_show()


func _show() -> void:
	_draw.set_pressed_no_signal(not _tool.removing)
	_remove.set_pressed_no_signal(_tool.removing)
	_width.value = log(_tool.width)
	_depth.value = _tool.depth
