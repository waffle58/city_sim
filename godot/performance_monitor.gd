extends Node

## Lightweight in-game performance HUD and opt-in detailed profiler.
## Engine counters are kept separate from OS telemetry: unsupported readings
## are shown as unavailable rather than being inferred from unrelated metrics.

@export var hud_enabled_on_start := true
@export var hud_refresh_interval := 0.25
@export var report_interval_seconds := 5.0
@export var enable_detailed_scopes := false
@export var print_to_console := false
@export var write_jsonl_log := false

const LOG_DIRECTORY := "user://performance_logs"
const FRAME_HISTORY_SIZE := 120

var _elapsed := 0.0
var _hud_elapsed := 0.0
var _frame_times_ms: Array[float] = []
var _scope_stats: Dictionary = {}
var _log_file: FileAccess
var _log_path := ""
var _render_viewport: Viewport
var _render_measurements_enabled := false

var _panel: PanelContainer
var _fps_label: Label
var _frame_label: Label
var _consistency_label: Label
var _tick_label: Label
var _cpu_label: Label
var _gpu_label: Label
var _memory_label: Label
var _render_label: Label
var _telemetry_status_label: Label


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	_render_viewport = get_viewport()
	if _render_viewport != null:
		RenderingServer.viewport_set_measure_render_time(_render_viewport.get_viewport_rid(), true)
		_render_measurements_enabled = true
	_build_hud()
	get_viewport().size_changed.connect(_position_panel)
	_panel.visible = hud_enabled_on_start
	if write_jsonl_log:
		_open_log()

func _exit_tree() -> void:
	if _log_file != null:
		_log_file.flush()
		_log_file.close()
		_log_file = null

func _build_hud() -> void:
	_panel = PanelContainer.new()
	_panel.name = "PerformanceHud"
	_panel.set_anchors_preset(Control.PRESET_TOP_LEFT)
	_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_panel.custom_minimum_size.x = 356.0
	add_child(_panel)

	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_panel.add_child(scroll)
	var content := VBoxContainer.new()
	content.add_theme_constant_override("separation", 4)
	content.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(content)

	var heading := Label.new()
	heading.text = "PERFORMANCE  ·  F3 to toggle"
	heading.add_theme_font_size_override("font_size", 14)
	content.add_child(heading)

	_fps_label = _add_metric(content, "FPS")
	_frame_label = _add_metric(content, "Frame")
	_consistency_label = _add_metric(content, "Frame history")
	_tick_label = _add_metric(content, "Engine callbacks")
	_cpu_label = _add_metric(content, "CPU")
	_gpu_label = _add_metric(content, "GPU")
	_memory_label = _add_metric(content, "Memory")
	_render_label = _add_metric(content, "Rendering")
	_telemetry_status_label = Label.new()
	_telemetry_status_label.text = "N/A means no reliable cross-platform telemetry source."
	_telemetry_status_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_telemetry_status_label.add_theme_font_size_override("font_size", 10)
	content.add_child(_telemetry_status_label)
	call_deferred("_position_panel")

func _position_panel() -> void:
	if _panel == null or not is_instance_valid(_panel):
		return
	# Fit the HUD inside the actual viewport. A scroll container preserves every
	# metric on short windows instead of allowing the panel to run off-screen.
	var viewport_size := get_viewport().get_visible_rect().size
	var panel_width := minf(356.0, maxf(1.0, viewport_size.x - 24.0))
	var panel_height := minf(maxf(270.0, _panel.get_combined_minimum_size().y), maxf(1.0, viewport_size.y - 24.0))
	_panel.custom_minimum_size.x = panel_width
	_panel.offset_left = 12.0
	_panel.offset_top = minf(76.0, maxf(12.0, viewport_size.y - panel_height - 12.0))
	_panel.offset_right = 12.0 + panel_width
	_panel.offset_bottom = _panel.offset_top + panel_height


func _add_metric(parent: VBoxContainer, label: String) -> Label:
	var value := Label.new()
	value.text = label + ": collecting…"
	value.add_theme_font_size_override("font_size", 12)
	parent.add_child(value)
	return value

func _unhandled_key_input(event: InputEvent) -> void:
	if event is InputEventKey:
		var key_event: InputEventKey = event
		if not key_event.pressed or key_event.echo or key_event.keycode != KEY_F3:
			return
		var focused := get_viewport().gui_get_focus_owner()
		if focused is LineEdit or focused is TextEdit:
			return
		_panel.visible = not _panel.visible
		get_viewport().set_input_as_handled()

func begin_scope(_scope_name: String) -> int:
	if not enable_detailed_scopes:
		return -1
	return Time.get_ticks_usec()

func end_scope(scope_name: String, started_usec: int) -> void:
	if started_usec < 0:
		return
	record_scope(scope_name, Time.get_ticks_usec() - started_usec)

func record_scope(scope_name: String, elapsed_usec: int) -> void:
	if not enable_detailed_scopes or elapsed_usec < 0:
		return
	var stats: Dictionary = _scope_stats.get(scope_name, {"calls": 0, "total_usec": 0, "max_usec": 0})
	stats["calls"] = int(stats["calls"]) + 1
	stats["total_usec"] = int(stats["total_usec"]) + elapsed_usec
	stats["max_usec"] = maxi(int(stats["max_usec"]), elapsed_usec)
	_scope_stats[scope_name] = stats

func record_event(event_name: String, metrics: Dictionary = {}) -> void:
	if not write_jsonl_log:
		return
	_write_record({"record_type": "event", "timestamp": Time.get_datetime_string_from_system(true), "event": event_name, "metrics": metrics})

func _process(delta: float) -> void:
	_frame_times_ms.append(delta * 1000.0)
	if _frame_times_ms.size() > FRAME_HISTORY_SIZE:
		_frame_times_ms.pop_front()

	_hud_elapsed += delta
	_elapsed += delta

	if _panel.visible and _hud_elapsed >= hud_refresh_interval:
		_update_hud()
		_hud_elapsed = 0.0


	if _elapsed >= report_interval_seconds:
		if enable_detailed_scopes or print_to_console or write_jsonl_log:
			_write_report()
		else:
			_drain_rust_profile_samples()
		_elapsed = 0.0
		_scope_stats.clear()

func _drain_rust_profile_samples() -> void:
	var scene := get_tree().current_scene
	var bridge := scene.get_node_or_null("CityBridge") if scene != null else null
	if bridge != null and bridge.has_method("drain_profile_samples"):
		bridge.drain_profile_samples()

func _update_hud() -> void:
	var fps := Engine.get_frames_per_second()
	var current_frame_ms: float = _frame_times_ms.back() if not _frame_times_ms.is_empty() else 0.0
	_fps_label.text = "FPS: %d" % fps
	_frame_label.text = "Frame time: %.2f ms" % current_frame_ms
	_consistency_label.text = "Recent frame p95 / max: %.2f / %.2f ms" % [
		_percentile(_frame_times_ms, 0.95),
		_frame_times_ms.max() if not _frame_times_ms.is_empty() else 0.0
	]
	_tick_label.text = "Process callbacks: %.2f ms  |  Physics callbacks: %.2f ms" % [
		float(Performance.get_monitor(Performance.TIME_PROCESS)) * 1000.0,
		float(Performance.get_monitor(Performance.TIME_PHYSICS_PROCESS)) * 1000.0
	]
	var render_cpu_ms := -1.0
	var render_gpu_ms := -1.0
	if _render_measurements_enabled and _render_viewport != null:
		var viewport_rid := _render_viewport.get_viewport_rid()
		render_cpu_ms = RenderingServer.viewport_get_measured_render_time_cpu(viewport_rid)
		render_gpu_ms = RenderingServer.viewport_get_measured_render_time_gpu(viewport_rid)
	var frame_setup_cpu_ms := RenderingServer.get_frame_setup_time_cpu()
	_cpu_label.text = "CPU — Render: %s  |  Frame setup: %.2f ms  |  Utilization: unavailable" % [
		_format_ms(render_cpu_ms), frame_setup_cpu_ms
	]
	_gpu_label.text = "GPU — Render time: %s  |  Utilization: unavailable" % _format_ms(render_gpu_ms)
	_memory_label.text = "Memory — Engine: %s  |  Video: %s  |  System RAM: N/A  |  Process RSS: N/A" % [
		_format_bytes(float(Performance.get_monitor(Performance.MEMORY_STATIC))),
		_format_bytes(float(Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED)))
	]
	_render_label.text = "Render — Draw calls: %d  |  Objects: %d  |  Primitives: %d" % [
		int(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME)),
		int(Performance.get_monitor(Performance.RENDER_TOTAL_OBJECTS_IN_FRAME)),
		int(Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME))
	]

func _measured_render_time_cpu_ms() -> float:
	if not _render_measurements_enabled or _render_viewport == null:
		return -1.0
	var value := RenderingServer.viewport_get_measured_render_time_cpu(_render_viewport.get_viewport_rid())
	return value if value > 0.0 else -1.0

func _measured_render_time_gpu_ms() -> float:
	if not _render_measurements_enabled or _render_viewport == null:
		return -1.0
	var value := RenderingServer.viewport_get_measured_render_time_gpu(_render_viewport.get_viewport_rid())
	return value if value > 0.0 else -1.0

func _format_ms(value: float) -> String:
	return "%.2f ms" % value if value > 0.0 else "unavailable"

func _format_bytes(value: float) -> String:
	if value < 0.0:
		return "unavailable"
	if value < 1024.0:
		return "%.0f B" % value
	if value < 1024.0 * 1024.0:
		return "%.1f KiB" % (value / 1024.0)
	if value < 1024.0 * 1024.0 * 1024.0:
		return "%.1f MiB" % (value / (1024.0 * 1024.0))
	return "%.2f GiB" % (value / (1024.0 * 1024.0 * 1024.0))

func _open_log() -> void:
	var absolute_directory := ProjectSettings.globalize_path(LOG_DIRECTORY)
	var directory_error := DirAccess.make_dir_recursive_absolute(absolute_directory)
	if directory_error != OK:
		push_warning("Could not create profiler log directory: " + absolute_directory)
		return
	var stamp := Time.get_datetime_string_from_system(true).replace(":", "-")
	_log_path = LOG_DIRECTORY.path_join("city_sim_profile_%s_%d.jsonl" % [stamp, Time.get_ticks_msec()])
	_log_file = FileAccess.open(_log_path, FileAccess.WRITE)
	if _log_file == null:
		push_warning("Could not open profiler log: " + _log_path)
		return
	_write_record({
		"record_type": "session",
		"timestamp": Time.get_datetime_string_from_system(true),
		"engine_version": Engine.get_version_info(),
		"os": OS.get_name(),
		"window_size": {"width": DisplayServer.window_get_size().x, "height": DisplayServer.window_get_size().y},
		"report_interval_seconds": report_interval_seconds,
		"profiling_model": "opt-in explicit per-script and per-Rust-scope aggregation"
	})
	print("Performance log: %s" % _log_path)

func _write_record(record: Dictionary) -> void:
	if _log_file == null:
		return
	_log_file.store_line(JSON.stringify(record))
	_log_file.flush()

func _write_report() -> void:
	var scene := get_tree().current_scene
	var bridge := scene.get_node_or_null("CityBridge") if scene != null else null
	var rust_scopes: Array = []
	if bridge != null and bridge.has_method("drain_profile_samples"):
		var drained_samples: Array = bridge.drain_profile_samples()
		if enable_detailed_scopes:
			rust_scopes = drained_samples
	var scope_rows: Array[Dictionary] = []
	var scope_names: Array = _scope_stats.keys()
	scope_names.sort()
	for scope_name in scope_names:
		var stats: Dictionary = _scope_stats[scope_name]
		var calls := int(stats["calls"])
		var total_usec := int(stats["total_usec"])
		scope_rows.append({
			"name": scope_name, "calls": calls, "total_ms": float(total_usec) / 1000.0,
			"average_ms": float(total_usec) / maxf(float(calls), 1.0) / 1000.0,
			"max_ms": float(stats["max_usec"]) / 1000.0
		})
	for sample in rust_scopes:
		scope_rows.append(sample)
	var report := {
		"record_type": "interval",
		"timestamp": Time.get_datetime_string_from_system(true),
		"duration_seconds": _elapsed,
		"frame_time": {
			"samples": _frame_times_ms.size(),
			"average_ms": _average(_frame_times_ms),
			"p50_ms": _percentile(_frame_times_ms, 0.50),
			"p95_ms": _percentile(_frame_times_ms, 0.95),
			"p99_ms": _percentile(_frame_times_ms, 0.99),
			"max_ms": _frame_times_ms.max() if not _frame_times_ms.is_empty() else 0.0
		},
		"rendering": {
			"render_cpu_ms": _measured_render_time_cpu_ms(),
			"frame_setup_cpu_ms": RenderingServer.get_frame_setup_time_cpu(),
			"render_gpu_ms": _measured_render_time_gpu_ms()
		},
		"engine": {
			"process_callbacks_ms": float(Performance.get_monitor(Performance.TIME_PROCESS)) * 1000.0,
			"physics_callbacks_ms": float(Performance.get_monitor(Performance.TIME_PHYSICS_PROCESS)) * 1000.0,
			"draw_calls": int(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME)),
			"primitives": int(Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)),
			"render_objects": int(Performance.get_monitor(Performance.RENDER_TOTAL_OBJECTS_IN_FRAME)),
			"engine_static_memory_bytes": int(Performance.get_monitor(Performance.MEMORY_STATIC)),
			"video_memory_bytes": int(Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED))
		},
		"telemetry": {
			"system_cpu": null, "process_cpu": null, "gpu_utilization": null,
			"gpu_frame_time_ms": null, "system_memory": null, "process_resident_memory": null
		},
		"scopes": scope_rows
	}
	if print_to_console:
		print("[Profiler] %.1fs | frame avg %.3f ms p95 %.3f ms" % [
			_elapsed, report["frame_time"]["average_ms"], report["frame_time"]["p95_ms"]
		])
		for row in scope_rows:
			print("  %-42s calls=%-7d total=%8.3f ms avg=%7.4f ms max=%7.3f ms" % [
				str(row.get("name", "unknown")), int(row.get("calls", 0)),
				float(row.get("total_ms", 0.0)), float(row.get("average_ms", 0.0)),
				float(row.get("max_ms", 0.0))
			])
	if write_jsonl_log:
		_write_record(report)

func _average(values: Array[float]) -> float:
	if values.is_empty():
		return 0.0
	var total := 0.0
	for value in values:
		total += value
	return total / float(values.size())

func _percentile(values: Array[float], fraction: float) -> float:
	if values.is_empty():
		return 0.0
	var sorted_samples: Array = values.duplicate()
	sorted_samples.sort()
	var index := clampi(int(ceil(float(sorted_samples.size()) * fraction)) - 1, 0, sorted_samples.size() - 1)
	return float(sorted_samples[index])
