extends PanelContainer
## F3 developer overlay: frame timing, renderer load and test actions.

const Kit := preload("res://ui/ui_kit.gd")
const WeatherPanel := preload("res://ui/weather_panel.gd")
const FrameGraph := preload("res://ui/frame_graph.gd")
const TEXT_INTERVAL := 0.25

var weather_panel: Control
var weather_button: Button

var _main: Node3D
var _numbers: Label
var _graph: Control
var _paths: MeshInstance3D
## Roads revision the paths were built from.
var _paths_revision := 0
var _since_text := 0.0
var _frame_began := 0
## Main-thread time from the start of a frame's scripts to the start of drawing.
var _script_ms := 0.0


func setup(main: Node3D) -> void:
	_main = main
	set_anchors_and_offsets_preset(Control.PRESET_TOP_LEFT)
	position = Vector2(12, 12)
	visible = false
	var body := VBoxContainer.new()
	body.custom_minimum_size.x = 330
	body.add_theme_constant_override("separation", 6)
	add_child(body)
	body.add_child(Kit.label("DEVELOPER", "SectionLabel"))
	_graph = FrameGraph.new()
	_graph.custom_minimum_size = Vector2(330, 80)
	body.add_child(_graph)
	_numbers = Kit.label("")
	_numbers.add_theme_font_size_override("font_size", 14)
	body.add_child(_numbers)
	var spawn := HBoxContainer.new()
	body.add_child(spawn)
	for amount in [10, 100]:
		var button := Kit.button("Spawn %d citizens" % amount, _spawn.bind(amount))
		button.focus_mode = FOCUS_NONE
		button.size_flags_horizontal = SIZE_EXPAND_FILL
		spawn.add_child(button)
	var paths := CheckBox.new()
	paths.text = "Show lane and sidewalk paths"
	paths.focus_mode = FOCUS_NONE
	paths.toggled.connect(_show_paths)
	body.add_child(paths)
	weather_panel = WeatherPanel.new()
	get_parent().add_child(weather_panel)
	weather_panel.setup(main)
	Kit.glass(weather_panel)
	weather_button = Kit.button("Time and weather", func() -> void: weather_panel.visible = not weather_panel.visible)
	weather_button.focus_mode = FOCUS_NONE
	body.add_child(weather_button)
	visibility_changed.connect(_on_visibility)
	get_tree().process_frame.connect(_on_frame_began)
	RenderingServer.frame_pre_draw.connect(_on_scripts_done)


func _on_frame_began() -> void:
	_frame_began = Time.get_ticks_usec()


func _on_scripts_done() -> void:
	_script_ms = lerpf(_script_ms, (Time.get_ticks_usec() - _frame_began) / 1000.0, 0.1)


func _on_visibility() -> void:
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), visible)


func _process(delta: float) -> void:
	# The lines stay on screen with the panel closed, so this runs first.
	if _paths != null and _main.bridge.get_roads_revision() != _paths_revision:
		_show_paths(true)
	if not visible or _main == null:
		return
	_graph.push(delta * 1000.0)
	_since_text += delta
	if _since_text < TEXT_INTERVAL:
		return
	_since_text = 0.0
	var viewport := get_viewport().get_viewport_rid()
	var camera: Camera3D = _main.camera
	var at := camera.global_position
	_numbers.text = "%d fps   worst %.1f ms\nGPU %.1f ms   render CPU %.1f ms   script %.1f ms\n%d draw calls   %.2f M triangles\nVRAM %d MB   renderers waiting for %d\nCamera %.0f, %.0f, %.0f   zoom %.0f m" % [
		Engine.get_frames_per_second(), _graph.worst(),
		RenderingServer.viewport_get_measured_render_time_gpu(viewport),
		RenderingServer.viewport_get_measured_render_time_cpu(viewport) + RenderingServer.get_frame_setup_time_cpu(),
		_script_ms,
		Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
		Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME) / 1.0e6,
		Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED) / 1048576.0,
		_main.pending_work(), at.x, at.y, at.z, camera.distance]


func _spawn(amount: int) -> void:
	var added: int = _main.bridge.spawn_civs_at_road(amount)
	_main.ui.show_notice("Added %d citizens" % added if added > 0 else "Build a road first")


func _show_paths(on: bool) -> void:
	if _paths != null:
		_paths.queue_free()
		_paths = null
	if not on:
		return
	_paths_revision = _main.bridge.get_roads_revision()
	var data: Dictionary = _main.bridge.get_debug_paths_buffer()
	var mesh := ArrayMesh.new()
	var colors := {"lane_lines": Color(0.3, 0.8, 1.0), "sidewalk_lines": Color(0.5, 1.0, 0.5), "one_way_arrows": Color(1.0, 0.7, 0.3)}
	for key: String in colors:
		var points: PackedVector3Array = data.get(key, PackedVector3Array())
		if points.is_empty():
			continue
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = points
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_LINES, arrays)
		var material := StandardMaterial3D.new()
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		material.albedo_color = colors[key]
		material.no_depth_test = true
		mesh.surface_set_material(mesh.get_surface_count() - 1, material)
	_paths = MeshInstance3D.new()
	_paths.mesh = mesh
	_main.world.add_child(_paths)
