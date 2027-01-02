extends "res://tools/tool.gd"
## Brushes that raise, lower, smooth, flatten and level the ground.

## Same order as the bridge's brush modes.
enum Mode { RAISE, LOWER, SMOOTH, FLATTEN, LEVEL }

const MODE_NAMES := ["Raise", "Lower", "Smooth", "Flatten", "Level"]
const MIN_RADIUS := 4.0
const MAX_RADIUS := 400.0
## Heights are stored in 5 cm steps, so strokes are applied in slices long
## enough not to be rounded away.
const SLICE_SECONDS := 0.05

signal options_changed

var mode := Mode.RAISE
var radius := 40.0
var strength := 0.5
## World height the Level brush works towards.
var level_height := 510.0
var show_contours := false
var show_slope := false

var _stroke := 0
var _slices: Array[Array] = []
var _stroking := false
var _stroke_height := 0.0
var _elapsed := 0.0
var _point: Variant = null
var _last := Vector2.ZERO


func _ready() -> void:
	set_process(false)


func activate() -> void:
	set_process(true)
	_show_aids()


func deactivate() -> void:
	release()
	set_process(false)
	manager.aids.clear()


func set_option(option: String, value: Variant) -> void:
	set(option, value)
	radius = clampf(radius, MIN_RADIUS, MAX_RADIUS)
	_show_aids()
	manager.refresh()
	options_changed.emit()


func _show_aids() -> void:
	manager.aids.show_contours(show_contours)
	manager.aids.show_slope(show_slope)


func hint() -> String:
	if mode == Mode.LEVEL:
		return "Drag to level the ground  |  Ctrl-click to pick a height"
	return "Drag to %s the ground" % MODE_NAMES[mode].to_lower()


func key(event: InputEventKey) -> bool:
	match event.keycode:
		KEY_BRACKETLEFT: set_option("radius", radius / 1.25)
		KEY_BRACKETRIGHT: set_option("radius", radius * 1.25)
		_: return false
	return true


func cancel() -> bool:
	if not _stroking:
		return false
	_stroking = false
	bridge.finish_terrain_stroke(_stroke)
	bridge.undo_terrain_stroke(_stroke)
	return true


func hover(point: Variant) -> void:
	_point = point
	if point == null:
		manager.aids.show_brush(0.0)
		manager.show_readout("")
		return
	manager.aids.move_cursor(point)
	manager.aids.show_brush(radius)
	var sea: float = bridge.get_terrain_water_level()
	var text := "%.1f m" % (point.y - sea) if sea > 0.0 else "%.1f m" % point.y
	if mode == Mode.LEVEL:
		text += "  to  %.1f m" % (level_height - maxf(sea, 0.0))
	manager.show_readout(text)


func press(point: Vector3, event: InputEventMouseButton) -> void:
	if mode == Mode.LEVEL and event.ctrl_pressed:
		set_option("level_height", point.y)
		return
	# The mouse button may have come up where the game could not see it.
	release()
	var area: Vector4 = bridge.get_terrain_extent()
	if point.x + radius < area.x or point.z + radius < area.y or point.x - radius > area.z or point.z - radius > area.w:
		manager.notice.emit("This is outside your city area, where the land cannot be changed")
		return
	_stroke += 1
	if not bridge.begin_terrain_stroke(_stroke):
		manager.notice.emit("The ground is still being changed by an earlier stroke. Save and reopen the city")
		return
	_stroking = true
	_slices.clear()
	_stroke_height = point.y
	_last = Vector2(point.x, point.z)
	_elapsed = SLICE_SECONDS
	# Ground a road rests on is held, which would otherwise look like a dead brush.
	if bridge.road_holds_ground(point.x, point.z, radius):
		manager.notice.emit("The ground under a road stays as it is")


func release() -> void:
	if not _stroking:
		return
	_stroking = false
	bridge.finish_terrain_stroke(_stroke)
	# Redo paints the recorded slices again, under a new stroke.
	var made := {"stroke": _stroke}
	var slices := _slices.duplicate()
	manager.push_undo(MODE_NAMES[mode].to_lower() + " ground",
		func() -> bool: return bridge.undo_terrain_stroke(made["stroke"]),
		func() -> bool:
			_stroke += 1
			if not bridge.begin_terrain_stroke(_stroke):
				return false
			for slice: Array in slices:
				bridge.apply_terrain_brush_sweep.callv([_stroke] + slice)
			bridge.finish_terrain_stroke(_stroke)
			made["stroke"] = _stroke
			return true)


func _process(delta: float) -> void:
	if not _stroking or _point == null:
		return
	_elapsed += delta
	if _elapsed < SLICE_SECONDS:
		return
	var slice := minf(_elapsed, 0.2)
	_elapsed = 0.0
	var at := Vector2(_point.x, _point.z)
	var args := [_last.x, _last.y, at.x, at.y, radius,
		_slice_strength(slice), mode, level_height if mode == Mode.LEVEL else _stroke_height]
	_slices.append(args)
	bridge.apply_terrain_brush_sweep.callv([_stroke] + args)
	_last = at


## Raise and lower move metres; the others close a share of the gap to their goal.
func _slice_strength(seconds: float) -> float:
	match mode:
		Mode.RAISE, Mode.LOWER:
			return maxf(lerpf(1.0, 30.0, strength * strength) * seconds, 0.05)
	return 1.0 - exp(-lerpf(0.8, 12.0, strength) * seconds)
