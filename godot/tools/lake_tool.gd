extends "res://tools/tool.gd"
## Click a hollow to fill it with a lake, or a lake of your own to remove it.

signal options_changed

const Overlay := preload("res://tools/overlay.gd")
const WATER := Color(0.25, 0.62, 0.95, 0.9)
const DOOMED := Color(0.95, 0.25, 0.22, 0.7)
## A probe walks the whole hollow, so wait for the pointer to rest.
const REST_SECONDS := 0.12

## Share of the way from the lowest ground to the highest level the hollow holds.
var fill := 0.9

var _outline: MeshInstance3D
var _at := Vector2.INF
var _rest := 0.0
## The preview a click would create; empty when there is none.
var _plan := {}


func _ready() -> void:
	_outline = Overlay.instance(self, WATER)
	set_process(false)


func activate() -> void:
	set_process(true)


func deactivate() -> void:
	set_process(false)
	_forget()


func set_option(option: String, value: Variant) -> void:
	set(option, value)
	fill = clampf(fill, 0.05, 1.0)
	manager.refresh()
	options_changed.emit()


func hint() -> String:
	return "Click a hollow to fill it, or your own lake to remove it. Dig or dam first on open slopes"


func hover(point: Variant) -> void:
	_forget()
	if point == null:
		return
	_at = Vector2(point.x, point.z)
	_rest = 0.0


func press(point: Vector3, _event: InputEventMouseButton) -> void:
	var at := Vector2(point.x, point.z)
	var lake: int = bridge.get_lake_at(at.x, at.y)
	if lake >= 0:
		var level: float = bridge.get_lake_surface(at.x, at.y)
		if bridge.remove_lake(lake):
			manager.push_undo("remove lake", func() -> bool: return bridge.create_lake(at.x, at.y, level) >= 0,
				func() -> bool: return bridge.remove_lake(bridge.get_lake_at(at.x, at.y)))
	else:
		if _plan.is_empty() or at != _at:
			_at = at
			_look()
		if not _plan.is_empty():
			var level: float = _plan["surface_y"]
			# A box, as redo gives the lake another id.
			var made := [bridge.create_lake(at.x, at.y, level)]
			if made[0] >= 0:
				# A low lake may not cover the clicked point, so undo goes by id,
				# and by place should another undo have made it again.
				manager.push_undo("lake", func() -> bool:
						return bridge.remove_lake(made[0]) or bridge.remove_lake(bridge.get_lake_at(at.x, at.y)),
					func() -> bool:
						made[0] = bridge.create_lake(at.x, at.y, level)
						return made[0] >= 0)
	_forget()
	manager.refresh()


func _process(delta: float) -> void:
	if _at == Vector2.INF or _rest < 0.0:
		return
	_rest += delta
	if _rest >= REST_SECONDS:
		_look()


func _forget() -> void:
	_at = Vector2.INF
	_plan = {}
	_outline.mesh = null
	manager.show_readout("")


func _look() -> void:
	_rest = -1.0
	_plan = {}
	_outline.mesh = null
	var width := clampf(manager.metres_per_pixel() * 3.0, 0.6, 20.0)
	if bridge.get_lake_at(_at.x, _at.y) >= 0:
		Overlay.tint(_outline, DOOMED)
		_outline.mesh = Overlay.ring(bridge, _at, width * 4.0, width)
		manager.show_readout("Remove this lake")
		return
	var probe: Dictionary = bridge.probe_lake(_at.x, _at.y)
	if not probe["ok"]:
		manager.show_readout(probe["reason"], true)
		return
	var preview: Dictionary = bridge.preview_lake(_at.x, _at.y, lerpf(probe["ground_y"], probe["max_y"], fill))
	if not preview["ok"]:
		manager.show_readout(preview["reason"], true)
		return
	_plan = preview
	var shore := PackedVector2Array()
	for p: Vector3 in preview["outline"]:
		shore.append(Vector2(p.x, p.z))
	Overlay.tint(_outline, WATER)
	_outline.mesh = Overlay.ribbon(bridge, shore, width)
	manager.show_readout("%.2f ha, %.1f m deep" % [preview["area_m2"] / 10000.0, preview["depth_m"]])
