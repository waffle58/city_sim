extends Node

## Shared profiler. Each script records its own scopes; this node aggregates them.
@export var report_interval_seconds: float = 5.0
@export var print_to_console := true
@export var write_jsonl_log := true
const LOG_DIRECTORY := "user://performance_logs"

var _elapsed := 0.0
var _frame_times_ms: Array[float] = []
var _scope_stats: Dictionary = {}
var _log_file: FileAccess
var _log_path := ""

func _ready() -> void:
	if write_jsonl_log:
		_open_log()

func _exit_tree() -> void:
	if _log_file != null:
		_log_file.flush()
		_log_file.close()
		_log_file = null

func begin_scope(_scope_name: String) -> int:
	return Time.get_ticks_usec()

func end_scope(scope_name: String, started_usec: int) -> void:
	record_scope(scope_name, Time.get_ticks_usec() - started_usec)

func record_scope(scope_name: String, elapsed_usec: int) -> void:
	if elapsed_usec < 0:
		return
	var stats: Dictionary = _scope_stats.get(scope_name, {"calls": 0, "total_usec": 0, "max_usec": 0})
	stats["calls"] = int(stats["calls"]) + 1
	stats["total_usec"] = int(stats["total_usec"]) + elapsed_usec
	stats["max_usec"] = maxi(int(stats["max_usec"]), elapsed_usec)
	_scope_stats[scope_name] = stats

func record_event(event_name: String, metrics: Dictionary = {}) -> void:
	_write_record({"record_type": "event", "timestamp": Time.get_datetime_string_from_system(true), "event": event_name, "metrics": metrics})

func _process(delta: float) -> void:
	_elapsed += delta
	_frame_times_ms.append(delta * 1000.0)
	if _elapsed < report_interval_seconds:
		return
	_write_report()
	_elapsed = 0.0
	_frame_times_ms.clear()
	_scope_stats.clear()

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
		"profiling_model": "explicit per-script and per-Rust-scope aggregation"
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
		rust_scopes = bridge.drain_profile_samples()
	var scope_rows: Array[Dictionary] = []
	var scope_names: Array = _scope_stats.keys()
	scope_names.sort()
	for scope_name in scope_names:
		var stats: Dictionary = _scope_stats[scope_name]
		var calls := int(stats["calls"])
		var total_usec := int(stats["total_usec"])
		scope_rows.append({
			"name": scope_name, "calls": calls,
			"total_ms": float(total_usec) / 1000.0,
			"average_ms": float(total_usec) / maxf(float(calls), 1.0) / 1000.0,
			"max_ms": float(stats["max_usec"]) / 1000.0
		})
	for sample in rust_scopes:
		scope_rows.append(sample)
	var frame_avg := _average(_frame_times_ms)
	var engine := {
		"process_callbacks_ms": float(Performance.get_monitor(Performance.TIME_PROCESS)) * 1000.0,
		"physics_callbacks_ms": float(Performance.get_monitor(Performance.TIME_PHYSICS_PROCESS)) * 1000.0,
		"draw_calls": int(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME)),
		"primitives": int(Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)),
		"render_objects": int(Performance.get_monitor(Performance.RENDER_TOTAL_OBJECTS_IN_FRAME))
	}
	var report := {
		"record_type": "interval", "timestamp": Time.get_datetime_string_from_system(true),
		"duration_seconds": _elapsed,
		"frame_time": {
			"samples": _frame_times_ms.size(), "average_ms": frame_avg,
			"p50_ms": _percentile(_frame_times_ms, 0.50),
			"p95_ms": _percentile(_frame_times_ms, 0.95),
			"p99_ms": _percentile(_frame_times_ms, 0.99),
			"max_ms": _frame_times_ms.max() if not _frame_times_ms.is_empty() else 0.0
		},
		"engine": engine, "scopes": scope_rows
	}
	if print_to_console:
		print("[Profiler] %.1fs | frame avg %.3f ms p95 %.3f ms | engine process %.3f ms physics %.3f ms" % [
			_elapsed, frame_avg, report["frame_time"]["p95_ms"],
			engine["process_callbacks_ms"], engine["physics_callbacks_ms"]
		])
		for row in scope_rows:
			print("  %-42s calls=%-7d total=%8.3f ms avg=%7.4f ms max=%7.3f ms" % [
				str(row.get("name", "unknown")), int(row.get("calls", 0)),
				float(row.get("total_ms", 0.0)), float(row.get("average_ms", 0.0)),
				float(row.get("max_ms", 0.0))
			])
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
	var sorted := values.duplicate()
	sorted.sort()
	var index := clampi(int(ceil(float(sorted.size()) * fraction)) - 1, 0, sorted.size() - 1)
	return sorted[index]
