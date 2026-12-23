extends Node

## Lightweight runtime profiler. Reports rolling frame-time percentiles and
## engine rendering/memory counters without requiring an editor profiler.
@export var report_interval_seconds: float = 5.0
@export var warmup_seconds: float = 3.0

var _elapsed := 0.0
var _warmup_elapsed := 0.0
var _frame_ms: Array[float] = []
var _process_ms: Array[float] = []
var _physics_ms: Array[float] = []
var _frames_over_16_ms := 0
var _frames_over_33_ms := 0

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
        _print_report()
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

func _range_text(values: Array[float]) -> String:
    if values.is_empty():
        return "n/a"
    var low := values[0]
    var high := values[0]
    for value in values:
        low = minf(low, value)
        high = maxf(high, value)
    return "avg %.2f / p50 %.2f / p95 %.2f / p99 %.2f / max %.2f / min %.2f ms" % [
        _average(values), _percentile(values, 0.50), _percentile(values, 0.95),
        _percentile(values, 0.99), high, low
    ]

func _memory_mb(bytes: float) -> float:
    return bytes / (1024.0 * 1024.0)

func _print_report() -> void:
    print("\n========== CITY SIM PERFORMANCE (%.1fs, %d frames) ==========" % [
        report_interval_seconds, _frame_ms.size()
    ])
    print("Frame time : " + _range_text(_frame_ms))
    print("FPS        : avg %.1f / min %.1f / max %.1f" % [
        1000.0 / maxf(_average(_frame_ms), 0.001),
        1000.0 / maxf(_frame_ms.max(), 0.001),
        1000.0 / maxf(_frame_ms.min(), 0.001)
    ])
    print("Frame budget: >16.67ms=%d / >33.33ms=%d" % [_frames_over_16_ms, _frames_over_33_ms])
    print("Process callbacks (aggregate): " + _range_text(_process_ms))
    print("Physics callbacks (aggregate): " + _range_text(_physics_ms))
    print("Rendering  : objects=%d / primitives=%d / draw_calls=%d" % [
        int(Performance.get_monitor(Performance.RENDER_TOTAL_OBJECTS_IN_FRAME)),
        int(Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)),
        int(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME))
    ])
    print("Memory     : video=%.1f MiB / textures=%.1f MiB / static=%.1f MiB" % [
        _memory_mb(Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED)),
        _memory_mb(Performance.get_monitor(Performance.RENDER_TEXTURE_MEM_USED)),
        _memory_mb(Performance.get_monitor(Performance.MEMORY_STATIC))
    ])
    print("Scene      : nodes=%d / resources=%d / orphan_nodes=%d" % [
        int(Performance.get_monitor(Performance.OBJECT_NODE_COUNT)),
        int(Performance.get_monitor(Performance.OBJECT_RESOURCE_COUNT)),
        int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
    ])
    print("==============================================================")
