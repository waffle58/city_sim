extends PanelContainer
## Details of whatever the select tool has picked, with the actions that fit it.

const Kit := preload("res://ui/ui_kit.gd")

var _tool: Node3D
var _body: VBoxContainer


func setup(tool: Node3D) -> void:
	_tool = tool
	_body = VBoxContainer.new()
	_body.custom_minimum_size.x = 260
	_body.add_theme_constant_override("separation", 8)
	add_child(_body)
	visible = false
	_tool.selection_changed.connect(_show)


func _show(info: Dictionary) -> void:
	visible = not info.is_empty()
	for child in _body.get_children():
		_body.remove_child(child)
		child.queue_free()
	if info.is_empty():
		return
	match info["kind"]:
		"segment":
			_title("Road")
			_fact("Length", "%.0f m" % info["length"])
			_fact("Steepest grade", "%.1f %%" % (info["grade"] * 100.0))
			_body.add_child(_profile_menu())
			_body.add_child(Kit.button("Split in the middle", _tool.split_selected))
			_body.add_child(Kit.button("Delete", _tool.delete_selection, "DangerButton"))
		"node":
			_title("Junction" if info["roads"] > 2 else ("Bend" if info["roads"] == 2 else "Road end"))
			_fact("Roads meeting", str(info["roads"]))
			_body.add_child(Kit.button("Delete with its roads", _tool.delete_selection, "DangerButton"))
		"many":
			_title("%d items" % info["count"])
			_body.add_child(_profile_menu())
			_body.add_child(Kit.button("Delete all", _tool.delete_selection, "DangerButton"))
		"citizen":
			_title("%s %s" % [info.get("given_name", ""), info.get("surname", "")])
			_fact("Status", "Alive" if info.get("alive", false) else "Dead")
			_fact("Born here", "Yes" if info.get("native_born", false) else "No")
			if info.get("birth_surname", "") != info.get("surname", ""):
				_fact("Birth name", info["birth_surname"])
	reset_size()


func _title(text: String) -> void:
	_body.add_child(Kit.label(text, "Heading"))


func _fact(name_text: String, value: String) -> void:
	var row := HBoxContainer.new()
	var caption := Kit.label(name_text, "Caption")
	caption.size_flags_horizontal = SIZE_EXPAND_FILL
	row.add_child(caption)
	row.add_child(Kit.label(value))
	_body.add_child(row)


func _profile_menu() -> Control:
	var menu := MenuButton.new()
	menu.text = "Change road type"
	menu.flat = false
	menu.custom_minimum_size.y = 38
	for profile: Dictionary in _tool.bridge.get_road_profiles():
		menu.get_popup().add_item(profile["name"], int(profile["id"]))
	menu.get_popup().id_pressed.connect(_tool.set_profile)
	return menu
