extends "res://tools/tool.gd"
## Draws rivers, creeks and canals: click points or drag a line, then click the
## last point again to dig. In remove mode a click fills one of your rivers in.

signal options_changed

const Overlay := preload("res://tools/overlay.gd")
const WATER := Color(0.25, 0.62, 0.95, 0.75)
const BLOCKED := Color(0.95, 0.25, 0.22, 0.75)
const MIN_WIDTH := 2.0
const MAX_WIDTH := 120.0
const MIN_DEPTH := 0.5
const MAX_DEPTH := 12.0
## Planning follows the whole course, so wait for the pointer to rest.
const REST_SECONDS := 0.05
const FINISH_PIXELS := 14.0
const ENDS := {"sea": "the sea", "lake": "a lake", "river": "a river", "stream": "a stream"}

var width := 12.0
var depth := 1.5
var removing := false

var _line: MeshInstance3D
var _mark: MeshInstance3D
var _points := PackedVector2Array()
var _at := Vector2.INF
var _rest := -1.0
var _is_drawing := false
var _has_dragged := false
## River under the pointer in remove mode.
var _doomed := -1


func _ready() -> void:
	_line = Overlay.instance(self, WATER)
	_mark = Overlay.instance(self, BLOCKED, 1)
	set_process(false)


func activate() -> void:
	set_process(true)


func deactivate() -> void:
	set_process(false)
	_points.clear()
	_clear()


func set_option(option: String, value: Variant) -> void:
	set(option, value)
	width = clampf(width, MIN_WIDTH, MAX_WIDTH)
	depth = clampf(depth, MIN_DEPTH, MAX_DEPTH)
	if removing:
		_points.clear()
	_clear()
	manager.refresh()
	options_changed.emit()


func hint() -> String:
	if removing:
		return "Click one of your rivers to fill it in"
	if _points.is_empty():
		return "Click or drag to draw a river. Start or end in water to join it"
	return "Click to add points. Click the last point again to dig"


func hover(point: Variant) -> void:
	if point == null:
		_at = Vector2.INF
		_clear()
		return
	_at = Vector2(point.x, point.z)
	if removing:
		_look_for_river()
		return
	if _is_drawing and not _points.is_empty() and _at.distance_to(_points[-1]) > _drag_step():
		_points.append(_at)
		_has_dragged = true
	_rest = 0.0


func press(point: Vector3, event: InputEventMouseButton) -> void:
	_at = Vector2(point.x, point.z)
	if removing:
		_look_for_river()
		_remove()
		return
	var on_last: bool = not _points.is_empty() and _at.distance_to(_points[-1]) < manager.metres_per_pixel() * FINISH_PIXELS
	if _points.size() >= 2 and (on_last or event.double_click):
		_dig()
		return
	if not on_last:
		_points.append(_at)
	_is_drawing = true
	_has_dragged = false
	_rest = 0.0


func release() -> void:
	_is_drawing = false


func cancel() -> bool:
	_is_drawing = false
	if _points.is_empty():
		return false
	# A dragged line goes in one step, clicked points one by one.
	if _has_dragged:
		_points.clear()
		_has_dragged = false
	else:
		_points.remove_at(_points.size() - 1)
	_clear()
	_rest = 0.0
	return true


func _process(delta: float) -> void:
	if _rest < 0.0 or removing:
		return
	_rest += delta
	if _rest >= REST_SECONDS:
		_rest = -1.0
		_plan()


func _drag_step() -> float:
	return maxf(width, manager.metres_per_pixel() * 30.0)


func _clear() -> void:
	_doomed = -1
	_rest = -1.0
	_line.mesh = null
	_mark.mesh = null
	manager.show_readout("")


func _plan() -> void:
	_mark.mesh = null
	var path := _points.duplicate()
	if _at != Vector2.INF and (path.is_empty() or _at.distance_to(path[-1]) > 1.0):
		path.append(_at)
	if path.size() < 2:
		# Only the width of the river to come.
		Overlay.tint(_line, WATER)
		_line.mesh = null if path.is_empty() else Overlay.disc(bridge, path[0], width * 0.5)
		manager.show_readout("%.0f m wide, %.1f m deep" % [width, depth] if _points.is_empty() else "")
		return
	var plan: Dictionary = bridge.preview_river(path, width, depth)
	Overlay.tint(_line, WATER if plan["ok"] else BLOCKED)
	if not plan["ok"]:
		_line.mesh = Overlay.ribbon(bridge, path, width)
		_mark.mesh = Overlay.ring(bridge, plan["at"], maxf(width, manager.metres_per_pixel() * 12.0), manager.metres_per_pixel() * 4.0)
		manager.show_readout(plan["reason"], true)
		return
	_line.mesh = Overlay.ribbon(bridge, _flat(plan["course"]), width)
	manager.show_readout(_describe(plan))


func _describe(plan: Dictionary) -> String:
	var text := "%.0f m long, falls %.1f m" % [plan["length_m"], plan["fall_m"]]
	if plan["cut_m"] > 3.0:
		text += ", cut %.0f m deep" % plan["cut_m"]
	if plan["levee_m"] > 0.5:
		text += ", banks raised %.1f m" % plan["levee_m"]
	text += "\n" + ("From " + ENDS[plan["source"]] if ENDS.has(plan["source"]) else "From a spring")
	return text + (" to " + ENDS[plan["mouth"]] if ENDS.has(plan["mouth"]) else ", ends on dry land")


func _dig() -> void:
	var path := _points.duplicate()
	var wide := width
	var deep := depth
	var id: int = bridge.create_river(path, wide, deep, -1)
	if id < 0:
		var plan: Dictionary = bridge.preview_river(path, wide, deep)
		manager.show_readout(plan["reason"], true)
		return
	manager.push_undo("river", func() -> bool: return bridge.remove_river(id),
		func() -> bool: return bridge.create_river(path, wide, deep, id) >= 0)
	_points.clear()
	_clear()
	manager.refresh()


func _look_for_river() -> void:
	var id: int = bridge.get_river_at(_at.x, _at.y, manager.metres_per_pixel() * 6.0)
	if id == _doomed:
		return
	_clear()
	_doomed = id
	if id >= 0:
		var river: Dictionary = bridge.get_river(id)
		Overlay.tint(_line, BLOCKED)
		_line.mesh = Overlay.ribbon(bridge, _flat(river["course"]), river["width"])
		manager.show_readout("Fill in this river")


func _remove() -> void:
	var id := _doomed
	var river: Dictionary = bridge.get_river(id)
	if river.is_empty() or not bridge.remove_river(id):
		return
	manager.push_undo("remove river",
		func() -> bool: return bridge.create_river(river["path"], river["width"], river["depth"], id) >= 0,
		func() -> bool: return bridge.remove_river(id))
	_clear()
	manager.refresh()


static func _flat(course: PackedVector3Array) -> PackedVector2Array:
	var out := PackedVector2Array()
	for p in course:
		out.append(Vector2(p.x, p.z))
	return out
