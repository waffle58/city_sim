extends "res://tools/tool.gd"
## Click a road, a junction or water of your own to remove it; drag to remove roads.

const Overlay := preload("res://tools/overlay.gd")

var _highlight: MeshInstance3D
## {kind: "road", "junction", "lake" or "river", id, at: Vector2}, {} over nothing.
var _target := {}
var _dragging := false
## One drag is one undo step.
var _token := -1
var _revision := 0


func _ready() -> void:
	_highlight = Overlay.instance(self, Color(0.95, 0.25, 0.22, 0.6))


func deactivate() -> void:
	release()
	_clear()


func hint() -> String:
	return "Click a road, junction, or your own lake or river to remove it. Drag over roads to remove many"


func hover(point: Variant) -> void:
	_clear()
	if point == null:
		return
	var at := Vector2(point.x, point.z)
	var reach := clampf(manager.metres_per_pixel() * 8.0, 2.0, 30.0)
	# A drag takes single roads only: neither side roads at a junction nor the water under a bridge.
	if _dragging:
		_aim_at_road(at, reach)
		_remove_road()
	elif not _aim_at_junction(at, reach) and not _aim_at_road(at, reach):
		_aim_at_water(at, reach)


func press(point: Vector3, _event: InputEventMouseButton) -> void:
	release()
	if _target.is_empty():
		hover(point)
	match _target.get("kind", ""):
		"lake", "river":
			var gone := remove_lake(_target["at"]) if _target["kind"] == "lake" else remove_river(_target["id"])
			if not gone:
				manager.notice.emit("This water could not be removed")
			_clear()
			manager.refresh()
			return
		"":
			if not bridge.get_water_flow(point.x, point.z).is_empty():
				manager.notice.emit("Only lakes and rivers you made can be removed")
	_token = bridge.snapshot_roads()
	_revision = bridge.get_roads_revision()
	_dragging = true
	_remove_road()


func release() -> void:
	_dragging = false
	if _token >= 0:
		keep_road_undo("bulldoze", _token, _revision)
		_token = -1


func _clear() -> void:
	_target = {}
	_highlight.mesh = null
	manager.show_readout("")


func _aim_at_junction(at: Vector2, reach: float) -> bool:
	var node: Dictionary = bridge.pick_road_node(at.x, at.y, maxf(reach, 4.0))
	if node.is_empty():
		return false
	var arms: int = bridge.get_road_tangents_at_node(node["id"]).size()
	if arms < 3:
		return false
	var middle := Vector2(node["x"], node["y"])
	_target = {"kind": "junction", "id": node["id"], "at": middle}
	_highlight.mesh = Overlay.disc(bridge, middle, maxf(reach, 10.0))
	manager.show_readout("Remove this junction and its %d roads" % arms)
	return true


func _aim_at_road(at: Vector2, reach: float) -> bool:
	var road: Dictionary = bridge.closest_road_segment(at.x, at.y, reach + 4.0)
	if road.is_empty():
		return false
	_target = {"kind": "road", "id": road["seg_id"], "at": at}
	_highlight.mesh = Overlay.segment(bridge, road["seg_id"])
	return true


func _aim_at_water(at: Vector2, reach: float) -> void:
	var lake: int = bridge.get_lake_at(at.x, at.y)
	if lake >= 0:
		_target = {"kind": "lake", "id": lake, "at": at}
		_highlight.mesh = Overlay.ring(bridge, at, reach * 1.5, reach * 0.4)
		manager.show_readout("Remove this lake")
		return
	var id: int = bridge.get_river_at(at.x, at.y, reach)
	if id < 0:
		return
	var river: Dictionary = bridge.get_river(id)
	var course := PackedVector2Array()
	for p: Vector3 in river["course"]:
		course.append(Vector2(p.x, p.z))
	_target = {"kind": "river", "id": id, "at": at}
	_highlight.mesh = Overlay.ribbon(bridge, course, river["width"])
	manager.show_readout("Fill in this river")


func _remove_road() -> void:
	if _target.is_empty():
		return
	var gone: bool = bridge.delete_road_node(_target["id"]) if _target["kind"] == "junction" \
		else bridge.delete_road_segment(_target["id"])
	if gone:
		bridge.prune_orphan_road_nodes()
	_clear()
	manager.refresh()
