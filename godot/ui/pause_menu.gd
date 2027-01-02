extends Control
## Menu over the running city: resume, save, settings, leave.

const Kit := preload("res://ui/ui_kit.gd")
const SettingsPanel := preload("res://ui/settings_panel.gd")

var _main: Node3D
var _ui: CanvasLayer
var _speed_before := 1
var _buttons: PanelContainer
var _settings: PanelContainer
var _quit: PanelContainer
var _save_as: PanelContainer
var _new_name: LineEdit
var _refusal: Label
var _question: Label
var _loss: Label
var _save_first: Button
var _drop: Button
## Whether the question is about quitting the game, not returning to the menu.
var _quits := false


func setup(main: Node3D, ui: CanvasLayer) -> void:
	_main = main
	_ui = ui
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	visible = false
	var shade := ColorRect.new()
	shade.color = Color(0.03, 0.05, 0.07, 0.3)
	shade.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(shade)
	# So the glass here frosts the dimmed city and interface, not the bare world.
	var copy := BackBufferCopy.new()
	copy.copy_mode = BackBufferCopy.COPY_MODE_VIEWPORT
	add_child(copy)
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
	column.add_child(Kit.button("Save as", _show_save_as))
	column.add_child(Kit.button("Settings", _show_settings.bind(true)))
	column.add_child(HSeparator.new())
	column.add_child(Kit.button("Save and exit to menu", _save_and_exit))
	column.add_child(Kit.button("Exit to menu", _leave.bind(false)))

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
	scroll.add_child(Kit.beside_bar(settings))
	page.add_child(Kit.button("Developer panel", func() -> void:
		_ui.dev_overlay.visible = not _ui.dev_overlay.visible
		close()))
	page.add_child(Kit.button("Back", _show_settings.bind(false), "PrimaryButton"))

	_quit = PanelContainer.new()
	center.add_child(_quit)
	var ask := VBoxContainer.new()
	ask.custom_minimum_size.x = 300
	_quit.add_child(Kit.margin(ask, 12))
	_question = Kit.label("", "Heading")
	ask.add_child(_question)
	_loss = Kit.wrapped("", "")
	ask.add_child(_loss)
	_save_first = Kit.button("", func() -> void:
		if _quits:
			_save_and_quit()
		else:
			_save_and_exit(), "PrimaryButton")
	ask.add_child(_save_first)
	_drop = Kit.button("", _go, "DangerButton")
	ask.add_child(_drop)
	ask.add_child(Kit.button("Cancel", _show_settings.bind(false)))
	_save_as = PanelContainer.new()
	center.add_child(_save_as)
	var naming := VBoxContainer.new()
	naming.custom_minimum_size.x = 340
	_save_as.add_child(Kit.margin(naming, 12))
	naming.add_child(Kit.label("Save as", "Heading"))
	_new_name = LineEdit.new()
	_new_name.max_length = 48
	_new_name.placeholder_text = "City name"
	_new_name.text_submitted.connect(func(_text: String) -> void: save_as())
	naming.add_child(_new_name)
	_refusal = Kit.wrapped("", "")
	naming.add_child(_refusal)
	naming.add_child(Kit.button("Save", save_as, "PrimaryButton"))
	naming.add_child(Kit.button("Cancel", _show_settings.bind(false)))
	for panel: PanelContainer in [_buttons, _settings, _quit, _save_as]:
		Kit.glass(panel)


## Shown when the window is closed with unsaved changes.
func ask_quit() -> void:
	open()
	_ask(true)


## To the menu or the desktop; asks first when that would lose something.
func _leave(quits: bool) -> void:
	if _main.has_unsaved_changes():
		_ask(quits)
	else:
		_quits = quits
		_go()


func _go() -> void:
	if _quits:
		get_tree().quit()
	else:
		_main.exit_to_menu()


func _ask(quits: bool) -> void:
	_quits = quits
	_question.text = "Quit the game?" if quits else "Exit to the menu?"
	var minutes: int = _main.minutes_since_save()
	var ago := "less than a minute ago" if minutes < 1 else ("1 minute ago" if minutes == 1 else "%d minutes ago" % minutes)
	_loss.text = "The city was opened or last saved %s. Changes since then are lost unless you save now. Autosaves every %d minutes stay." % [
		ago, roundi(_main.AUTOSAVE_SECONDS / 60.0)]
	_save_first.text = "Save and quit" if quits else "Save and exit"
	_drop.text = "Quit and lose those changes" if quits else "Exit and lose those changes"
	_settings.visible = false
	_buttons.visible = false
	_quit.visible = true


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


func _save_and_quit() -> void:
	if _main.save_city():
		get_tree().quit()
	else:
		_ui.show_notice("The city could not be saved")


func _show_save_as() -> void:
	_show_settings(false)
	_buttons.visible = false
	_save_as.visible = true
	_new_name.text = _main.city_name()
	_refusal.text = "The city as last saved under its old name is kept."
	_new_name.grab_focus()
	_new_name.select_all()


func save_as() -> void:
	var why: String = _main.save_city_as(_new_name.text.strip_edges())
	if why != "":
		_refusal.text = why
		return
	_show_settings(false)
	_ui.show_notice("Saved as %s" % _main.city_name())


func _show_settings(on: bool) -> void:
	_quit.visible = false
	_save_as.visible = false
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
		if _settings.visible or _quit.visible or _save_as.visible:
			_show_settings(false)
		else:
			close()
	elif _save_as.visible and _new_name.has_focus():
		return # Typing the name.
	get_viewport().set_input_as_handled()
