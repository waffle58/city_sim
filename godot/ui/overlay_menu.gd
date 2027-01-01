extends VBoxContainer
## The map views list with the legends of those shown, opened from the rail.

signal opened

const Kit := preload("res://ui/ui_kit.gd")

var _city: Node
var _toggle: Button
var _list: PanelContainer
var _rows: VBoxContainer
var _buttons := {}
var _active := {}


## The button for the tool rail; call before setup.
func make_toggle() -> Button:
	_toggle = Kit.icon_button("overlays", "Map views")
	Kit.caption_button(_toggle, "Views")
	_toggle.toggle_mode = true
	_toggle.toggled.connect(func(on: bool) -> void:
		_list.visible = on
		if on:
			opened.emit())
	return _toggle


func setup(city: Node) -> void:
	_city = city
	mouse_filter = MOUSE_FILTER_IGNORE
	_list = PanelContainer.new()
	_list.theme_type_variation = "BarPanel"
	_list.visible = false
	add_child(_list)
	Kit.glass(_list)
	_rows = VBoxContainer.new()
	_rows.custom_minimum_size.x = 150
	_rows.add_theme_constant_override("separation", 2)
	_list.add_child(_rows)
	# A tool sets its own ground aids; the chosen overlays go back on after it.
	city.tools.tool_changed.connect(func(_name: String) -> void: _apply())
	for tool: Node in city.tools.tools.values():
		if tool.has_signal("options_changed"):
			tool.options_changed.connect(_apply)


func rebuild() -> void:
	for child in _rows.get_children():
		_rows.remove_child(child)
		child.queue_free()
	_buttons.clear()
	for id: String in _active.keys():
		if not UiRegistry.overlays.has(id):
			_active.erase(id)
	_toggle.visible = not UiRegistry.overlays.is_empty()
	for id: String in UiRegistry.sorted(UiRegistry.overlays):
		var info: Dictionary = UiRegistry.overlays[id]
		var button := Kit.button(info["title"], func() -> void: _switch(id))
		button.icon = Kit.icon(info["icon"])
		button.expand_icon = true
		button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		button.toggle_mode = true
		button.button_pressed = _active.has(id)
		button.focus_mode = FOCUS_NONE
		_rows.add_child(button)
		_buttons[id] = button
		var legend := VBoxContainer.new()
		legend.visible = _active.has(id)
		_rows.add_child(legend)
		button.set_meta("legend", legend)
		for entry: Array in info["legend"]:
			var line := HBoxContainer.new()
			var swatch := ColorRect.new()
			swatch.color = entry[0]
			swatch.custom_minimum_size = Vector2(11, 11)
			swatch.size_flags_vertical = SIZE_SHRINK_CENTER
			line.add_child(swatch)
			line.add_child(Kit.label(entry[1]))
			legend.add_child(line)


## One colour overlay at a time; those that combine stay.
func _switch(id: String) -> void:
	var on := not _active.has(id)
	if on and not UiRegistry.overlays[id]["combines"]:
		for other: String in _active.keys():
			if not UiRegistry.overlays[other]["combines"]:
				_show(other, false)
	_show(id, on)


func _show(id: String, on: bool) -> void:
	if on:
		_active[id] = true
	else:
		_active.erase(id)
	UiRegistry.overlays[id]["set_active"].call(_city, on)
	_buttons[id].set_pressed_no_signal(on)
	(_buttons[id].get_meta("legend") as Control).visible = on
	_list.reset_size()


func _apply() -> void:
	for id: String in _active:
		UiRegistry.overlays[id]["set_active"].call(_city, true)
