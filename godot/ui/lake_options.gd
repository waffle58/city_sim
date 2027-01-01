extends PanelContainer
## Lake tool options.

const Kit := preload("res://ui/ui_kit.gd")


func setup(tool: Node3D) -> void:
	var column := VBoxContainer.new()
	column.custom_minimum_size.x = 360
	column.add_theme_constant_override("separation", 6)
	add_child(column)
	column.add_child(Kit.label("LAKE", "SectionLabel"))
	column.add_child(Kit.slider_row("Water level", 0.05, 1.0, 0.05, tool.fill,
		func(value: float) -> String: return "%d %%" % roundi(value * 100.0),
		func(value: float) -> void: tool.set_option("fill", value), 110))
