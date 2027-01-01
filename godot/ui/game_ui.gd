extends CanvasLayer
## In-game interface: a slim tool rail on the left, the clock on top, the city's
## figures top right, tool options at the bottom, an inspector on the right.

const Kit := preload("res://ui/ui_kit.gd")
const Inspector := preload("res://ui/inspector.gd")
const PauseMenu := preload("res://ui/pause_menu.gd")
const DevOverlay := preload("res://ui/dev_overlay.gd")
const Modules := preload("res://app/modules.gd")
const OverlayMenu := preload("res://ui/overlay_menu.gd")
## Width kept free for the tool rail.
const RAIL_SPACE := 66.0

var main: Node3D
var tools: Node3D
var dev_overlay: Control
var pause_menu: Control

var _root: Control
var _stack: VBoxContainer
## Side panels kept between the top bar and the tool options.
var _panels: Array[Control] = []
var _tool_buttons := {}
var _separators: Array[HSeparator] = []
var _speed_buttons: Array[Button] = []
var _undo_button: Button
var _redo_button: Button
var _bubble: PanelContainer
var _rail: PanelContainer
var _options: Dictionary = {}
var _inspector: Control
var _clock: Label
var _toolbar: VBoxContainer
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
	_build_rail()
	_build_bubble()
	_build_inspector()
	_build_readout()
	_build_notice()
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
	row.add_theme_constant_override("separation", 10)
	bar.add_child(row)
	Kit.glass(bar)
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
		var button := Kit.icon_button("pause" if step == 0 else "speed%d" % step, names[step], 28)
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
	_stats.add_theme_constant_override("separation", 12)
	bar.add_child(_stats)
	Kit.glass(bar)


func _build_bottom() -> void:
	var stack := VBoxContainer.new()
	_stack = stack
	# Centred in the space right of the rail.
	stack.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	stack.grow_vertical = Control.GROW_DIRECTION_BEGIN
	stack.offset_left = RAIL_SPACE
	stack.offset_right = -8
	stack.offset_bottom = -10
	stack.mouse_filter = Control.MOUSE_FILTER_IGNORE
	stack.add_theme_constant_override("separation", 8)
	_root.add_child(stack)
	_hint = Kit.label("", "Caption")
	_hint.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_hint.add_theme_color_override("font_color", Color.WHITE)
	var hint_panel := PanelContainer.new()
	hint_panel.theme_type_variation = "HintPanel"
	hint_panel.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	hint_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hint_panel.add_child(_hint)
	stack.add_child(hint_panel)
	Kit.glass(hint_panel)


## The tool rail: registered tools by group, then map views and the menu.
func _build_rail() -> void:
	_rail = PanelContainer.new()
	_rail.theme_type_variation = "RailPanel"
	_rail.set_anchors_and_offsets_preset(Control.PRESET_CENTER_LEFT)
	_rail.grow_vertical = Control.GROW_DIRECTION_BOTH
	_rail.offset_left = 8
	_root.add_child(_rail)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 2)
	_rail.add_child(column)
	_toolbar = VBoxContainer.new()
	_toolbar.add_theme_constant_override("separation", 2)
	column.add_child(_toolbar)
	column.add_child(HSeparator.new())
	_overlays = OverlayMenu.new()
	column.add_child(_overlays.make_toggle())
	_root.add_child(_overlays)
	var menu := Kit.icon_button("menu", "Menu  (Esc)")
	Kit.caption_button(menu, "Menu")
	menu.pressed.connect(func() -> void: pause_menu.open())
	column.add_child(menu)
	Kit.glass(_rail)


## Undo and redo float at the top while a tool is open or there is something to undo.
func _build_bubble() -> void:
	_bubble = PanelContainer.new()
	_bubble.theme_type_variation = "BubblePanel"
	_bubble.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	_bubble.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_bubble.offset_top = 54
	_bubble.visible = false
	_root.add_child(_bubble)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 2)
	_bubble.add_child(row)
	_undo_button = Kit.icon_button("undo", "Undo  (Ctrl+Z)", 28)
	_undo_button.pressed.connect(tools.undo)
	row.add_child(_undo_button)
	_redo_button = Kit.icon_button("redo", "Redo  (Ctrl+Y)", 28)
	_redo_button.pressed.connect(tools.redo)
	row.add_child(_redo_button)
	Kit.glass(_bubble)


## Toolbar, option panels and statistics, from whatever modules registered.
func _build_registered() -> void:
	for node: Node in _toolbar.get_children() + _stats.get_children() + _options.values() + _panels:
		node.get_parent().remove_child(node)
		node.queue_free()
	_tool_buttons.clear()
	_stat_labels.clear()
	_options.clear()
	_panels.clear()
	_separators.clear()
	var group := ""
	for id: String in UiRegistry.sorted(UiRegistry.tools):
		var info: Dictionary = UiRegistry.tools[id]
		var wanted: String = info.get("group", "build")
		if group != "" and wanted != group:
			_separators.append(HSeparator.new())
			_toolbar.add_child(_separators.back())
		group = wanted
		var button := Kit.icon_button(info["icon"], info.get("tooltip", info["title"]))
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
			# Below the hint.
			_stack.move_child(panel, _stack.get_child_count() - 1)
			if panel is PanelContainer:
				Kit.glass(panel)
			_options[id] = panel
	for id: String in UiRegistry.sorted(UiRegistry.stats):
		var info: Dictionary = UiRegistry.stats[id]
		var box := HBoxContainer.new()
		box.add_theme_constant_override("separation", 5)
		box.tooltip_text = info["title"]
		box.add_child(Kit.icon_image(info["icon"], 16.0))
		# A statistic is a number with its change, or a widget of its own.
		if info.has("widget"):
			box.add_child(info["widget"].call(main))
		else:
			var label := Kit.label("")
			label.custom_minimum_size.x = 28
			box.add_child(label)
			_stat_labels[id] = label
		_stats.add_child(box)
	_stats.get_parent().visible = _stats.get_child_count() > 0
	_overlays.rebuild()
	_stats_timer = 0.0
	_on_tool_changed(tools.active_name)


## For a module's side panel, such as an editor.
func add_panel(panel: Control) -> void:
	_root.add_child(panel)
	_panels.append(panel)
	if panel is PanelContainer:
		Kit.glass(panel)


func _build_inspector() -> void:
	_inspector = Inspector.new()
	_inspector.set_anchors_and_offsets_preset(Control.PRESET_CENTER_RIGHT)
	_inspector.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	_inspector.grow_vertical = Control.GROW_DIRECTION_BOTH
	_inspector.offset_right = -14
	_root.add_child(_inspector)
	_inspector.setup(tools.tools["select"])
	var framed: Control = _inspector
	if framed is PanelContainer:
		Kit.glass(framed)


func _build_readout() -> void:
	_readout = PanelContainer.new()
	_readout.theme_type_variation = "BarPanel"
	_readout.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_readout.visible = false
	_root.add_child(_readout)
	Kit.glass(_readout)
	_readout_label = Kit.label("")
	_readout.add_child(_readout_label)


func _build_notice() -> void:
	_notice = PanelContainer.new()
	_notice.theme_type_variation = "BarPanel"
	_notice.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_notice.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	_notice.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_notice.offset_top = 98
	_notice.visible = false
	_root.add_child(_notice)
	Kit.glass(_notice)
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
	_show_bubble()


func _show_bubble() -> void:
	_bubble.visible = tools.active_name != "select" or not _undo_button.disabled or not _redo_button.disabled


func _on_undo_changed(label: String) -> void:
	_undo_button.disabled = label == ""
	_undo_button.tooltip_text = "Undo %s  (Ctrl+Z)" % label if label != "" else "Nothing to undo"
	var forward: String = tools.redo_label()
	_redo_button.disabled = forward == ""
	_redo_button.tooltip_text = "Redo %s  (Ctrl+Y)" % forward if forward != "" else "Nothing to redo"
	_show_bubble()


func _on_readout(text: String, warning: bool) -> void:
	_readout.visible = text != ""
	_readout_label.text = text
	_readout_label.add_theme_color_override("font_color", Color(1.0, 0.76, 0.42) if warning else Color(0.92, 0.96, 1.0))
	_readout.reset_size()


func _process(delta: float) -> void:
	if main == null or not visible:
		return
	_refresh_status()
	# The views list opens beside its button on the rail.
	var beside := _rail.position.x + _rail.size.x + 8.0
	var toggle: Control = _overlays._toggle
	_overlays.reset_size()
	_overlays.position = Vector2(beside, clampf(toggle.global_position.y + toggle.size.y - _overlays.size.y,
		8.0, maxf(8.0, _root.size.y - _overlays.size.y - 8.0)))
	# Side panels fill the left side down to the tool options.
	for panel in _panels:
		if panel.visible:
			panel.position = Vector2(beside, 48)
			panel.size = Vector2(0, _stack.position.y - 56.0)
	# Statistics read cheap values about four times a second.
	_stats_timer -= delta
	if _stats_timer <= 0.0:
		_stats_timer = 0.25
		for id: String in _stat_labels:
			var info: Dictionary = UiRegistry.stats[id]
			var text: String = info["value"].call(main)
			if info.has("trend"):
				var change: float = info["trend"].call(main)
				if change != 0.0:
					text += "  %+d" % int(change)
			_stat_labels[id].text = text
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
