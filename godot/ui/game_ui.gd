extends CanvasLayer
## In-game interface: status bar on top, tools at the bottom with the active
## tool's options above them, an inspector on the right and the pause menu.

const Kit := preload("res://ui/ui_kit.gd")
const Inspector := preload("res://ui/inspector.gd")
const PauseMenu := preload("res://ui/pause_menu.gd")
const DevOverlay := preload("res://ui/dev_overlay.gd")
const Modules := preload("res://app/modules.gd")
const OverlayMenu := preload("res://ui/overlay_menu.gd")

var main: Node3D
var tools: Node3D
var dev_overlay: Control
var pause_menu: Control

var _root: Control
var _stack: VBoxContainer
## Side panels kept between the top bar and the tool options.
var _panels: Array[Control] = []
var _tool_buttons := {}
var _speed_buttons: Array[Button] = []
var _undo_button: Button
var _options: Dictionary = {}
var _inspector: Control
var _clock: Label
var _toolbar: HBoxContainer
var _stats: HBoxContainer
var _stat_labels := {}
var _overlays: Control
var _stats_timer := 0.0
var _hint: Label
var _readout: PanelContainer
var _readout_label: Label
var _notice: PanelContainer
var _notice_label: Label
var _notice_tween: Tween


func setup(city: Node3D) -> void:
	main = city
	tools = city.tools
	_root = Control.new()
	_root.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_root)
	_build_top_bar()
	_build_stats()
	_build_bottom()
	_build_inspector()
	_build_readout()
	_build_notice()
	_overlays = OverlayMenu.new()
	_root.add_child(_overlays)
	_overlays.setup(main)
	_overlays.opened.connect(func() -> void:
		for panel in _panels:
			panel.hide())
	Modules.register()
	UiRegistry.changed.connect(_build_registered)
	_build_registered()
	dev_overlay = DevOverlay.new()
	_root.add_child(dev_overlay)
	dev_overlay.setup(main)
	pause_menu = PauseMenu.new()
	_root.add_child(pause_menu)
	pause_menu.setup(main, self)

	tools.tool_changed.connect(_on_tool_changed)
	tools.hint_changed.connect(func(text: String) -> void: _hint.text = text)
	tools.notice.connect(show_notice)
	tools.readout_changed.connect(_on_readout)
	tools.undo_changed.connect(_on_undo_changed)
	tools.escape_unused.connect(pause_menu.open)
	_on_tool_changed(tools.active_name)
	_on_undo_changed("")
	_refresh_status()


func _build_top_bar() -> void:
	var bar := PanelContainer.new()
	bar.theme_type_variation = "BarPanel"
	bar.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	bar.grow_horizontal = Control.GROW_DIRECTION_BOTH
	bar.offset_top = 10
	_root.add_child(bar)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 14)
	bar.add_child(row)
	var menu := Kit.icon_button("menu", "Menu  (Esc)", 34)
	menu.pressed.connect(func() -> void: pause_menu.open())
	row.add_child(menu)
	var city := Kit.label(main.city_name(), "Value")
	city.clip_text = true
	city.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	city.custom_minimum_size.x = clampf(city.get_theme_font("font", "Value").get_string_size(
		main.city_name(), HORIZONTAL_ALIGNMENT_LEFT, -1, 18).x + 4.0, 60.0, 260.0)
	row.add_child(city)
	row.add_child(VSeparator.new())
	var clock_row := HBoxContainer.new()
	clock_row.add_theme_constant_override("separation", 6)
	clock_row.add_child(Kit.icon_image("clock"))
	_clock = Kit.label("")
	_clock.custom_minimum_size.x = 104
	clock_row.add_child(_clock)
	row.add_child(clock_row)
	var speeds := HBoxContainer.new()
	speeds.add_theme_constant_override("separation", 2)
	for step in 4:
		var names := ["Pause  (Space)", "Normal speed  (1)", "Fast  (2)", "Fastest  (3)"]
		var button := Kit.icon_button("pause" if step == 0 else "speed%d" % step, names[step], 34)
		button.toggle_mode = true
		button.pressed.connect(func() -> void:
			main.set_speed_step(step)
			_refresh_status())
		speeds.add_child(button)
		_speed_buttons.append(button)
	row.add_child(speeds)


func _build_stats() -> void:
	var bar := PanelContainer.new()
	bar.theme_type_variation = "BarPanel"
	bar.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT)
	bar.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	bar.offset_top = 10
	bar.offset_left = -10
	bar.offset_right = -10
	_root.add_child(bar)
	_stats = HBoxContainer.new()
	_stats.add_theme_constant_override("separation", 14)
	bar.add_child(_stats)


func _build_bottom() -> void:
	var stack := VBoxContainer.new()
	_stack = stack
	stack.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM)
	stack.grow_horizontal = Control.GROW_DIRECTION_BOTH
	stack.grow_vertical = Control.GROW_DIRECTION_BEGIN
	stack.offset_bottom = -12
	stack.mouse_filter = Control.MOUSE_FILTER_IGNORE
	stack.add_theme_constant_override("separation", 8)
	_root.add_child(stack)
	_hint = Kit.label("", "Caption")
	_hint.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_hint.add_theme_color_override("font_color", Color(1, 1, 1, 0.9))
	var hint_panel := PanelContainer.new()
	hint_panel.theme_type_variation = "HintPanel"
	hint_panel.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	hint_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hint_panel.add_child(_hint)
	stack.add_child(hint_panel)
	var bar := PanelContainer.new()
	bar.theme_type_variation = "BarPanel"
	bar.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	stack.add_child(bar)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 6)
	bar.add_child(row)
	_toolbar = HBoxContainer.new()
	_toolbar.add_theme_constant_override("separation", 6)
	row.add_child(_toolbar)
	row.add_child(VSeparator.new())
	_undo_button = Kit.icon_button("undo", "Undo  (Ctrl+Z)", 52)
	Kit.caption_button(_undo_button, "Undo")
	_undo_button.pressed.connect(tools.undo)
	row.add_child(_undo_button)


## Toolbar, option panels and statistics, from whatever modules registered.
func _build_registered() -> void:
	for node: Node in _toolbar.get_children() + _stats.get_children() + _options.values() + _panels:
		node.get_parent().remove_child(node)
		node.queue_free()
	_tool_buttons.clear()
	_stat_labels.clear()
	_options.clear()
	_panels.clear()
	for id: String in UiRegistry.sorted(UiRegistry.tools):
		var info: Dictionary = UiRegistry.tools[id]
		var button := Kit.icon_button(info["icon"], info.get("tooltip", info["title"]), 52)
		Kit.caption_button(button, info["title"].get_slice(" ", 0))
		# An entry with an action runs it instead of selecting a tool.
		if info.has("action"):
			button.pressed.connect(info["action"].bind(main))
		else:
			button.toggle_mode = true
			button.pressed.connect(func() -> void:
				tools.use(id)
				_on_tool_changed(id))
		_toolbar.add_child(button)
		_tool_buttons[id] = button
		if info.has("options_panel"):
			var panel: Control = info["options_panel"].call(main, self)
			panel.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
			_stack.add_child(panel)
			# Between the hint and the toolbar.
			_stack.move_child(panel, _stack.get_child_count() - 2)
			_options[id] = panel
	for id: String in UiRegistry.sorted(UiRegistry.stats):
		var info: Dictionary = UiRegistry.stats[id]
		var box := HBoxContainer.new()
		box.add_theme_constant_override("separation", 6)
		box.tooltip_text = info["title"]
		box.add_child(Kit.icon_image(info["icon"]))
		var label := Kit.label("")
		label.custom_minimum_size.x = 48
		box.add_child(label)
		_stats.add_child(box)
		_stat_labels[id] = label
	_stats.get_parent().visible = not _stat_labels.is_empty()
	_overlays.rebuild()
	_stats_timer = 0.0
	_on_tool_changed(tools.active_name)


## For a module's side panel, such as an editor.
func add_panel(panel: Control) -> void:
	_root.add_child(panel)
	_panels.append(panel)


func _build_inspector() -> void:
	_inspector = Inspector.new()
	_inspector.set_anchors_and_offsets_preset(Control.PRESET_CENTER_RIGHT)
	_inspector.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	_inspector.grow_vertical = Control.GROW_DIRECTION_BOTH
	_inspector.offset_right = -14
	_root.add_child(_inspector)
	_inspector.setup(tools.tools["select"])


func _build_readout() -> void:
	_readout = PanelContainer.new()
	_readout.theme_type_variation = "BarPanel"
	_readout.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_readout.visible = false
	_root.add_child(_readout)
	_readout_label = Kit.label("")
	_readout.add_child(_readout_label)


func _build_notice() -> void:
	_notice = PanelContainer.new()
	_notice.theme_type_variation = "BarPanel"
	_notice.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_notice.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	_notice.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_notice.offset_top = 72
	_notice.visible = false
	_root.add_child(_notice)
	_notice_label = Kit.label("")
	_notice.add_child(_notice_label)


func show_notice(text: String) -> void:
	_notice_label.text = text
	_notice.visible = true
	_notice.modulate.a = 1.0
	_notice.reset_size()
	if _notice_tween != null:
		_notice_tween.kill()
	_notice_tween = create_tween()
	_notice_tween.tween_interval(2.2)
	_notice_tween.tween_property(_notice, "modulate:a", 0.0, 0.4)
	_notice_tween.tween_callback(_notice.hide)


func _on_tool_changed(tool_name: String) -> void:
	for key: String in _tool_buttons:
		_tool_buttons[key].set_pressed_no_signal(key == tool_name)
	for key: String in _options:
		_options[key].visible = key == tool_name


func _on_undo_changed(label: String) -> void:
	_undo_button.disabled = label == ""
	_undo_button.tooltip_text = "Undo %s  (Ctrl+Z)" % label if label != "" else "Nothing to undo"


func _on_readout(text: String, warning: bool) -> void:
	_readout.visible = text != ""
	_readout_label.text = text
	_readout_label.add_theme_color_override("font_color", Color(1.0, 0.76, 0.42) if warning else Color(0.92, 0.96, 1.0))
	_readout.reset_size()


func _process(delta: float) -> void:
	if main == null or not visible:
		return
	_refresh_status()
	# Side panels fill the left edge down to the tool options.
	for panel in _panels:
		if panel.visible:
			panel.position = Vector2(14, 64)
			panel.size = Vector2(0, _stack.position.y - 72.0)
	# Statistics read cheap values about four times a second.
	_stats_timer -= delta
	if _stats_timer <= 0.0:
		_stats_timer = 0.25
		for id: String in _stat_labels:
			_stat_labels[id].text = UiRegistry.stats[id]["value"].call(main)
	if _readout.visible:
		var limit := _root.size - _readout.size - Vector2(8, 8)
		# The readout belongs to the ground, not to a button under the pointer.
		_readout.modulate.a = 0.0 if get_viewport().gui_get_hovered_control() != null else 1.0
		_readout.position = (tools.pointer + Vector2(22, 18)).clamp(Vector2(8, 8), limit)


func _refresh_status() -> void:
	var hours: float = main.clock_hours
	_clock.text = "Day %d  %02d:%02d" % [main.day, int(hours), int(fposmod(hours, 1.0) * 60.0)]
	var step: int = main.speed_step()
	for index in _speed_buttons.size():
		_speed_buttons[index].set_pressed_no_signal(index == step)


func _unhandled_key_input(event: InputEvent) -> void:
	if main == null or not event.pressed or event.echo:
		return
	match event.physical_keycode:
		KEY_SPACE: main.set_speed_step(1 if main.speed_step() == 0 else 0)
		KEY_1, KEY_2, KEY_3: main.set_speed_step(event.physical_keycode - KEY_0)
		KEY_F3: dev_overlay.visible = not dev_overlay.visible
		KEY_S:
			if not event.ctrl_pressed:
				return
			save()
		_: return
	get_viewport().set_input_as_handled()


func save() -> void:
	show_notice("City saved" if main.save_city() else "The city could not be saved")
