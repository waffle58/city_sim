extends "res://tools/tool.gd"
## Select, inspect and move: roads, junctions, curve handles and citizens.

const Overlay := preload("res://tools/overlay.gd")
const DRAG_START_PIXELS := 5.0

## {} when nothing is selected, otherwise {"kind", ...} for the inspector panel.
signal selection_changed(info: Dictionary)

## Road items: [{"kind": "node" or "segment", "id": int}]
var selection: Array[Dictionary] = []
var citizen := -1

var _hovered := {}
var _pointer := Vector2.ZERO
var _press_at := Vector2.ZERO
var _drag := {}
var _hover_shape: MeshInstance3D
var _selected_shape: MeshInstance3D
var _handle_shape: MeshInstance3D
var _route_shape: MeshInstance3D


func _ready() -> void:
	_route_shape = Overlay.instance(self, Color(1.0, 0.85, 0.3, 0.9))
	_selected_shape = Overlay.instance(self, Color(0.15, 0.55, 0.95, 0.6))
	_hover_shape = Overlay.instance(self, Color(0.45, 0.78, 1.0, 0.28), 1)
	_handle_shape = Overlay.instance(self, Color(1.0, 0.85, 0.3, 0.95), 2)


func deactivate() -> void:
	clear()
	_hover_shape.mesh = null


func hint() -> String:
	if not selection.is_empty():
		return "Drag to move  |  Shift-click to add  |  Delete to remove"
	return "Click a road, junction or citizen"


func cancel() -> bool:
	if selection.is_empty() and citizen < 0:
		return false
	clear()
	return true


func clear() -> void:
	selection.clear()
	citizen = -1
	_drag = {}
	_redraw()
	selection_changed.emit({})


func key(event: InputEventKey) -> bool:
	if event.keycode in [KEY_DELETE, KEY_BACKSPACE] and not selection.is_empty():
		delete_selection()
		return true
	return false


func delete_selection() -> void:
	edit_roads("delete", _delete_selected)
	clear()


func _delete_selected() -> void:
	for kind in ["segment", "node"]:
		for item in selection:
			if item["kind"] == kind:
				if kind == "segment":
					bridge.delete_road_segment(item["id"])
				else:
					bridge.delete_road_node(item["id"])
	bridge.prune_orphan_road_nodes()


func set_profile(profile_id: int) -> void:
	var ids: Array[int] = []
	for item in selection:
		if item["kind"] == "segment":
			ids.append(item["id"])
	if not ids.is_empty():
		edit_roads("road type", func() -> void:
			for id in ids:
				bridge.set_road_segment_profile(id, profile_id))
	_redraw()


func split_selected() -> void:
	if selection.size() != 1 or selection[0]["kind"] != "segment":
		return
	var length: float = _segment_info(selection[0]["id"])["length"]
	var token: int = bridge.snapshot_roads()
	var revision: int = bridge.get_roads_revision()
	var node: int = bridge.split_road_segment(selection[0]["id"], length * 0.5)
	keep_road_undo("split", token, revision)
	if node < 0:
		manager.notice.emit("This road cannot be split here")
		return
	selection = [{"kind": "node", "id": node}]
	_redraw()
	_announce()


func hover(point: Variant) -> void:
	_hovered = {}
	if point == null:
		_hover_shape.mesh = null
		return
	_pointer = Vector2(point.x, point.z)
	if not _drag.is_empty():
		_continue_drag()
		return
	_hovered = _pick(_pointer)
	_hover_shape.mesh = _shape_of(_hovered)
	# Handles and markers keep their screen size while the camera moves.
	if not selection.is_empty() or citizen >= 0:
		_redraw()


func press(point: Vector3, event: InputEventMouseButton) -> void:
	_press_at = event.position
	var at := Vector2(point.x, point.z)
	var handle := _pick_handle(at)
	if handle >= 0:
		_drag = {"kind": "handle", "id": selection[0]["id"], "index": handle, "from": at}
		return
	var picked := _pick(at)
	if picked.is_empty():
		clear()
		var found: int = bridge.pick_civ_at(at.x, at.y, clampf(manager.metres_per_pixel() * 12.0, 1.5, 25.0))
		if found >= 0:
			citizen = found
			_redraw()
			_announce()
		return
	citizen = -1
	var already := selection.has(picked)
	if event.shift_pressed:
		if already:
			selection.erase(picked)
		else:
			selection.append(picked)
	elif not already:
		selection = [picked]
	_drag = {"kind": picked["kind"], "id": picked["id"], "from": at}
	if picked["kind"] == "segment":
		_drag["t"] = bridge.closest_road_segment(at.x, at.y, 60.0).get("t", 0.5)
	_redraw()
	_announce()


func release() -> void:
	if _drag.get("moved", false) and _drag["undo"].is_valid():
		manager.push_undo("move", _drag["undo"])
	_drag = {}
	_redraw()
	_announce()


func _continue_drag() -> void:
	if not _drag.get("moved", false):
		if get_viewport().get_mouse_position().distance_to(_press_at) < DRAG_START_PIXELS:
			return
		_drag["moved"] = true
		_drag["undo"] = _capture_undo()
		_drag["last"] = _drag["from"]
	if _pointer == _drag["last"]:
		return
	match _drag["kind"]:
		"handle":
			bridge.set_road_segment_curve_control(_drag["id"], _drag["index"], _pointer.x, _pointer.y)
		"segment":
			if _selected_nodes().is_empty():
				bridge.drag_road_segment(_drag["id"], _drag["t"], _pointer.x, _pointer.y)
			else:
				_move_nodes(_pointer - _drag["last"])
		"node":
			_move_nodes(_pointer - _drag["last"])
	_drag["last"] = _pointer
	_redraw()


func _move_nodes(shift: Vector2) -> void:
	var ids := PackedInt32Array()
	var xs := PackedFloat32Array()
	var ys := PackedFloat32Array()
	var positions := _node_positions()
	for id in _selected_nodes():
		var to: Vector2 = (positions[id] + shift).clamp(camera.bounds.position, camera.bounds.end)
		ids.append(id)
		xs.append(to.x)
		ys.append(to.y)
	bridge.move_road_nodes(ids, xs, ys)


func _capture_undo() -> Callable:
	if _drag["kind"] == "node" or not _selected_nodes().is_empty():
		var ids := PackedInt32Array(_selected_nodes())
		var xs := PackedFloat32Array()
		var ys := PackedFloat32Array()
		var positions := _node_positions()
		for id in ids:
			xs.append(positions[id].x)
			ys.append(positions[id].y)
		return func() -> bool: return bridge.move_road_nodes(ids, xs, ys) > 0
	var id: int = _drag["id"]
	var controls: PackedVector2Array = bridge.get_road_segment_curve_controls(id)
	if controls.is_empty():
		# A bent straight road stays a curve; its control back on the chord draws it straight.
		var ends: PackedVector2Array = bridge.get_road_segment_endpoints(id)
		controls = PackedVector2Array([(ends[0] + ends[1]) * 0.5])
	return func() -> bool:
		var changed := false
		for index in controls.size():
			changed = bridge.set_road_segment_curve_control(id, index, controls[index].x, controls[index].y) or changed
		return changed


func _selected_nodes() -> Array[int]:
	var out: Array[int] = []
	for item in selection:
		if item["kind"] == "node":
			out.append(item["id"])
	return out


func _node_positions() -> Dictionary:
	var buffer: PackedFloat32Array = bridge.get_road_nodes_buffer()
	var out := {}
	for index in range(0, buffer.size(), 3):
		out[int(buffer[index + 2])] = Vector2(buffer[index], buffer[index + 1])
	return out


func _pick(at: Vector2) -> Dictionary:
	var reach := clampf(manager.metres_per_pixel() * 10.0, 3.0, 40.0)
	var node: Dictionary = bridge.pick_road_node(at.x, at.y, reach + 2.0)
	if not node.is_empty():
		return {"kind": "node", "id": int(node["id"])}
	var road: Dictionary = bridge.closest_road_segment(at.x, at.y, reach + 3.0)
	if not road.is_empty():
		return {"kind": "segment", "id": int(road["seg_id"])}
	return {}


func _handles() -> PackedVector2Array:
	if selection.size() == 1 and selection[0]["kind"] == "segment":
		return bridge.get_road_segment_curve_controls(selection[0]["id"])
	return PackedVector2Array()


func _pick_handle(at: Vector2) -> int:
	var handles := _handles()
	for index in handles.size():
		if at.distance_to(handles[index]) < manager.metres_per_pixel() * 12.0:
			return index
	return -1


func _shape_of(item: Dictionary) -> ArrayMesh:
	if item.is_empty():
		return null
	if item["kind"] == "segment":
		return Overlay.segment(bridge, item["id"])
	var positions := _node_positions()
	if not positions.has(item["id"]):
		return null
	return Overlay.disc(bridge, positions[item["id"]], maxf(6.0, manager.metres_per_pixel() * 9.0))


func _redraw() -> void:
	var shape: ArrayMesh = null
	for item in selection:
		shape = Overlay.merge(shape, _shape_of(item))
	_selected_shape.mesh = shape
	shape = null
	var pixel: float = manager.metres_per_pixel()
	var handles := _handles()
	if not handles.is_empty():
		var ends: PackedVector2Array = bridge.get_road_segment_endpoints(selection[0]["id"])
		for index in handles.size():
			shape = Overlay.merge(shape, Overlay.disc(bridge, handles[index], pixel * 8.0))
			shape = Overlay.merge(shape, Overlay.dashes(bridge, ends[mini(index, 1)], handles[index], pixel * 1.5, 5.0))
	_handle_shape.mesh = shape
	_route_shape.mesh = null
	if citizen >= 0:
		var route := PackedVector2Array()
		for stop: Vector3 in bridge.get_civ_route_buffer(citizen):
			route.append(Vector2(stop.x, stop.z))
		_route_shape.mesh = Overlay.ribbon(bridge, route, maxf(0.5, pixel * 2.0))


func _segment_info(id: int) -> Dictionary:
	var mesh: Dictionary = bridge.get_segment_highlight_mesh(id)
	if mesh.is_empty():
		return {"length": 0.0, "grade": 0.0}
	var vertices: PackedVector3Array = mesh["positions"]
	var length := 0.0
	var grade := 0.0
	var run := 0.0
	var from: Vector3 = (vertices[0] + vertices[1]) * 0.5
	var previous := from
	for index in range(2, vertices.size(), 2):
		var at := (vertices[index] + vertices[index + 1]) * 0.5
		var step := Vector2(at.x - previous.x, at.z - previous.z).length()
		length += step
		run += step
		previous = at
		if run >= 10.0:
			grade = maxf(grade, absf(at.y - from.y) / run)
			from = at
			run = 0.0
	return {"length": length, "grade": grade}


func _announce() -> void:
	if citizen >= 0:
		var info: Dictionary = bridge.inspect_civ(citizen)
		info["kind"] = "citizen"
		selection_changed.emit(info)
	elif selection.size() == 1 and selection[0]["kind"] == "segment":
		var info := _segment_info(selection[0]["id"])
		info.merge(selection[0])
		selection_changed.emit(info)
	elif selection.size() == 1:
		var degree: int = bridge.get_road_tangents_at_node(selection[0]["id"]).size()
		selection_changed.emit({"kind": "node", "id": selection[0]["id"], "roads": degree})
	elif not selection.is_empty():
		selection_changed.emit({"kind": "many", "count": selection.size()})
	else:
		selection_changed.emit({})
