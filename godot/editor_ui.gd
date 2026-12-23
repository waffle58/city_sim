extends CanvasLayer

@export var bridge_path: NodePath = "../CityBridge"
@export var editor_modes_path: NodePath = "../EditorModes"
@export var road_editor_path: NodePath = "../RoadEditor"
@export var select_editor_path: NodePath = "../SelectEditor"

@onready var bridge: Node = get_node_or_null(bridge_path)
@onready var editor_modes: Node = get_node_or_null(editor_modes_path)
@onready var road_editor: Node = get_node_or_null(road_editor_path)
@onready var select_editor: Node = get_node_or_null(select_editor_path)

var toolbar: PanelContainer
var context_panel: PanelContainer
var context_box: VBoxContainer

var btn_road: Button
var btn_select: Button
var btn_destruction: Button
var btn_terrain: Button

var curve_straight_btn: Button
var curve_cubic_btn: Button
var curve_quad_btn: Button
var snap_node_check: CheckBox
var snap_angle_check: CheckBox
var snap_curve_check: CheckBox
var snap_tangent_check: CheckBox
var auto_intersect_check: CheckBox
var select_info_label: Label

const MODE_ROAD := 0
const MODE_SELECT := 1
const MODE_DESTRUCTION := 2
const MODE_TERRAIN := 3

func _ready() -> void:
	_build_toolbar()
	_build_context_panel()
	if editor_modes and editor_modes.has_signal("mode_changed"):
		editor_modes.mode_changed.connect(_on_mode_changed)
		_on_mode_changed(editor_modes.current_mode)
	else:
		_on_mode_changed(MODE_SELECT)

func _build_toolbar() -> void:
	toolbar = PanelContainer.new()
	toolbar.anchor_left = 1.0
	toolbar.anchor_right = 1.0
	toolbar.anchor_top = 0.0
	toolbar.anchor_bottom = 0.0
	toolbar.offset_left = -520
	toolbar.offset_right = -20
	toolbar.offset_top = 40
	toolbar.offset_bottom = 80
	add_child(toolbar)

	var hbox := HBoxContainer.new()
	hbox.add_theme_constant_override("separation", 8)
	toolbar.add_child(hbox)

	btn_road = _make_mode_button("Road (Alt+R)", MODE_ROAD)
	hbox.add_child(btn_road)
	btn_select = _make_mode_button("Select (V)", MODE_SELECT)
	hbox.add_child(btn_select)
	btn_destruction = _make_mode_button("Destruction (B)", MODE_DESTRUCTION)
	hbox.add_child(btn_destruction)
	btn_terrain = _make_mode_button("Terrain (T)", MODE_TERRAIN)
	btn_terrain.disabled = true
	hbox.add_child(btn_terrain)

func _make_mode_button(label: String, mode: int) -> Button:
	var b := Button.new()
	b.text = label
	b.toggle_mode = true
	b.focus_mode = Control.FOCUS_NONE
	b.pressed.connect(func(): _request_mode(mode))
	return b

func _build_context_panel() -> void:
	context_panel = PanelContainer.new()
	context_panel.anchor_left = 1.0
	context_panel.anchor_right = 1.0
	context_panel.anchor_top = 0.0
	context_panel.anchor_bottom = 0.0
	context_panel.offset_left = -520
	context_panel.offset_right = -20
	context_panel.offset_top = 90
	context_panel.offset_bottom = 400
	add_child(context_panel)
	context_box = VBoxContainer.new()
	context_box.add_theme_constant_override("separation", 4)
	context_panel.add_child(context_box)

func _request_mode(mode: int) -> void:
	if editor_modes: editor_modes.set_mode(mode)
	_sync_mode_buttons()

func _sync_mode_buttons() -> void:
	if editor_modes == null: return
	var m: int = editor_modes.current_mode
	btn_road.set_pressed_no_signal(m == MODE_ROAD)
	btn_select.set_pressed_no_signal(m == MODE_SELECT)
	btn_destruction.set_pressed_no_signal(m == MODE_DESTRUCTION)
	btn_terrain.set_pressed_no_signal(m == MODE_TERRAIN)

func _on_mode_changed(mode: int) -> void:
	_sync_mode_buttons()
	_rebuild_context_panel(mode)

func _rebuild_context_panel(mode: int) -> void:
	_clear_context_box()
	match mode:
		MODE_ROAD: _build_road_panel()
		MODE_SELECT: _build_select_panel()
		MODE_DESTRUCTION: _build_destruction_panel()
		MODE_TERRAIN: _build_terrain_panel()

func _clear_context_box() -> void:
	for c in context_box.get_children():
		c.queue_free()
	curve_straight_btn = null
	curve_cubic_btn = null
	curve_quad_btn = null
	snap_node_check = null
	snap_angle_check = null
	snap_curve_check = null
	snap_tangent_check = null
	auto_intersect_check = null
	select_info_label = null

func _build_road_panel() -> void:
	var lbl := Label.new(); lbl.text = "Curve kind (Alt+C)"
	context_box.add_child(lbl)
	var hbox := HBoxContainer.new(); hbox.add_theme_constant_override("separation", 4)
	context_box.add_child(hbox)
	curve_straight_btn = _make_toggle_button("Straight", func(): _set_curve_kind(0)); hbox.add_child(curve_straight_btn)
	curve_cubic_btn = _make_toggle_button("Cubic", func(): _set_curve_kind(1)); hbox.add_child(curve_cubic_btn)
	curve_quad_btn = _make_toggle_button("Quadratic", func(): _set_curve_kind(2)); hbox.add_child(curve_quad_btn)
	snap_node_check = _make_checkbox("Node snap (Alt+N)", _on_snap_node_toggled); context_box.add_child(snap_node_check)
	snap_angle_check = _make_checkbox("Angle snap (Alt+G)", _on_snap_angle_toggled); context_box.add_child(snap_angle_check)
	snap_curve_check = _make_checkbox("Curve snap (Alt+F)", _on_snap_curve_toggled); context_box.add_child(snap_curve_check)
	snap_tangent_check = _make_checkbox("Tangent snap (Alt+H)", _on_snap_tangent_toggled); context_box.add_child(snap_tangent_check)
	auto_intersect_check = _make_checkbox("Auto-intersect (Alt+X)", _on_auto_intersect_toggled); context_box.add_child(auto_intersect_check)
	_refresh_road_panel()

func _build_select_panel() -> void:
	select_info_label = Label.new()
	select_info_label.text = "Nothing selected"
	context_box.add_child(select_info_label)
	var hint := Label.new()
	hint.text = "Click to select • Shift+click to add\nDrag a node to move • Drag a segment to bend it\nShift+right-click segment to split\nDelete: remove selection"
	context_box.add_child(hint)
	_refresh_select_panel()

func _build_destruction_panel() -> void:
	var lbl := Label.new()
	lbl.text = "Hover to highlight red, click to delete.\nEsc to exit."
	context_box.add_child(lbl)

func _build_terrain_panel() -> void:
	var lbl := Label.new(); lbl.text = "Terrain mode\n(not yet implemented)"; context_box.add_child(lbl)

func _make_toggle_button(label: String, cb: Callable) -> Button:
	var b := Button.new(); b.text = label; b.toggle_mode = true
	b.focus_mode = Control.FOCUS_NONE; b.pressed.connect(cb); return b

func _make_checkbox(label: String, cb: Callable) -> CheckBox:
	var c := CheckBox.new(); c.text = label
	c.focus_mode = Control.FOCUS_NONE; c.toggled.connect(cb); return c

func _set_curve_kind(kind: int) -> void:
	if road_editor: road_editor.curve_kind = kind
	_refresh_road_panel()

func _on_snap_node_toggled(pressed: bool) -> void:
	if road_editor: road_editor.snap_nodes_enabled = pressed
func _on_snap_angle_toggled(pressed: bool) -> void:
	if road_editor: road_editor.angle_snap_enabled = pressed
func _on_snap_curve_toggled(pressed: bool) -> void:
	if road_editor: road_editor.curve_snap_enabled = pressed
func _on_snap_tangent_toggled(pressed: bool) -> void:
	if road_editor: road_editor.tangent_snap_enabled = pressed
func _on_auto_intersect_toggled(pressed: bool) -> void:
	if road_editor: road_editor.auto_intersect_enabled = pressed

func _refresh_road_panel() -> void:
	if road_editor == null: return
	if curve_straight_btn: curve_straight_btn.set_pressed_no_signal(road_editor.curve_kind == 0)
	if curve_cubic_btn: curve_cubic_btn.set_pressed_no_signal(road_editor.curve_kind == 1)
	if curve_quad_btn: curve_quad_btn.set_pressed_no_signal(road_editor.curve_kind == 2)
	if snap_node_check: snap_node_check.set_pressed_no_signal(road_editor.snap_nodes_enabled)
	if snap_angle_check: snap_angle_check.set_pressed_no_signal(road_editor.angle_snap_enabled)
	if snap_curve_check: snap_curve_check.set_pressed_no_signal(road_editor.curve_snap_enabled)
	if snap_tangent_check: snap_tangent_check.set_pressed_no_signal(road_editor.tangent_snap_enabled)
	if auto_intersect_check: auto_intersect_check.set_pressed_no_signal(road_editor.auto_intersect_enabled)

func _refresh_select_panel() -> void:
	if select_info_label == null: return
	if select_editor == null: return
	var sel: Array = select_editor.selection
	if sel.is_empty():
		select_info_label.text = "Nothing selected"
	else:
		var node_count := 0
		var seg_count := 0
		for item in sel:
			if item["kind"] == "node": node_count += 1
			else: seg_count += 1
		var parts: Array[String] = []
		if node_count > 0: parts.append("%d node%s" % [node_count, "s" if node_count != 1 else ""])
		if seg_count > 0: parts.append("%d segment%s" % [seg_count, "s" if seg_count != 1 else ""])
		select_info_label.text = "Selected: " + ", ".join(parts)

func _process(_delta: float) -> void:
	_refresh_road_panel()
	_refresh_select_panel()

func _input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_TAB:
		visible = not visible
		get_viewport().set_input_as_handled()
