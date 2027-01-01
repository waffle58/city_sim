extends Control
## Rolling frame-time bars with a 60 fps line.

const SAMPLES := 165
const TOP_MS := 40.0

var _times := PackedFloat32Array()
var _next := 0


func _ready() -> void:
	_times.resize(SAMPLES)


func push(milliseconds: float) -> void:
	_times[_next] = milliseconds
	_next = (_next + 1) % SAMPLES
	queue_redraw()


func worst() -> float:
	var out := 0.0
	for time in _times:
		out = maxf(out, time)
	return out


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color(0.03, 0.05, 0.07, 0.8))
	var bar := size.x / SAMPLES
	for index in SAMPLES:
		var time := _times[(_next + index) % SAMPLES]
		var height := minf(time / TOP_MS, 1.0) * size.y
		var color := Color(0.35, 0.8, 0.5) if time < 17.5 else (Color(0.95, 0.75, 0.3) if time < 34.0 else Color(0.95, 0.35, 0.3))
		draw_rect(Rect2(index * bar, size.y - height, maxf(bar - 0.5, 1.0), height), color)
	var line := size.y * (1.0 - 16.67 / TOP_MS)
	draw_line(Vector2(0, line), Vector2(size.x, line), Color(1, 1, 1, 0.35))
