extends "res://tools/tool.gd"
## Click or drag over roads and junctions to remove them.

const Overlay := preload("res://tools/overlay.gd")

var _highlight: MeshInstance3D
var _target := {}
var _dragging := false
## One drag is one undo step.
var _token := -1
var _revision := 0


func _ready() -> void:
	_highlight = Overlay.instance(self, Color(0.95, 0.25, 0.22, 0.6))


func deactivate() -> void:
	release()
	_highlight.mesh = null
	_target = {}


func hint() -> String:
	return "Click or drag over roads to remove them"


func hover(point: Variant) -> void:
	_target = {}
	_highlight.mesh = null
	if point == null:
		return
	var reach := clampf(manager.metres_per_pixel() * 8.0, 2.0, 30.0)
	var road: Dictionary = bridge.closest_road_segment(point.x, point.z, reach + 4.0)
	if not road.is_empty():
		_target = {"id": road["seg_id"]}
		_highlight.mesh = Overlay.segment(bridge, road["seg_id"])
	if _dragging:
		_remove()


func press(_point: Vector3, _event: InputEventMouseButton) -> void:
	release()
	_token = bridge.snapshot_roads()
	_revision = bridge.get_roads_revision()
	_dragging = true
	_remove()


func release() -> void:
	_dragging = false
	if _token >= 0:
		keep_road_undo("bulldoze", _token, _revision)
		_token = -1


func _remove() -> void:
	if _target.is_empty():
		return
	if bridge.delete_road_segment(_target["id"]):
		bridge.prune_orphan_road_nodes()
	_target = {}
	_highlight.mesh = null
	manager.refresh()
