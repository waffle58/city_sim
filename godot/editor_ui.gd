extends CanvasLayer

@export var bridge_path: NodePath = "../CityBridge"
@export var editor_modes_path: NodePath = "../EditorModes"
@export var road_editor_path: NodePath = "../RoadEditor"
@export var select_editor_path: NodePath = "../SelectEditor"
@export var terrain_editor_path: NodePath = "../Terrain"
@export var world_environment_path: NodePath = "../WorldEnvironment"
@export var sun_light_path: NodePath = "../DirectionalLight3D"
@export var shadow_test_tool_path: NodePath = "../ShadowTestTool"

@onready var bridge: Node = get_node_or_null(bridge_path)
@onready var editor_modes: Node = get_node_or_null(editor_modes_path)
@onready var road_editor: Node = get_node_or_null(road_editor_path)
@onready var select_editor: Node = get_node_or_null(select_editor_path)
@onready var terrain_editor: Node = get_node_or_null(terrain_editor_path)
@onready var world_environment: WorldEnvironment = get_node_or_null(world_environment_path) as WorldEnvironment
@onready var sun_light: DirectionalLight3D = get_node_or_null(sun_light_path) as DirectionalLight3D
@onready var shadow_test_tool: Node = get_node_or_null(shadow_test_tool_path)

var scene_environment: Environment
var graphics_button: Button
var graphics_panel: PanelContainer
var graphics_checks: Dictionary = {}
var sun_slider: HSlider
var sun_position_label: Label
var shadow_place_button: Button
var shadow_material_index := 0

var toolbar: PanelContainer
var context_panel: PanelContainer
var context_box: VBoxContainer
var context_scroll: ScrollContainer
var context_title_bar: HBoxContainer
var context_dragging: bool = false
var context_drag_offset: Vector2 = Vector2.ZERO
var profile_editor_box: VBoxContainer
var profile_editor_toggle: Button
var profile_save_dialog: ConfirmationDialog

var btn_road: Button
var btn_select: Button
var btn_destruction: Button
var btn_terrain: Button

var curve_straight_btn: Button
var curve_cubic_btn: Button
var curve_quad_btn: Button
var curve_arc_btn: Button
var snap_node_check: CheckBox
var snap_road_check: CheckBox
var snap_angle_check: CheckBox
var snap_parent_angle_check: CheckBox
var snap_grid_check: CheckBox
var snap_trajectory_check: CheckBox
var snap_curve_check: CheckBox
var snap_tangent_check: CheckBox
var snap_distance_check: CheckBox
var block_guides_check: CheckBox
var move_angle_check: CheckBox
var move_tangent_check: CheckBox
var move_trajectory_check: CheckBox
var move_grid_check: CheckBox
var move_distance_check: CheckBox
var auto_intersect_check: CheckBox
var angle_snap_step_input: SpinBox
var grid_snap_size_input: SpinBox
var distance_snap_increment_input: SpinBox
var distance_snap_increment_slider: HSlider
var trajectory_reach_input: SpinBox
var trajectory_reach_slider: HSlider
var move_angle_step_input: SpinBox
var move_grid_size_input: SpinBox
var move_distance_increment_input: SpinBox
var move_distance_increment_slider: HSlider
var select_info_label: Label
var terrain_tool_option: OptionButton
var terrain_radius_input: SpinBox
var terrain_strength_input: SpinBox
var terrain_status_label: Label
var profile_option: OptionButton
var profile_name_input: LineEdit
var profile_category_input: LineEdit
var profile_width_input: SpinBox
var profile_left_lanes_input: SpinBox
var profile_right_lanes_input: SpinBox
var profile_direction_option: OptionButton
var profile_speed_input: SpinBox
var profile_surface_input: LineEdit
var profile_left_sidewalk_input: SpinBox
var profile_right_sidewalk_input: SpinBox
var profile_left_shoulder_input: SpinBox
var profile_right_shoulder_input: SpinBox
var profile_center_style_option: OptionButton
var profile_center_color_option: OptionButton
var profile_lane_style_option: OptionButton
var profile_lane_color_option: OptionButton
var profile_edge_color_option: OptionButton
var profile_curb_height_input: SpinBox
var profile_curb_width_input: SpinBox
var profile_terrain_blend_width_input: SpinBox
var profile_terrain_offset_input: SpinBox
var profile_status_label: Label
var profile_cache: Array = []
var selected_profile_id: int = -1

const MODE_HOME := -1
const MODE_ROAD := 0
const MODE_SELECT := 1
const MODE_DESTRUCTION := 2
const MODE_TERRAIN := 3

func _ready() -> void:
	if world_environment != null:
		scene_environment = world_environment.environment
	if sun_light != null:
		# Stable two-split PSSM baseline; SunField is retained as a legacy experiment.
		sun_light.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_2_SPLITS
		sun_light.directional_shadow_max_distance = 140.0
		sun_light.directional_shadow_split_1 = 0.12
		sun_light.directional_shadow_fade_start = 0.8
	_build_toolbar()
	if shadow_test_tool != null and shadow_test_tool.has_signal("placement_changed"):
		shadow_test_tool.placement_changed.connect(_on_shadow_test_placement_state_changed)
	_build_graphics_panel()
	_build_context_panel()
	profile_save_dialog = ConfirmationDialog.new()
	profile_save_dialog.title = "Save road profile"
	profile_save_dialog.dialog_text = "Updating the existing profile changes every road that uses it. Creating a duplicate leaves existing roads unchanged."
	profile_save_dialog.ok_button_text = "Create Duplicate"
	profile_save_dialog.add_button("Update Existing", false, "update_existing")
	profile_save_dialog.confirmed.connect(_on_profile_save_duplicate_confirmed)
	profile_save_dialog.custom_action.connect(_on_profile_save_custom_action)
	add_child(profile_save_dialog)
	if editor_modes and editor_modes.has_signal("mode_changed"):
		editor_modes.mode_changed.connect(_on_mode_changed)
		_on_mode_changed(editor_modes.current_mode)
	else:
		_on_mode_changed(MODE_HOME)

func _build_toolbar() -> void:
	toolbar = PanelContainer.new()
	toolbar.anchor_left = 1.0
	toolbar.anchor_right = 1.0
	toolbar.anchor_top = 0.0
	toolbar.anchor_bottom = 0.0
	toolbar.offset_left = -460
	toolbar.offset_right = -20
	toolbar.offset_top = 20
	toolbar.offset_bottom = 56
	add_child(toolbar)

	var hbox := HBoxContainer.new()
	hbox.add_theme_constant_override("separation", 4)
	toolbar.add_child(hbox)

	btn_road = _make_mode_button("Road", MODE_ROAD)
	btn_road.tooltip_text = "Road mode (Alt+R)"
	hbox.add_child(btn_road)
	btn_select = _make_mode_button("Select", MODE_SELECT)
	btn_select.tooltip_text = "Select mode (V)"
	hbox.add_child(btn_select)
	btn_destruction = _make_mode_button("Delete", MODE_DESTRUCTION)
	btn_destruction.tooltip_text = "Destruction mode (B)"
	hbox.add_child(btn_destruction)
	btn_terrain = _make_mode_button("Terrain", MODE_TERRAIN)
	btn_terrain.tooltip_text = "Terrain mode (T)"
	hbox.add_child(btn_terrain)
	graphics_button = Button.new()
	graphics_button.text = "Graphics"
	graphics_button.toggle_mode = true
	graphics_button.focus_mode = Control.FOCUS_NONE
	graphics_button.tooltip_text = "Lighting and rendering debug controls"
	graphics_button.pressed.connect(_toggle_graphics_panel)
	hbox.add_child(graphics_button)

func _build_graphics_panel() -> void:
	graphics_panel = PanelContainer.new()
	graphics_panel.visible = false
	graphics_panel.set_anchors_preset(Control.PRESET_BOTTOM_RIGHT)
	add_child(graphics_panel)

	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 5)
	graphics_panel.add_child(box)
	var title := Label.new()
	title.text = "Graphics"
	box.add_child(title)
	box.add_child(HSeparator.new())
	_add_graphics_checkbox(box, "Sunlight", true, _on_graphics_sun_toggled)
	_add_graphics_checkbox(box, "PSSM", true, _on_graphics_shadows_toggled)
	_add_graphics_checkbox(box, "Sky ambient", true, _on_graphics_ambient_toggled)
	_add_graphics_checkbox(box, "SSAO", true, _on_graphics_ssao_toggled)
	_add_graphics_checkbox(box, "Tone mapping", true, _on_graphics_tonemap_toggled)
	box.add_child(HSeparator.new())
	var sun_title := Label.new()
	sun_title.text = "Sun position (daylight only)"
	box.add_child(sun_title)
	var endpoints := HBoxContainer.new()
	box.add_child(endpoints)
	var sunrise := Label.new()
	sunrise.text = "Sunrise"
	endpoints.add_child(sunrise)
	sun_position_label = Label.new()
	sun_position_label.text = "Noon"
	sun_position_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sun_position_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	endpoints.add_child(sun_position_label)
	var sunset := Label.new()
	sunset.text = "Sunset"
	endpoints.add_child(sunset)
	sun_slider = HSlider.new()
	sun_slider.min_value = 0.0
	sun_slider.max_value = 180.0
	sun_slider.step = 1.0
	sun_slider.value = 90.0
	sun_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sun_slider.tooltip_text = "Move the sun from sunrise to sunset. The sun remains above the horizon."
	sun_slider.value_changed.connect(_on_sun_slider_changed)
	box.add_child(sun_slider)

	_sync_graphics_controls()
	_apply_sun_position(90.0)
	_position_graphics_panel()

func _add_graphics_checkbox(parent: VBoxContainer, label: String, initial_value: bool, callback: Callable) -> void:
	var check := CheckBox.new()
	check.text = label
	check.button_pressed = initial_value
	check.focus_mode = Control.FOCUS_NONE
	check.toggled.connect(callback)
	parent.add_child(check)
	graphics_checks[label] = check

func _toggle_graphics_panel() -> void:
	if graphics_panel == null:
		return
	graphics_panel.visible = not graphics_panel.visible
	if graphics_button != null:
		graphics_button.set_pressed_no_signal(graphics_panel.visible)
	_position_graphics_panel()
	_clamp_context_panel()

func _position_graphics_panel() -> void:
	if graphics_panel == null:
		return
	var viewport_height := get_viewport().get_visible_rect().size.y
	var panel_height := minf(390.0, maxf(200.0, viewport_height - 276.0))
	graphics_panel.offset_left = -312.0
	graphics_panel.offset_right = -12.0
	graphics_panel.offset_top = -panel_height - 12.0
	graphics_panel.offset_bottom = -12.0

func _sync_graphics_controls() -> void:
	if scene_environment != null:
		_set_graphics_check("Sky ambient", scene_environment.ambient_light_source == Environment.AMBIENT_SOURCE_SKY)
		_set_graphics_check("SSAO", scene_environment.ssao_enabled)
		_set_graphics_check("Tone mapping", scene_environment.tonemap_mode == Environment.TONE_MAPPER_FILMIC)
	if sun_light != null:
		_set_graphics_check("Sunlight", sun_light.visible)
		_set_graphics_check("PSSM", sun_light.shadow_enabled)

func _set_graphics_check(label: String, value: bool) -> void:
	var check: CheckBox = graphics_checks.get(label)
	if check != null:
		check.set_pressed_no_signal(value)

func _on_graphics_sun_toggled(enabled: bool) -> void:
	if sun_light != null:
		sun_light.visible = enabled

func _on_graphics_shadows_toggled(enabled: bool) -> void:
	if sun_light != null:
		sun_light.shadow_enabled = enabled

func _on_graphics_ambient_toggled(enabled: bool) -> void:
	if scene_environment != null:
		scene_environment.ambient_light_source = Environment.AMBIENT_SOURCE_SKY if enabled else Environment.AMBIENT_SOURCE_DISABLED

func _on_graphics_ssao_toggled(enabled: bool) -> void:
	if scene_environment != null:
		scene_environment.ssao_enabled = enabled

func _on_graphics_tonemap_toggled(enabled: bool) -> void:
	if scene_environment != null:
		scene_environment.tonemap_mode = Environment.TONE_MAPPER_FILMIC if enabled else Environment.TONE_MAPPER_LINEAR

func _on_sun_slider_changed(value: float) -> void:
	_apply_sun_position(value)

func _apply_sun_position(value: float) -> void:
	if sun_light == null:
		return
	var progress := clampf(value / 180.0, 0.0, 1.0)
	var azimuth := lerpf(-90.0, 90.0, progress)
	var elevation := 5.0 + sin(progress * PI) * 55.0
	# DirectionalLight3D emits along local -Z. Negative X rotation points
	# that ray downward; yaw sweeps it from east through south to west.
	sun_light.rotation_degrees = Vector3(-elevation, azimuth, 0.0)
	if sun_position_label != null:
		if progress < 0.2:
			sun_position_label.text = "Morning"
		elif progress > 0.8:
			sun_position_label.text = "Evening"
		elif progress > 0.4 and progress < 0.6:
			sun_position_label.text = "Noon"
		else:
			sun_position_label.text = "Daylight"

func _make_mode_button(label: String, mode: int) -> Button:
	var b := Button.new()
	b.text = label
	b.toggle_mode = true
	b.focus_mode = Control.FOCUS_NONE
	b.pressed.connect(func(): _request_mode(mode))
	return b

func _build_context_panel() -> void:
	context_panel = PanelContainer.new()
	context_panel.set_anchors_preset(Control.PRESET_TOP_LEFT)
	context_panel.size = Vector2(380, 540)
	context_panel.custom_minimum_size = Vector2(220, 180)
	var viewport_size := get_viewport().get_visible_rect().size
	context_panel.position = Vector2(maxf(12.0, viewport_size.x - 400.0), 72.0)
	add_child(context_panel)

	var panel_layout := VBoxContainer.new()
	panel_layout.add_theme_constant_override("separation", 4)
	context_panel.add_child(panel_layout)

	context_title_bar = HBoxContainer.new()
	context_title_bar.mouse_filter = Control.MOUSE_FILTER_STOP
	context_title_bar.add_theme_constant_override("separation", 6)
	panel_layout.add_child(context_title_bar)
	var title_label := Label.new()
	title_label.text = "Editor tools"
	title_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title_label.mouse_filter = Control.MOUSE_FILTER_PASS
	context_title_bar.add_child(title_label)
	var drag_hint := Label.new()
	drag_hint.text = "Drag"
	drag_hint.mouse_filter = Control.MOUSE_FILTER_PASS
	drag_hint.add_theme_font_size_override("font_size", 10)
	context_title_bar.add_child(drag_hint)
	context_title_bar.gui_input.connect(_on_context_title_gui_input)

	context_scroll = ScrollContainer.new()
	context_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	context_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	context_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	context_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	context_scroll.mouse_filter = Control.MOUSE_FILTER_STOP
	context_scroll.mouse_force_pass_scroll_events = false
	panel_layout.add_child(context_scroll)
	context_box = VBoxContainer.new()
	context_box.add_theme_constant_override("separation", 4)
	context_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	context_scroll.add_child(context_box)
	get_viewport().size_changed.connect(_on_viewport_resized)
	call_deferred("_clamp_context_panel")

func _on_context_title_gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		context_dragging = event.pressed
		if context_dragging:
			context_drag_offset = context_panel.get_global_mouse_position() - context_panel.global_position
		context_title_bar.accept_event()

func _on_viewport_resized() -> void:
	var viewport_size := get_viewport().get_visible_rect().size
	if toolbar != null:
		toolbar.offset_left = -minf(460.0, maxf(240.0, viewport_size.x - 24.0))
	if graphics_panel != null:
		_position_graphics_panel()
	_clamp_context_panel()

func _clamp_context_panel() -> void:
	if context_panel == null:
		return
	var viewport_size := get_viewport().get_visible_rect().size
	context_panel.size.x = minf(380.0, maxf(220.0, viewport_size.x - 24.0))
	var max_panel_height := minf(540.0, maxf(180.0, viewport_size.y - 90.0))
	if graphics_panel != null and graphics_panel.visible:
		var graphics_height := minf(390.0, maxf(200.0, viewport_size.y - 276.0))
		max_panel_height = minf(max_panel_height, maxf(180.0, viewport_size.y - 72.0 - graphics_height - 24.0))
	context_panel.size.y = max_panel_height
	var max_x := maxf(0.0, viewport_size.x - context_panel.size.x)
	var max_y := maxf(0.0, viewport_size.y - context_panel.size.y)
	context_panel.position.x = clampf(context_panel.position.x, 0.0, max_x)
	context_panel.position.y = clampf(context_panel.position.y, 0.0, max_y)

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
	_build_shadow_test_tools()
	match mode:
		MODE_HOME: pass
		MODE_ROAD: _build_road_panel()
		MODE_SELECT: _build_select_panel()
		MODE_DESTRUCTION: _build_destruction_panel()
		MODE_TERRAIN: _build_terrain_panel()

func _build_shadow_test_tools() -> void:
	var title := Label.new()
	title.text = "Shadow test cubes"
	context_box.add_child(title)
	var material_option := OptionButton.new()
	material_option.add_item("Asphalt")
	material_option.add_item("Concrete")
	material_option.add_item("Neutral grey")
	material_option.select(shadow_material_index)
	material_option.item_selected.connect(func(index: int):
		shadow_material_index = index
		if shadow_test_tool != null:
			shadow_test_tool.set_material_index(index)
	)
	context_box.add_child(material_option)
	shadow_place_button = Button.new()
	shadow_place_button.text = "Place shadow cube"
	shadow_place_button.toggle_mode = true
	shadow_place_button.focus_mode = Control.FOCUS_NONE
	shadow_place_button.tooltip_text = "Enable placement, then left-click terrain to add a 2 m shadow-casting cube. Escape stops placement."
	shadow_place_button.set_pressed_no_signal(shadow_test_tool != null and shadow_test_tool.is_active)
	shadow_place_button.toggled.connect(_on_shadow_test_placement_toggled)
	context_box.add_child(shadow_place_button)
	var clear_button := Button.new()
	clear_button.text = "Clear test cubes"
	clear_button.focus_mode = Control.FOCUS_NONE
	clear_button.pressed.connect(_clear_shadow_test_cubes)
	context_box.add_child(clear_button)
	var benchmark_button := Button.new()
	benchmark_button.text = "Spawn benchmark caster layout"
	benchmark_button.focus_mode = Control.FOCUS_NONE
	benchmark_button.tooltip_text = "Replace test cubes with a deterministic 15-caster layout at fixed world positions and heights."
	benchmark_button.pressed.connect(_spawn_shadow_benchmark_layout)
	context_box.add_child(benchmark_button)
	var hint := Label.new()
	hint.text = "Cubes are temporary and are not saved."
	hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	context_box.add_child(hint)
	context_box.add_child(HSeparator.new())

func _on_shadow_test_placement_toggled(enabled: bool) -> void:
	if shadow_test_tool != null:
		shadow_test_tool.set_active(enabled)

func _on_shadow_test_placement_state_changed(enabled: bool) -> void:
	if shadow_place_button != null and is_instance_valid(shadow_place_button):
		shadow_place_button.set_pressed_no_signal(enabled)

func _spawn_shadow_benchmark_layout() -> void:
	if shadow_test_tool != null and shadow_test_tool.has_method("spawn_benchmark_layout"):
		shadow_test_tool.spawn_benchmark_layout()

func _clear_shadow_test_cubes() -> void:
	if shadow_test_tool != null:
		shadow_test_tool.clear_placed_cubes()

func _clear_context_box() -> void:
	shadow_place_button = null
	for c in context_box.get_children():
		c.queue_free()
	curve_straight_btn = null
	curve_cubic_btn = null
	curve_quad_btn = null
	curve_arc_btn = null
	snap_node_check = null
	snap_road_check = null
	snap_angle_check = null
	snap_parent_angle_check = null
	snap_grid_check = null
	snap_trajectory_check = null
	snap_curve_check = null
	snap_tangent_check = null
	snap_distance_check = null
	block_guides_check = null
	move_angle_check = null
	move_tangent_check = null
	move_trajectory_check = null
	move_grid_check = null
	move_distance_check = null
	auto_intersect_check = null
	angle_snap_step_input = null
	grid_snap_size_input = null
	distance_snap_increment_input = null
	distance_snap_increment_slider = null
	trajectory_reach_input = null
	trajectory_reach_slider = null
	move_angle_step_input = null
	move_grid_size_input = null
	move_distance_increment_input = null
	move_distance_increment_slider = null
	select_info_label = null
	profile_option = null
	profile_name_input = null
	profile_category_input = null
	profile_width_input = null
	profile_left_lanes_input = null
	profile_right_lanes_input = null
	profile_direction_option = null
	profile_speed_input = null
	profile_surface_input = null
	profile_left_sidewalk_input = null
	profile_right_sidewalk_input = null
	profile_left_shoulder_input = null
	profile_right_shoulder_input = null
	profile_center_style_option = null
	profile_center_color_option = null
	profile_lane_style_option = null
	profile_lane_color_option = null
	profile_edge_color_option = null
	profile_curb_height_input = null
	profile_curb_width_input = null
	profile_terrain_blend_width_input = null
	profile_terrain_offset_input = null
	profile_status_label = null
	profile_editor_box = null
	profile_editor_toggle = null

func _build_road_panel() -> void:
	var lbl := Label.new(); lbl.text = "Curve kind (Alt+C)"
	context_box.add_child(lbl)
	var hbox := HBoxContainer.new(); hbox.add_theme_constant_override("separation", 4)
	context_box.add_child(hbox)
	curve_straight_btn = _make_toggle_button("Straight", func(): _set_curve_kind(0)); hbox.add_child(curve_straight_btn)
	curve_cubic_btn = _make_toggle_button("Cubic", func(): _set_curve_kind(1)); hbox.add_child(curve_cubic_btn)
	curve_quad_btn = _make_toggle_button("Quadratic", func(): _set_curve_kind(2)); hbox.add_child(curve_quad_btn)
	curve_arc_btn = _make_toggle_button("Arc", func(): _set_curve_kind(3)); hbox.add_child(curve_arc_btn)
	var curve_hint := Label.new(); curve_hint.text = "Arc: start, end, then a point on the arc."; curve_hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART; context_box.add_child(curve_hint)
	snap_node_check = _make_checkbox("Node snap (Alt+N)", _on_snap_node_toggled); context_box.add_child(snap_node_check)
	snap_road_check = _make_checkbox("Road snap (Alt+S)", _on_snap_road_toggled); context_box.add_child(snap_road_check)
	snap_angle_check = _make_checkbox("Angle snap (Alt+G)", _on_snap_angle_toggled); context_box.add_child(snap_angle_check)
	snap_parent_angle_check = _make_checkbox("Angles relative to parent (Alt+J)", _on_snap_parent_angle_toggled); context_box.add_child(snap_parent_angle_check)
	snap_parent_angle_check.tooltip_text = "When angle snap is enabled, use the connected road's outward endpoint tangent as a soft angle reference."
	snap_tangent_check = _make_checkbox("Soft parent-tangent snap (Alt+H)", _on_snap_tangent_toggled); context_box.add_child(snap_tangent_check)
	snap_tangent_check.tooltip_text = "Very gently bias toward the connected road's outward direction within 25 degrees; it never locks to the tangent."
	var angle_step_label := Label.new(); angle_step_label.text = "Angle increment (degrees)"; context_box.add_child(angle_step_label)
	angle_snap_step_input = _make_spin(1.0, 90.0, 1.0)
	angle_snap_step_input.value_changed.connect(_on_angle_snap_step_changed)
	context_box.add_child(angle_snap_step_input)
	snap_trajectory_check = _make_checkbox("Road trajectory snap (Alt+T)", _on_snap_trajectory_toggled); context_box.add_child(snap_trajectory_check)
	snap_trajectory_check.tooltip_text = "Project onto nearby outward road tangents up to the configured reach; the guide appears within 14 m and snaps within 8 m."
	var trajectory_reach_label := Label.new(); trajectory_reach_label.text = "Trajectory reach (m)"; context_box.add_child(trajectory_reach_label)
	trajectory_reach_input = _make_spin(30.0, 500.0, 5.0)
	trajectory_reach_input.value_changed.connect(_on_trajectory_reach_changed)
	context_box.add_child(trajectory_reach_input)
	trajectory_reach_slider = HSlider.new()
	trajectory_reach_slider.min_value = 30.0
	trajectory_reach_slider.max_value = 500.0
	trajectory_reach_slider.step = 5.0
	trajectory_reach_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	trajectory_reach_slider.value_changed.connect(_on_trajectory_reach_changed)
	context_box.add_child(trajectory_reach_slider)
	snap_grid_check = _make_checkbox("Grid snap (Alt+Y)", _on_snap_grid_toggled); context_box.add_child(snap_grid_check)
	var grid_size_label := Label.new(); grid_size_label.text = "Grid spacing (m)"; context_box.add_child(grid_size_label)
	grid_snap_size_input = _make_spin(0.1, 100.0, 0.1)
	grid_snap_size_input.value_changed.connect(_on_grid_snap_size_changed)
	context_box.add_child(grid_snap_size_input)
	snap_distance_check = _make_checkbox("Distance increment snap (Alt+I)", _on_snap_distance_toggled); context_box.add_child(snap_distance_check)
	snap_distance_check.tooltip_text = "Softly snaps segment length when the cursor is already within 20% (up to 1 m) of an increment; tick guides mark intervals."
	block_guides_check = _make_checkbox("Block spacing guides (Alt+B)", _on_block_guides_toggled); context_box.add_child(block_guides_check)
	block_guides_check.tooltip_text = "Show distance ticks and the live ruler while hovering a road preview, independently of distance snapping."
	var distance_label := Label.new(); distance_label.text = "Distance increment (m)"; context_box.add_child(distance_label)
	distance_snap_increment_input = _make_spin(0.5, 50.0, 0.5)
	distance_snap_increment_input.value_changed.connect(_on_distance_snap_increment_changed)
	context_box.add_child(distance_snap_increment_input)
	distance_snap_increment_slider = HSlider.new()
	distance_snap_increment_slider.min_value = 0.5
	distance_snap_increment_slider.max_value = 50.0
	distance_snap_increment_slider.step = 0.5
	distance_snap_increment_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	distance_snap_increment_slider.value_changed.connect(_on_distance_snap_increment_changed)
	context_box.add_child(distance_snap_increment_slider)
	var distance_hint := Label.new(); distance_hint.text = "Grid takes priority over distance when both snaps are enabled."; distance_hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART; context_box.add_child(distance_hint)
	snap_curve_check = _make_checkbox("Curve endpoint tangent alignment (Alt+F)", _on_snap_curve_toggled); context_box.add_child(snap_curve_check)
	snap_curve_check.tooltip_text = "Align cubic handles with endpoint roads; fit quadratic curves to both endpoint tangents when possible."
	auto_intersect_check = _make_checkbox("Auto-intersect (Alt+X)", _on_auto_intersect_toggled); context_box.add_child(auto_intersect_check)
	context_box.add_child(HSeparator.new())
	var profile_title := Label.new(); profile_title.text = "Road profile"; context_box.add_child(profile_title)
	profile_option = OptionButton.new(); context_box.add_child(profile_option)
	profile_option.item_selected.connect(_on_profile_selected)
	profile_editor_toggle = Button.new()
	profile_editor_toggle.text = "Edit profile ▸"
	profile_editor_toggle.focus_mode = Control.FOCUS_NONE
	profile_editor_toggle.pressed.connect(_toggle_profile_editor)
	context_box.add_child(profile_editor_toggle)
	profile_editor_box = VBoxContainer.new()
	profile_editor_box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	profile_editor_box.visible = false
	context_box.add_child(profile_editor_box)
	profile_name_input = _make_line_edit("Profile name"); profile_editor_box.add_child(profile_name_input)
	profile_category_input = _make_line_edit("Road type/category (UI only)"); profile_editor_box.add_child(profile_category_input)
	profile_width_input = _make_spin(0.5, 100.0, 0.5)
	profile_left_lanes_input = _make_spin(0, 32, 1)
	profile_right_lanes_input = _make_spin(0, 32, 1)
	profile_left_lanes_input.value_changed.connect(_on_profile_lane_counts_changed)
	profile_right_lanes_input.value_changed.connect(_on_profile_lane_counts_changed)
	profile_speed_input = _make_spin(0.0, 100.0, 0.5)
	profile_left_sidewalk_input = _make_spin(0.0, 20.0, 0.25)
	profile_right_sidewalk_input = _make_spin(0.0, 20.0, 0.25)
	profile_left_shoulder_input = _make_spin(0.0, 20.0, 0.25)
	profile_right_shoulder_input = _make_spin(0.0, 20.0, 0.25)
	profile_curb_height_input = _make_spin(0.0, 0.5, 0.01)
	profile_curb_width_input = _make_spin(0.0, 0.5, 0.01)
	profile_terrain_blend_width_input = _make_spin(0.0, 20.0, 0.25)
	profile_terrain_blend_width_input.tooltip_text = "Terrain-textured transition strip beyond the sidewalk/shoulder. Set to 0 for shared city-block foundations."
	profile_terrain_offset_input = _make_spin(-50.0, 50.0, 0.25)
	profile_terrain_offset_input.tooltip_text = "Height above (+) or below (-) sampled terrain for Follow-elevation roads."
	profile_direction_option = OptionButton.new()
	profile_direction_option.add_item("Two-way"); profile_direction_option.set_item_metadata(0, "two_way")
	profile_direction_option.add_item("One-way A to B"); profile_direction_option.set_item_metadata(1, "one_way_a_to_b")
	profile_direction_option.add_item("One-way B to A"); profile_direction_option.set_item_metadata(2, "one_way_b_to_a")
	profile_direction_option.item_selected.connect(_on_profile_direction_changed)
	profile_surface_input = _make_line_edit("Surface/material key")
	profile_center_style_option = _make_option(["None", "Dashed", "Solid", "Solid double"], ["none", "dashed", "solid", "double"])
	profile_center_color_option = _make_option(["White", "Yellow"], ["white", "yellow"])
	profile_lane_style_option = _make_option(["None", "Dashed", "Solid", "Solid double"], ["none", "dashed", "solid", "double"])
	profile_lane_color_option = _make_option(["White", "Yellow"], ["white", "yellow"])
	profile_edge_color_option = _make_option(["White", "Yellow"], ["white", "yellow"])
	_add_profile_row("Width (m)", profile_width_input)
	_add_profile_row("Left (B to A)", profile_left_lanes_input, "Right (A to B)", profile_right_lanes_input)
	var traffic_hint := Label.new(); traffic_hint.text = "US right-hand traffic: A→B uses the right side. Set one side to 0 for one-way roads."; traffic_hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART; profile_editor_box.add_child(traffic_hint)
	_add_profile_row("Direction", profile_direction_option)
	var flip_btn := Button.new(); flip_btn.text = "Flip one-way direction"; flip_btn.pressed.connect(_flip_one_way_profile); profile_editor_box.add_child(flip_btn)
	_add_profile_row("Speed limit (m/s)", profile_speed_input)
	_add_profile_row("Surface", profile_surface_input)
	_add_profile_row("Sidewalk left / right", profile_left_sidewalk_input, "Right", profile_right_sidewalk_input)
	_add_profile_row("Shoulder left / right", profile_left_shoulder_input, "Right", profile_right_shoulder_input)
	_add_profile_row("Curb height / width", profile_curb_height_input, "Width", profile_curb_width_input)
	_add_profile_row("Terrain blend width (m)", profile_terrain_blend_width_input)
	_add_profile_row("Road height vs terrain (m)", profile_terrain_offset_input)
	profile_editor_box.add_child(HSeparator.new())
	var marking_title := Label.new(); marking_title.text = "Road markings"; profile_editor_box.add_child(marking_title)
	_add_profile_row("Center style / color", profile_center_style_option, "Color", profile_center_color_option)
	_add_profile_row("Lane style / color", profile_lane_style_option, "Color", profile_lane_color_option)
	_add_profile_row("Edge color", profile_edge_color_option)
	var profile_buttons := HBoxContainer.new(); profile_editor_box.add_child(profile_buttons)
	var save_profile_btn := Button.new(); save_profile_btn.text = "Save profile…"; save_profile_btn.pressed.connect(_open_profile_save_dialog); profile_buttons.add_child(save_profile_btn)
	var delete_profile_btn := Button.new(); delete_profile_btn.text = "Delete"; delete_profile_btn.pressed.connect(_delete_profile); profile_buttons.add_child(delete_profile_btn)
	profile_status_label = Label.new(); profile_editor_box.add_child(profile_status_label)
	_reload_road_profiles()
	_refresh_road_panel()

func _make_line_edit(placeholder_text: String) -> LineEdit:
	var field := LineEdit.new()
	field.placeholder_text = placeholder_text
	field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return field

func _make_option(labels: Array, values: Array) -> OptionButton:
	var option := OptionButton.new()
	for i in labels.size():
		option.add_item(str(labels[i]))
		option.set_item_metadata(i, str(values[i]))
	return option

func _select_option_value(option: OptionButton, value: String) -> void:
	for i in option.item_count:
		if str(option.get_item_metadata(i)) == value:
			option.select(i)
			return

func _make_spin(minimum: float, maximum: float, step: float) -> SpinBox:
	var field := SpinBox.new()
	field.min_value = minimum
	field.max_value = maximum
	field.step = step
	field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return field

func _add_profile_row(label_a: String, control_a: Control, label_b: String = "", control_b: Control = null) -> void:
	var row := HBoxContainer.new()
	profile_editor_box.add_child(row)
	var label := Label.new()
	label.text = label_a
	row.add_child(label)
	row.add_child(control_a)
	if control_b != null:
		var label2 := Label.new()
		label2.text = label_b
		row.add_child(label2)
		row.add_child(control_b)

func _reload_road_profiles(preferred_id: int = -1) -> void:
	if bridge == null or profile_option == null:
		return
	profile_cache = bridge.get_road_profiles()
	profile_option.clear()
	var chosen_index := -1
	for i in profile_cache.size():
		var profile: Dictionary = profile_cache[i]
		var display_name := str(profile.get("name", "Profile"))
		var display_category := str(profile.get("category", "Custom"))
		if display_name.length() > 24:
			display_name = display_name.substr(0, 21) + "..."
		if display_category.length() > 12:
			display_category = display_category.substr(0, 9) + "..."
		profile_option.add_item("%s  [%s]" % [display_name, display_category])
		profile_option.set_item_metadata(i, int(profile.get("id", -1)))
		var profile_id: int = int(profile.get("id", -1))
		if profile_id == preferred_id or (preferred_id < 0 and road_editor != null and profile_id == road_editor.selected_profile_id):
			chosen_index = i
	if profile_name_input != null:
		profile_option.add_item("+ Create New")
		profile_option.set_item_metadata(profile_option.item_count - 1, "__create_new__")
	if chosen_index < 0 and not profile_cache.is_empty():
		chosen_index = 0
	if chosen_index >= 0:
		profile_option.select(chosen_index)
		if profile_name_input != null:
			_on_profile_selected(chosen_index)
		else:
			_on_profile_assignment_selected(chosen_index)

func _unique_profile_name(requested_name: String) -> String:
	var base_name := requested_name.strip_edges()
	if base_name.is_empty():
		base_name = "New Profile"
	var existing_names: Dictionary = {}
	if bridge != null:
		for profile in bridge.get_road_profiles():
			existing_names[str(profile.get("name", "")).to_lower()] = true
	var candidate := base_name
	var suffix := 2
	while existing_names.has(candidate.to_lower()):
		candidate = "%s %d" % [base_name, suffix]
		suffix += 1
	return candidate

func _create_new_profile_from_selection() -> void:
	if bridge == null or profile_name_input == null:
		return
	var values := _profile_values()
	values[0] = _unique_profile_name("New Profile")
	var args := _profile_commit_arguments(values)
	var new_id: int = bridge.create_road_profile(args[0], args[1], args[2], args[3], args[4], args[5], args[6], args[7], args[8], args[9], args[10], args[11], args[12])
	if new_id >= 0:
		_reload_road_profiles(new_id)
		profile_status_label.text = "New profile created. Rename and edit it, then save the city (Ctrl+S) to persist it."
	else:
		profile_status_label.text = "New profile creation failed."

func _on_profile_assignment_selected(index: int) -> void:
	if index < 0 or index >= profile_cache.size():
		return
	selected_profile_id = int(profile_cache[index].get("id", -1))
	if road_editor != null:
		road_editor.selected_profile_id = selected_profile_id

func _on_profile_selected(index: int) -> void:
	if index < 0:
		return
	if index < profile_option.item_count and str(profile_option.get_item_metadata(index)) == "__create_new__":
		_create_new_profile_from_selection()
		return
	if index >= profile_cache.size():
		return
	var profile: Dictionary = profile_cache[index]
	selected_profile_id = int(profile.get("id", -1))
	if road_editor != null:
		road_editor.selected_profile_id = selected_profile_id
	profile_name_input.text = str(profile.get("name", ""))
	profile_category_input.text = str(profile.get("category", "Small"))
	profile_width_input.value = float(profile.get("width", 6.0))
	profile_left_lanes_input.value = int(profile.get("left_lanes", 1))
	profile_right_lanes_input.value = int(profile.get("right_lanes", 1))
	profile_speed_input.value = float(profile.get("speed_limit", 8.0))
	profile_surface_input.text = str(profile.get("surface", "asphalt"))
	profile_left_sidewalk_input.value = float(profile.get("left_sidewalk_width", 1.5))
	profile_right_sidewalk_input.value = float(profile.get("right_sidewalk_width", 1.5))
	profile_left_shoulder_input.value = float(profile.get("left_shoulder_width", 0.25))
	profile_right_shoulder_input.value = float(profile.get("right_shoulder_width", 0.25))
	profile_curb_height_input.value = float(profile.get("curb_height", 0.15))
	profile_curb_width_input.value = float(profile.get("curb_width", 0.15))
	profile_terrain_blend_width_input.value = float(profile.get("terrain_blend_width", 1.5))
	profile_terrain_offset_input.value = float(profile.get("terrain_offset", 0.0))
	_select_option_value(profile_center_style_option, str(profile.get("center_marking_style", "dashed")))
	_select_option_value(profile_center_color_option, str(profile.get("center_marking_color", "yellow")))
	_select_option_value(profile_lane_style_option, str(profile.get("lane_marking_style", "dashed")))
	_select_option_value(profile_lane_color_option, str(profile.get("lane_marking_color", "white")))
	_select_option_value(profile_edge_color_option, str(profile.get("edge_marking_color", "white")))
	var direction := str(profile.get("direction", "two_way"))
	for i in 3:
		if str(profile_direction_option.get_item_metadata(i)) == direction:
			profile_direction_option.select(i)
			break

func _profile_values() -> Array:
	var direction := str(profile_direction_option.get_item_metadata(profile_direction_option.selected))
	var left_lanes := int(profile_left_lanes_input.value)
	var right_lanes := int(profile_right_lanes_input.value)
	if direction == "one_way_a_to_b":
		right_lanes = max(right_lanes + left_lanes, 1)
		left_lanes = 0
	elif direction == "one_way_b_to_a":
		left_lanes = max(left_lanes + right_lanes, 1)
		right_lanes = 0
	if left_lanes + right_lanes > 32:
		if direction == "one_way_a_to_b":
			right_lanes = 32
		elif direction == "one_way_b_to_a":
			left_lanes = 32
		else:
			right_lanes = 32 - left_lanes
	return [
		profile_name_input.text, profile_category_input.text, profile_width_input.value,
		left_lanes, right_lanes, direction, profile_speed_input.value, profile_surface_input.text,
		profile_left_sidewalk_input.value, profile_right_sidewalk_input.value,
		profile_left_shoulder_input.value, profile_right_shoulder_input.value,
		str(profile_center_style_option.get_item_metadata(profile_center_style_option.selected)),
		str(profile_center_color_option.get_item_metadata(profile_center_color_option.selected)),
		str(profile_lane_style_option.get_item_metadata(profile_lane_style_option.selected)),
		str(profile_lane_color_option.get_item_metadata(profile_lane_color_option.selected)),
		str(profile_edge_color_option.get_item_metadata(profile_edge_color_option.selected)),
		profile_curb_height_input.value, profile_curb_width_input.value,
		profile_terrain_blend_width_input.value, profile_terrain_offset_input.value
	]

func _on_profile_lane_counts_changed(_value: float) -> void:
	if profile_left_lanes_input == null or profile_right_lanes_input == null:
		return
	var left := int(profile_left_lanes_input.value)
	var right := int(profile_right_lanes_input.value)
	if left == 0 and right > 0:
		_select_option_value(profile_direction_option, "one_way_a_to_b")
	elif right == 0 and left > 0:
		_select_option_value(profile_direction_option, "one_way_b_to_a")
	elif left > 0 and right > 0:
		_select_option_value(profile_direction_option, "two_way")

func _on_profile_direction_changed(_index: int) -> void:
	var direction := str(profile_direction_option.get_item_metadata(profile_direction_option.selected))
	if direction == "one_way_a_to_b":
		profile_right_lanes_input.value = max(profile_left_lanes_input.value + profile_right_lanes_input.value, 1)
		profile_left_lanes_input.value = 0
	elif direction == "one_way_b_to_a":
		profile_left_lanes_input.value = max(profile_left_lanes_input.value + profile_right_lanes_input.value, 1)
		profile_right_lanes_input.value = 0
	else:
		var total_lanes: int = maxi(int(profile_left_lanes_input.value) + int(profile_right_lanes_input.value), 2)
		if profile_left_lanes_input.value == 0 or profile_right_lanes_input.value == 0:
			var left_count: int = total_lanes / 2
			profile_left_lanes_input.value = left_count
			profile_right_lanes_input.value = total_lanes - left_count

func _flip_one_way_profile() -> void:
	var direction := str(profile_direction_option.get_item_metadata(profile_direction_option.selected))
	if direction == "one_way_a_to_b":
		_select_option_value(profile_direction_option, "one_way_b_to_a")
		var lanes := profile_right_lanes_input.value
		profile_right_lanes_input.value = 0
		profile_left_lanes_input.value = lanes
	elif direction == "one_way_b_to_a":
		_select_option_value(profile_direction_option, "one_way_a_to_b")
		var lanes := profile_left_lanes_input.value
		profile_left_lanes_input.value = 0
		profile_right_lanes_input.value = lanes
	else:
		return
	var sidewalk := profile_left_sidewalk_input.value
	profile_left_sidewalk_input.value = profile_right_sidewalk_input.value
	profile_right_sidewalk_input.value = sidewalk
	var shoulder := profile_left_shoulder_input.value
	profile_left_shoulder_input.value = profile_right_shoulder_input.value
	profile_right_shoulder_input.value = shoulder

func _toggle_profile_editor() -> void:
	if profile_editor_box == null or profile_editor_toggle == null:
		return
	profile_editor_box.visible = not profile_editor_box.visible
	profile_editor_toggle.text = "Edit profile ▾" if profile_editor_box.visible else "Edit profile ▸"

func _open_profile_save_dialog() -> void:
	if bridge == null or selected_profile_id < 0 or profile_save_dialog == null:
		return
	profile_save_dialog.popup_centered()

func _on_profile_save_duplicate_confirmed() -> void:
	profile_save_dialog.hide()
	_commit_profile_duplicate()

func _on_profile_save_custom_action(action: StringName) -> void:
	profile_save_dialog.hide()
	if action == &"update_existing":
		_commit_profile_update()

func _profile_commit_arguments(values: Array) -> Array:
	return [
		values[0], values[1], values[2], values[3], values[4], values[5],
		values[6], values[7], Vector2(values[8], values[9]), Vector2(values[10], values[11]),
		PackedStringArray([values[12], values[13], values[14], values[15], values[16]]),
		Vector2(values[17], values[18]), Vector2(values[19], values[20])
	]

func _commit_profile_update() -> void:
	if bridge == null or selected_profile_id < 0:
		return
	var values := _profile_values()
	var args := _profile_commit_arguments(values)
	if bridge.update_road_profile(selected_profile_id, args[0], args[1], args[2], args[3], args[4], args[5], args[6], args[7], args[8], args[9], args[10], args[11], args[12]):
		_reload_road_profiles(selected_profile_id)
		profile_status_label.text = "Existing profile updated; all roads using it are affected. Save the city (Ctrl+S) to persist it."
	else:
		profile_status_label.text = "Profile update failed."

func _commit_profile_duplicate() -> void:
	if bridge == null or profile_name_input == null:
		return
	var values := _profile_values()
	values[0] = _unique_profile_name(str(values[0]) + " Copy")
	var args := _profile_commit_arguments(values)
	var new_id: int = bridge.create_road_profile(args[0], args[1], args[2], args[3], args[4], args[5], args[6], args[7], args[8], args[9], args[10], args[11], args[12])
	if new_id >= 0:
		_reload_road_profiles(new_id)
		profile_status_label.text = "Duplicate created. Existing roads are unchanged; assign the new profile where needed. Save the city (Ctrl+S) to persist it."
	else:
		profile_status_label.text = "Profile duplication failed."
func _delete_profile() -> void:
	if bridge == null or selected_profile_id < 0:
		return
	if bridge.delete_road_profile(selected_profile_id):
		_reload_road_profiles()
		profile_status_label.text = "Profile deleted. Save the city (Ctrl+S) to persist it."
	else:
		profile_status_label.text = "Cannot delete a profile still used by road segments."

func _apply_profile_to_selection() -> void:
	if bridge == null or select_editor == null or selected_profile_id < 0:
		return
	var applied := 0
	for item in select_editor.selection:
		if item.get("kind", "") == "segment":
			if bridge.set_road_segment_profile(int(item.get("id", -1)), selected_profile_id):
				applied += 1
	profile_status_label.text = "Applied to %d selected segment(s). Save the city (Ctrl+S) to persist it." % applied

func _build_select_panel() -> void:
	select_info_label = Label.new()
	select_info_label.text = "Nothing selected"
	context_box.add_child(select_info_label)
	var hint := Label.new()
	hint.text = "Click to select • Shift+click to add\nDrag a node or segment to move/bend\nDrag curve handles to adjust control points\nShift+right-click segment to split\nDelete: remove selection"
	context_box.add_child(hint)
	context_box.add_child(HSeparator.new())
	var move_snap_title := Label.new()
	move_snap_title.text = "Move snapping (independent of Road mode)"
	context_box.add_child(move_snap_title)
	move_angle_check = _make_checkbox("Soft angle snap", _on_move_angle_toggled)
	context_box.add_child(move_angle_check)
	var move_angle_label := Label.new(); move_angle_label.text = "Move angle increment (degrees)"; context_box.add_child(move_angle_label)
	move_angle_step_input = _make_spin(1.0, 90.0, 1.0)
	move_angle_step_input.value_changed.connect(_on_move_angle_step_changed)
	context_box.add_child(move_angle_step_input)
	move_tangent_check = _make_checkbox("Soft parent-tangent snap", _on_move_tangent_toggled)
	move_tangent_check.tooltip_text = "Bias node movement toward an incident road's outward direction only when close."
	context_box.add_child(move_tangent_check)
	move_trajectory_check = _make_checkbox("Road trajectory snap", _on_move_trajectory_toggled)
	context_box.add_child(move_trajectory_check)
	move_grid_check = _make_checkbox("Grid snap", _on_move_grid_toggled)
	context_box.add_child(move_grid_check)
	var move_grid_label := Label.new(); move_grid_label.text = "Move grid spacing (m)"; context_box.add_child(move_grid_label)
	move_grid_size_input = _make_spin(0.1, 100.0, 0.1)
	move_grid_size_input.value_changed.connect(_on_move_grid_size_changed)
	context_box.add_child(move_grid_size_input)
	move_distance_check = _make_checkbox("Distance increment snap", _on_move_distance_toggled)
	context_box.add_child(move_distance_check)
	var move_distance_label := Label.new(); move_distance_label.text = "Move distance increment (m)"; context_box.add_child(move_distance_label)
	move_distance_increment_input = _make_spin(0.5, 50.0, 0.5)
	move_distance_increment_input.value_changed.connect(_on_move_distance_increment_changed)
	context_box.add_child(move_distance_increment_input)
	move_distance_increment_slider = HSlider.new()
	move_distance_increment_slider.min_value = 0.5
	move_distance_increment_slider.max_value = 50.0
	move_distance_increment_slider.step = 0.5
	move_distance_increment_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	move_distance_increment_slider.value_changed.connect(_on_move_distance_increment_changed)
	context_box.add_child(move_distance_increment_slider)
	var move_snap_hint := Label.new()
	move_snap_hint.text = "Distance snap only engages near an increment. Grid takes priority over distance; trajectory takes priority over grid."
	move_snap_hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	context_box.add_child(move_snap_hint)
	context_box.add_child(HSeparator.new())
	var profile_label := Label.new(); profile_label.text = "Assign road profile"; context_box.add_child(profile_label)
	profile_option = OptionButton.new(); context_box.add_child(profile_option)
	profile_option.item_selected.connect(_on_profile_assignment_selected)
	var apply_profile_btn := Button.new(); apply_profile_btn.text = "Apply to selected segments"
	apply_profile_btn.pressed.connect(_apply_profile_to_selection); context_box.add_child(apply_profile_btn)
	profile_status_label = Label.new(); context_box.add_child(profile_status_label)
	_reload_road_profiles()
	_refresh_select_panel()

func _build_destruction_panel() -> void:
	var lbl := Label.new()
	lbl.text = "Hover to highlight red, click to delete.\nEsc to exit."
	context_box.add_child(lbl)

func _build_terrain_panel() -> void:
	var title := Label.new()
	title.text = "Terrain sculpting"
	context_box.add_child(title)
	var hint := Label.new()
	hint.text = "Left-drag to sculpt. The radius is shown in metres at the cursor. Ctrl+Z undoes the last stroke."
	hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	context_box.add_child(hint)

	var tool_label := Label.new()
	tool_label.text = "Brush operation"
	context_box.add_child(tool_label)
	terrain_tool_option = OptionButton.new()
	terrain_tool_option.add_item("Raise")
	terrain_tool_option.add_item("Lower")
	terrain_tool_option.add_item("Smooth")
	terrain_tool_option.add_item("Flatten to stroke-start elevation")
	terrain_tool_option.add_item("Level broad area (soft edge)")
	terrain_tool_option.item_selected.connect(func(_index: int): _configure_terrain_brush())
	context_box.add_child(terrain_tool_option)

	var radius_label := Label.new()
	radius_label.text = "Brush radius (m)"
	context_box.add_child(radius_label)
	terrain_radius_input = _make_spin(2.0, 512.0, 1.0)
	terrain_radius_input.value = 12.0
	terrain_radius_input.value_changed.connect(func(_value: float): _configure_terrain_brush())
	context_box.add_child(terrain_radius_input)

	var strength_label := Label.new()
	strength_label.text = "Strength (m/s for raise/lower; blend/s for other tools)"
	strength_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	context_box.add_child(strength_label)
	terrain_strength_input = _make_spin(0.5, 50.0, 0.5)
	terrain_strength_input.value = 4.0
	terrain_strength_input.value_changed.connect(func(_value: float): _configure_terrain_brush())
	context_box.add_child(terrain_strength_input)

	var undo_button := Button.new()
	undo_button.text = "Undo last terrain stroke"
	undo_button.focus_mode = Control.FOCUS_NONE
	undo_button.pressed.connect(_undo_terrain_stroke)
	context_box.add_child(undo_button)
	terrain_status_label = Label.new()
	terrain_status_label.text = "Height data is stored in 5 cm steps. Save the city with Ctrl+S."
	terrain_status_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	context_box.add_child(terrain_status_label)
	_configure_terrain_brush()

func _configure_terrain_brush() -> void:
	if terrain_editor == null or terrain_tool_option == null:
		return
	terrain_editor.configure_brush(
		terrain_tool_option.selected,
		terrain_radius_input.value,
		terrain_strength_input.value,
	)

func _undo_terrain_stroke() -> void:
	if terrain_editor != null and terrain_editor.undo_last_stroke():
		terrain_status_label.text = "Last terrain stroke undone."
	else:
		terrain_status_label.text = "No terrain stroke to undo."

func _make_toggle_button(label: String, cb: Callable) -> Button:
	var b := Button.new(); b.text = label; b.toggle_mode = true
	b.focus_mode = Control.FOCUS_NONE; b.pressed.connect(cb); return b

func _make_checkbox(label: String, cb: Callable) -> CheckBox:
	var c := CheckBox.new(); c.text = label
	c.focus_mode = Control.FOCUS_NONE; c.toggled.connect(cb); return c

func _set_curve_kind(kind: int) -> void:
	if road_editor: road_editor.set_curve_kind(kind)
	_refresh_road_panel()

func _on_snap_node_toggled(pressed: bool) -> void:
	if road_editor: road_editor.snap_nodes_enabled = pressed
func _on_snap_road_toggled(pressed: bool) -> void:
	if road_editor: road_editor.snap_roads_enabled = pressed
func _on_snap_angle_toggled(pressed: bool) -> void:
	if road_editor: road_editor.angle_snap_enabled = pressed
func _on_snap_parent_angle_toggled(pressed: bool) -> void:
	if road_editor: road_editor.angle_snap_relative_to_parent = pressed
func _on_snap_grid_toggled(pressed: bool) -> void:
	if road_editor: road_editor.grid_snap_enabled = pressed
func _on_snap_trajectory_toggled(pressed: bool) -> void:
	if road_editor: road_editor.trajectory_snap_enabled = pressed
func _on_trajectory_reach_changed(value: float) -> void:
	if road_editor: road_editor.trajectory_snap_reach_m = value
	if trajectory_reach_input: trajectory_reach_input.set_value_no_signal(value)
	if trajectory_reach_slider: trajectory_reach_slider.set_value_no_signal(value)
func _on_angle_snap_step_changed(value: float) -> void:
	if road_editor: road_editor.angle_snap_step_deg = value
func _on_grid_snap_size_changed(value: float) -> void:
	if road_editor: road_editor.grid_snap_size = value
func _on_snap_distance_toggled(pressed: bool) -> void:
	if road_editor: road_editor.distance_snap_enabled = pressed
func _on_block_guides_toggled(pressed: bool) -> void:
	if road_editor: road_editor.block_spacing_guides_enabled = pressed
func _on_distance_snap_increment_changed(value: float) -> void:
	if road_editor: road_editor.distance_snap_increment = value
	if distance_snap_increment_input: distance_snap_increment_input.set_value_no_signal(value)
	if distance_snap_increment_slider: distance_snap_increment_slider.set_value_no_signal(value)
func _on_snap_curve_toggled(pressed: bool) -> void:
	if road_editor: road_editor.curve_snap_enabled = pressed
func _on_snap_tangent_toggled(pressed: bool) -> void:
	if road_editor: road_editor.tangent_snap_enabled = pressed
func _on_auto_intersect_toggled(pressed: bool) -> void:
	if road_editor: road_editor.auto_intersect_enabled = pressed

func _on_move_angle_toggled(pressed: bool) -> void:
	if select_editor: select_editor.move_angle_snap_enabled = pressed
func _on_move_angle_step_changed(value: float) -> void:
	if select_editor: select_editor.move_angle_snap_step_deg = value
func _on_move_tangent_toggled(pressed: bool) -> void:
	if select_editor: select_editor.move_tangent_snap_enabled = pressed
func _on_move_trajectory_toggled(pressed: bool) -> void:
	if select_editor: select_editor.move_trajectory_snap_enabled = pressed
func _on_move_grid_toggled(pressed: bool) -> void:
	if select_editor: select_editor.move_grid_snap_enabled = pressed
func _on_move_grid_size_changed(value: float) -> void:
	if select_editor: select_editor.move_grid_snap_size = value
func _on_move_distance_toggled(pressed: bool) -> void:
	if select_editor: select_editor.move_distance_snap_enabled = pressed
func _on_move_distance_increment_changed(value: float) -> void:
	if select_editor: select_editor.move_distance_snap_increment = value
	if move_distance_increment_input: move_distance_increment_input.set_value_no_signal(value)
	if move_distance_increment_slider: move_distance_increment_slider.set_value_no_signal(value)

func _refresh_road_panel() -> void:
	if road_editor == null: return
	if curve_straight_btn: curve_straight_btn.set_pressed_no_signal(road_editor.curve_kind == 0)
	if curve_cubic_btn: curve_cubic_btn.set_pressed_no_signal(road_editor.curve_kind == 1)
	if curve_quad_btn: curve_quad_btn.set_pressed_no_signal(road_editor.curve_kind == 2)
	if curve_arc_btn: curve_arc_btn.set_pressed_no_signal(road_editor.curve_kind == 3)
	if snap_node_check: snap_node_check.set_pressed_no_signal(road_editor.snap_nodes_enabled)
	if snap_road_check: snap_road_check.set_pressed_no_signal(road_editor.snap_roads_enabled)
	if snap_angle_check: snap_angle_check.set_pressed_no_signal(road_editor.angle_snap_enabled)
	if snap_parent_angle_check: snap_parent_angle_check.set_pressed_no_signal(road_editor.angle_snap_relative_to_parent)
	if snap_grid_check: snap_grid_check.set_pressed_no_signal(road_editor.grid_snap_enabled)
	if snap_trajectory_check: snap_trajectory_check.set_pressed_no_signal(road_editor.trajectory_snap_enabled)
	if snap_curve_check: snap_curve_check.set_pressed_no_signal(road_editor.curve_snap_enabled)
	if snap_tangent_check: snap_tangent_check.set_pressed_no_signal(road_editor.tangent_snap_enabled)
	if snap_distance_check: snap_distance_check.set_pressed_no_signal(road_editor.distance_snap_enabled)
	if block_guides_check: block_guides_check.set_pressed_no_signal(road_editor.block_spacing_guides_enabled)
	if angle_snap_step_input: angle_snap_step_input.set_value_no_signal(road_editor.angle_snap_step_deg)
	if grid_snap_size_input: grid_snap_size_input.set_value_no_signal(road_editor.grid_snap_size)
	if distance_snap_increment_input: distance_snap_increment_input.set_value_no_signal(road_editor.distance_snap_increment)
	if distance_snap_increment_slider: distance_snap_increment_slider.set_value_no_signal(road_editor.distance_snap_increment)
	if trajectory_reach_input: trajectory_reach_input.set_value_no_signal(road_editor.trajectory_snap_reach_m)
	if trajectory_reach_slider: trajectory_reach_slider.set_value_no_signal(road_editor.trajectory_snap_reach_m)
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
	if move_angle_check: move_angle_check.set_pressed_no_signal(select_editor.move_angle_snap_enabled)
	if move_tangent_check: move_tangent_check.set_pressed_no_signal(select_editor.move_tangent_snap_enabled)
	if move_trajectory_check: move_trajectory_check.set_pressed_no_signal(select_editor.move_trajectory_snap_enabled)
	if move_grid_check: move_grid_check.set_pressed_no_signal(select_editor.move_grid_snap_enabled)
	if move_distance_check: move_distance_check.set_pressed_no_signal(select_editor.move_distance_snap_enabled)
	if move_angle_step_input: move_angle_step_input.set_value_no_signal(select_editor.move_angle_snap_step_deg)
	if move_grid_size_input: move_grid_size_input.set_value_no_signal(select_editor.move_grid_snap_size)
	if move_distance_increment_input: move_distance_increment_input.set_value_no_signal(select_editor.move_distance_snap_increment)
	if move_distance_increment_slider: move_distance_increment_slider.set_value_no_signal(select_editor.move_distance_snap_increment)

func _process(_delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/editor_ui._process")
	_process_profiled(_delta)
	PerformanceMonitor.end_scope("Godot/editor_ui._process", profile_started)

func _process_profiled(_delta: float) -> void:
	if profile_option != null and profile_cache.is_empty() and bridge != null:
		_reload_road_profiles()
	_refresh_road_panel()
	_refresh_select_panel()

func _input(event: InputEvent) -> void:
	if context_dragging:
		if event is InputEventMouseMotion:
			context_panel.position = context_panel.get_global_mouse_position() - context_drag_offset
			_clamp_context_panel()
			get_viewport().set_input_as_handled()
		elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and not event.pressed:
			context_dragging = false
			get_viewport().set_input_as_handled()
	if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_TAB:
		visible = not visible
		get_viewport().set_input_as_handled()
