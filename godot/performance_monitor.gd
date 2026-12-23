extends Node

## Lightweight runtime profiler. Writes newline-delimited JSON records to
## user://performance_logs so runs can be compared without console spam.
@export var report_interval_seconds: float = 5.0
@export var warmup_seconds: float = 3.0

const LOG_DIRECTORY := "user://performance_logs"

var _elapsed := 0.0
var _warmup_elapsed := 0.0
var _frame_ms: Array[float] = []
var _process_ms: Array[float] = []
var _physics_ms: Array[float] = []
var _frames_over_16_ms := 0
var _frames_over_33_ms := 0
var _report_sequence := 0
var _log_file: FileAccess
var _log_path := ""

func _ready() -> void:
	_open_log()

func _exit_tree() -> void:
	if _log_file != null:
		_log_file.flush()
		_log_file.close()
		_log_file = null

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
		"window_size": {
			"width": DisplayServer.window_get_size().x,
			"height": DisplayServer.window_get_size().y
		},
		"report_interval_seconds": report_interval_seconds,
		"warmup_seconds": warmup_seconds
	})
	print("Performance log: " + _log_path)

func _write_record(record: Dictionary) -> void:
	if _log_file == null:
		return
	_log_file.store_line(JSON.stringify(record))
	_log_file.flush()

func record_event(event_name: String, metrics: Dictionary = {}) -> void:
	_write_record({
		"record_type": "event",
		"timestamp": Time.get_datetime_string_from_system(true),
		"elapsed_ms": Time.get_ticks_msec(),
		"event": event_name,
		"metrics": metrics
	})

func _process(delta: float) -> void:
	_warmup_elapsed += delta
	if _warmup_elapsed < warmup_seconds:
		return

	_elapsed += delta
	var frame_ms := delta * 1000.0
	_frame_ms.append(frame_ms)
	if frame_ms > 16.6667:
		_frames_over_16_ms += 1
	if frame_ms > 33.3333:
		_frames_over_33_ms += 1
	# These are aggregate callback costs, not extra wall-clock frame latency.
	_process_ms.append(float(Performance.get_monitor(Performance.TIME_PROCESS)) * 1000.0)
	_physics_ms.append(float(Performance.get_monitor(Performance.TIME_PHYSICS_PROCESS)) * 1000.0)

	if _elapsed >= report_interval_seconds:
		_write_report()
		_elapsed = 0.0
		_frame_ms.clear()
		_process_ms.clear()
		_physics_ms.clear()
		_frames_over_16_ms = 0
		_frames_over_33_ms = 0

func _percentile(values: Array[float], fraction: float) -> float:
	if values.is_empty():
		return 0.0
	var sorted := values.duplicate()
	sorted.sort()
	var index := clampi(int(ceil(float(sorted.size()) * fraction)) - 1, 0, sorted.size() - 1)
	return sorted[index]

func _average(values: Array[float]) -> float:
	if values.is_empty():
		return 0.0
	var total := 0.0
	for value in values:
		total += value
	return total / float(values.size())

func _stats(values: Array[float]) -> Dictionary:
	if values.is_empty():
		return {"samples": 0}
	var low := values[0]
	var high := values[0]
	for value in values:
		low = minf(low, value)
		high = maxf(high, value)
	return {
		"samples": values.size(),
		"average_ms": _average(values),
		"p50_ms": _percentile(values, 0.50),
		"p95_ms": _percentile(values, 0.95),
		"p99_ms": _percentile(values, 0.99),
		"min_ms": low,
		"max_ms": high
	}

func _memory_mb(bytes: float) -> float:
	return bytes / (1024.0 * 1024.0)

func _write_report() -> void:
	_report_sequence += 1
	var average_frame_ms := _average(_frame_ms)
	_write_record({
		"record_type": "interval",
		"timestamp": Time.get_datetime_string_from_system(true),
		"sequence": _report_sequence,
		"duration_seconds": _elapsed,
		"frame_time": _stats(_frame_ms),
		"fps": {
			"average": 1000.0 / maxf(average_frame_ms, 0.001),
			"minimum": 1000.0 / maxf(_frame_ms.max(), 0.001) if not _frame_ms.is_empty() else 0.0,
			"maximum": 1000.0 / maxf(_frame_ms.min(), 0.001) if not _frame_ms.is_empty() else 0.0
		},
		"frame_budget": {
			"over_16_67_ms": _frames_over_16_ms,
			"over_33_33_ms": _frames_over_33_ms
		},
		"process_callbacks": _stats(_process_ms),
		"physics_callbacks": _stats(_physics_ms),
		"rendering": {
			"objects": int(Performance.get_monitor(Performance.RENDER_TOTAL_OBJECTS_IN_FRAME)),
			"primitives": int(Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)),
			"draw_calls": int(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME))
		},
		"memory_mib": {
			"video": _memory_mb(Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED)),
			"textures": _memory_mb(Performance.get_monitor(Performance.RENDER_TEXTURE_MEM_USED)),
			"static": _memory_mb(Performance.get_monitor(Performance.MEMORY_STATIC))
		},
		"scene": {
			"nodes": int(Performance.get_monitor(Performance.OBJECT_NODE_COUNT)),
			"resources": int(Performance.get_monitor(Performance.OBJECT_RESOURCE_COUNT)),
			"orphan_nodes": int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
		}
	})
