extends Node

## Low-overhead runtime profiler with rolling history and automatic flight
## recorder captures. Detailed sessions remain JSON Lines under user://.
@export var report_interval_seconds: float = 5.0
@export var warmup_seconds: float = 3.0
@export_range(1.0, 10.0, 0.5) var post_capture_seconds := 3.0

const LOG_DIRECTORY := "user://performance_logs"
const HISTORY_CAPACITY := 2400 # About 6 seconds at 400 FPS.
const CAPTURE_BATCH_SIZE := 32
const SPIKE_FRAME_MS := 40.0
const SLOW_FRAME_MS := 20.0
const SLOW_FRAME_STREAK := 3
const RELATIVE_SLOWDOWN_MULTIPLIER := 3.0
const RELATIVE_SLOWDOWN_FLOOR_MS := 8.0
const CAPTURE_COOLDOWN_SECONDS := 5.0
const TEST_MARKERS := [
	"idle",
	"camera_movement",
	"selection",
	"stationary_segment_drag",
	"moving_segment_drag",
	"stationary_node_drag",
	"moving_node_drag",
	"road_creation"
]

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

# Fixed-size circular buffers: no per-frame Dictionary/JSON allocation unless
# a capture is active. Rendering counters are sampled alongside CPU timings.
var _history_frame_ms := PackedFloat32Array()
var _history_process_ms := PackedFloat32Array()
var _history_physics_ms := PackedFloat32Array()
var _history_draw_calls := PackedInt32Array()
var _history_primitives := PackedInt32Array()
var _history_ticks_ms := PackedInt64Array()
var _history_frame_index := PackedInt64Array()
var _history_markers := PackedStringArray()
var _history_write_index := 0
var _history_count := 0
var _frame_counter := 0

var _slow_frame_streak := 0
var _baseline_frame_ms := 0.0
var _capture_active := false
var _capture_reason := ""
var _capture_remaining := 0.0
var _capture_trigger_frame := -1
var _pre_capture_cursor := 0
var _pre_capture_remaining := 0
var _post_capture_cursor := 0
var _post_capture_remaining := 0
var _capture_pending_lines := PackedStringArray()
var _capture_cooldown := 0.0
var _active_marker := "idle"
var _marker_index := 0

func _ready() -> void:
	_history_frame_ms.resize(HISTORY_CAPACITY)
	_history_process_ms.resize(HISTORY_CAPACITY)
	_history_physics_ms.resize(HISTORY_CAPACITY)
	_history_draw_calls.resize(HISTORY_CAPACITY)
	_history_primitives.resize(HISTORY_CAPACITY)
	_history_ticks_ms.resize(HISTORY_CAPACITY)
	_history_frame_index.resize(HISTORY_CAPACITY)
	_history_markers.resize(HISTORY_CAPACITY)
	_open_log()

func _exit_tree() -> void:
	_flush_capture_lines()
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
		"warmup_seconds": warmup_seconds,
		"history_capacity_frames": HISTORY_CAPACITY,
		"automatic_capture": {
			"single_frame_spike_ms": SPIKE_FRAME_MS,
			"sustained_slow_frame_ms": SLOW_FRAME_MS,
			"sustained_frame_count": SLOW_FRAME_STREAK,
			"relative_slowdown_multiplier": RELATIVE_SLOWDOWN_MULTIPLIER,
			"relative_slowdown_floor_ms": RELATIVE_SLOWDOWN_FLOOR_MS,
			"pre_trigger_history_frames_max": HISTORY_CAPACITY,
			"post_trigger_seconds": post_capture_seconds
		},
		"manual_capture_key": "F10",
		"test_marker_key": "F6"
	})
	print("Performance log: %s (F10 capture, F6 test marker)" % _log_path)

func _write_record(record: Dictionary) -> void:
	if _log_file == null:
		return
	_log_file.store_line(JSON.stringify(record))
	_log_file.flush()

func _flush_capture_lines() -> void:
	if _log_file == null or _capture_pending_lines.is_empty():
		_capture_pending_lines.clear()
		return
	_log_file.store_string("\n".join(_capture_pending_lines) + "\n")
	_log_file.flush()
	_capture_pending_lines.clear()

func record_event(event_name: String, metrics: Dictionary = {}) -> void:
	_write_record({
		"record_type": "event",
		"timestamp": Time.get_datetime_string_from_system(true),
		"elapsed_ms": Time.get_ticks_msec(),
		"event": event_name,
		"test_marker": _active_marker,
		"metrics": metrics
	})

## Set a descriptive phase label from another script or the debugger.
func set_test_marker(marker_name: String) -> void:
	var normalized := marker_name.strip_edges().to_lower().replace(" ", "_")
	if normalized.is_empty() or normalized == _active_marker:
		return
	_active_marker = normalized
	print("Profiler test marker: " + _active_marker)
	record_event("test_marker_changed", {"marker": _active_marker})

func _input(event: InputEvent) -> void:
	if not (event is InputEventKey and event.pressed and not event.echo):
		return
	if event.keycode == KEY_F10:
		_start_capture("manual_hotkey")
		get_viewport().set_input_as_handled()
	elif event.keycode == KEY_F6:
		_marker_index = (_marker_index + 1) % TEST_MARKERS.size()
		set_test_marker(TEST_MARKERS[_marker_index])
		get_viewport().set_input_as_handled()

func _process(delta: float) -> void:
	_warmup_elapsed += delta
	if _warmup_elapsed < warmup_seconds:
		return

	_capture_cooldown = maxf(0.0, _capture_cooldown - delta)
	_elapsed += delta
	var frame_ms := delta * 1000.0
	var process_ms := float(Performance.get_monitor(Performance.TIME_PROCESS)) * 1000.0
	var physics_ms := float(Performance.get_monitor(Performance.TIME_PHYSICS_PROCESS)) * 1000.0
	var draw_calls := int(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME))
	var primitives := int(Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME))

	_frame_ms.append(frame_ms)
	_process_ms.append(process_ms)
	_physics_ms.append(physics_ms)
	if frame_ms > 16.6667:
		_frames_over_16_ms += 1
	if frame_ms > 33.3333:
		_frames_over_33_ms += 1

	_store_history_sample(frame_ms, process_ms, physics_ms, draw_calls, primitives)
	_frame_counter += 1

	if _capture_active:
		if _pre_capture_remaining > 0:
			# Preserve frames arriving while the pre-trigger history is being
			# serialized; they are drained from the same circular buffer afterward.
			_post_capture_remaining += 1
			_write_pre_capture_batch()
		else:
			_post_capture_remaining += 1
			_capture_remaining -= delta
			_write_post_capture_batch()
		if _capture_remaining <= 0.0 and _pre_capture_remaining <= 0 and _post_capture_remaining <= 0:
			_flush_capture_lines()
			_write_record({
				"record_type": "capture_end",
				"timestamp": Time.get_datetime_string_from_system(true),
				"reason": _capture_reason,
				"post_trigger_seconds": post_capture_seconds
			})
			_capture_active = false

	if _baseline_frame_ms <= 0.0:
		_baseline_frame_ms = frame_ms
	var relative_slow_threshold := maxf(
		RELATIVE_SLOWDOWN_FLOOR_MS,
		_baseline_frame_ms * RELATIVE_SLOWDOWN_MULTIPLIER
	)
	if not _capture_active and _capture_cooldown <= 0.0:
		if frame_ms >= SPIKE_FRAME_MS:
			_start_capture("single_frame_spike", frame_ms)
		elif frame_ms >= SLOW_FRAME_MS or frame_ms >= relative_slow_threshold:
			_slow_frame_streak += 1
			if _slow_frame_streak >= SLOW_FRAME_STREAK:
				_start_capture("sustained_slowdown", frame_ms)
		else:
			_slow_frame_streak = 0
			# Learn the normal frame cost slowly, but never absorb a slowdown into
			# the baseline while it is being detected.
			_baseline_frame_ms = lerpf(_baseline_frame_ms, frame_ms, 0.02)

	if _elapsed >= report_interval_seconds:
		_write_report()
		_elapsed = 0.0
		_frame_ms.clear()
		_process_ms.clear()
		_physics_ms.clear()
		_frames_over_16_ms = 0
		_frames_over_33_ms = 0

func _store_history_sample(frame_ms: float, process_ms: float, physics_ms: float, draw_calls: int, primitives: int) -> void:
	var index := _history_write_index
	_history_frame_ms[index] = frame_ms
	_history_process_ms[index] = process_ms
	_history_physics_ms[index] = physics_ms
	_history_draw_calls[index] = draw_calls
	_history_primitives[index] = primitives
	_history_ticks_ms[index] = Time.get_ticks_msec()
	_history_frame_index[index] = _frame_counter
	_history_markers[index] = _active_marker
	_history_write_index = (_history_write_index + 1) % HISTORY_CAPACITY
	_history_count = mini(_history_count + 1, HISTORY_CAPACITY)

func _start_capture(reason: String, trigger_frame_ms: float = -1.0) -> void:
	if _capture_active or _log_file == null:
		return
	if _history_count == 0:
		record_event("capture_requested_before_warmup", {"reason": reason})
		return
	_capture_active = true
	_capture_reason = reason
	_capture_remaining = post_capture_seconds
	_capture_cooldown = CAPTURE_COOLDOWN_SECONDS
	_capture_trigger_frame = _frame_counter - 1
	_pre_capture_cursor = posmod(_history_write_index - _history_count, HISTORY_CAPACITY)
	_pre_capture_remaining = _history_count
	_post_capture_cursor = _history_write_index
	_post_capture_remaining = 0
	_slow_frame_streak = 0
	if reason == "manual_hotkey":
		print("Manual performance capture started")
	_write_record({
		"record_type": "capture_start",
		"timestamp": Time.get_datetime_string_from_system(true),
		"reason": reason,
		"trigger_frame_ms": trigger_frame_ms,
		"trigger_frame_index": _capture_trigger_frame,
		"pre_trigger_samples": _history_count,
		"post_trigger_target_seconds": post_capture_seconds,
		"test_marker": _active_marker,
		"baseline_frame_ms": _baseline_frame_ms,
		"snapshot": _capture_snapshot()
	})
	_write_pre_capture_batch()

func _write_pre_capture_batch() -> void:
	var written := 0
	while _pre_capture_remaining > 0 and written < CAPTURE_BATCH_SIZE:
		_queue_capture_sample(_pre_capture_cursor, "before_trigger")
		_pre_capture_cursor = (_pre_capture_cursor + 1) % HISTORY_CAPACITY
		_pre_capture_remaining -= 1
		written += 1
	_flush_capture_lines()

func _write_post_capture_batch() -> void:
	var written := 0
	while _post_capture_remaining > 0 and written < CAPTURE_BATCH_SIZE:
		_queue_capture_sample(_post_capture_cursor, "after_trigger")
		_post_capture_cursor = (_post_capture_cursor + 1) % HISTORY_CAPACITY
		_post_capture_remaining -= 1
		written += 1
	if _capture_pending_lines.size() >= CAPTURE_BATCH_SIZE:
		_flush_capture_lines()

func _queue_capture_sample(index: int, phase: String) -> void:
	_capture_pending_lines.append(JSON.stringify({
		"record_type": "frame_sample",
		"phase": phase,
		"frame_index": _history_frame_index[index],
		"elapsed_ms": _history_ticks_ms[index],
		"frame_time_ms": _history_frame_ms[index],
		"process_callbacks_ms": _history_process_ms[index],
		"physics_callbacks_ms": _history_physics_ms[index],
		"draw_calls": _history_draw_calls[index],
		"primitives": _history_primitives[index],
		"test_marker": _history_markers[index]
	}))

func _capture_snapshot() -> Dictionary:
	return {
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
	}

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
		"test_marker": _active_marker,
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
