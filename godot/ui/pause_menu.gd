extends Control
## Menu over the running city: resume, save, settings, leave.

const Kit := preload("res://ui/ui_kit.gd")
const SettingsPanel := preload("res://ui/settings_panel.gd")

var _main: Node3D
var _ui: CanvasLayer
var _speed_before := 1
var _buttons: PanelContainer
var _settings: PanelContainer


func setup(main: Node3D, ui: CanvasLayer) -> void:
	_main = main
	_ui = ui
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	visible = false
	var shade := ColorRect.new()
	shade.color = Color(0.03, 0.05, 0.07, 0.55)
	shade.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(shade)
	var center := CenterContainer.new()
	center.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(center)

	_buttons = PanelContainer.new()
	center.add_child(_buttons)
	var column := VBoxContainer.new()
	column.custom_minimum_size.x = 300
	_buttons.add_child(Kit.margin(column, 12))
	column.add_child(Kit.label("Paused", "Heading"))
	column.add_child(Kit.button("Resume", close, "PrimaryButton"))
	column.add_child(Kit.button("Save city", _ui.save))
	column.add_child(Kit.button("Settings", _show_settings.bind(true)))
	column.add_child(HSeparator.new())
	column.add_child(Kit.button("Save and exit to menu", _save_and_exit))
	column.add_child(Kit.button("Exit without saving", _main.exit_to_menu, "DangerButton"))

	_settings = PanelContainer.new()
	center.add_child(_settings)
	var page := VBoxContainer.new()
	page.custom_minimum_size.x = 600
	_settings.add_child(Kit.margin(page, 12))
	page.add_child(Kit.label("Settings", "Heading"))
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.custom_minimum_size.y = 500
	page.add_child(scroll)
	var settings := SettingsPanel.new()
	settings.size_flags_horizontal = SIZE_EXPAND_FILL
	scroll.add_child(settings)
	page.add_child(Kit.button("Developer panel", func() -> void:
		_ui.dev_overlay.visible = not _ui.dev_overlay.visible
		close()))
	page.add_child(Kit.button("Back", _show_settings.bind(false), "PrimaryButton"))


func open() -> void:
	if visible:
		return
	_speed_before = _main.speed_step()
	_main.set_speed_step(0)
	_show_settings(false)
	visible = true


func close() -> void:
	visible = false
	_main.set_speed_step(_speed_before)


func _show_settings(on: bool) -> void:
	_settings.visible = on
	_buttons.visible = not on


func _save_and_exit() -> void:
	if _main.save_city():
		_main.exit_to_menu()
	else:
		_ui.show_notice("The city could not be saved")


## Everything stops here while the menu is open, including tool and speed keys.
func _input(event: InputEvent) -> void:
	if not visible or not event is InputEventKey:
		return
	if event.pressed and not event.echo and event.keycode == KEY_ESCAPE:
		if _settings.visible:
			_show_settings(false)
		else:
			close()
	get_viewport().set_input_as_handled()
