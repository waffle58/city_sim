extends "res://tools/tool.gd"
## Draws roads click by click with a live preview. Every mode ends by chaining:
## the finished road's end is the next road's start until the player cancels.

const Overlay := preload("res://tools/overlay.gd")
const RoadGuides := preload("res://tools/road_guides.gd")

enum Mode { STRAIGHT, CURVE, CUBIC, FREEFORM }
enum { KIND_STRAIGHT = 0, KIND_CUBIC = 1, KIND_QUADRATIC = 2 }

const ANGLE_STEP := PI / 12.0
const ANGLE_TOLERANCE := deg_to_rad(4.0)
const LENGTH_STEP := 5.0
const GUIDE_REACH := 400.0
const MIN_LENGTH := 6.0
const STEEP_GRADE := 0.12
const ELEVATION_STEP := 2.0
const MAX_ELEVATION := 40.0
## Ground this far above a raised deck would poke through it.
const CLIP_TOLERANCE := 0.6
const GRADE_WINDOW := 20.0

const GOOD := Color(0.30, 0.68, 0.92, 0.55)
const STEEP := Color(0.96, 0.66, 0.20, 0.60)
const BAD := Color(0.92, 0.26, 0.26, 0.60)
const GUIDE := Color(1.0, 1.0, 1.0, 0.65)

signal options_changed
signal profiles_changed

var mode := Mode.STRAIGHT
var profile_id := 0
var snap_to_roads := true
var snap_to_angles := true
var snap_to_grid := false
var grid_size := 10.0
## Height of new road ends above the ground, in metres. Zero follows the land.
var elevation := 0.0
## Deck height at the start node.
var _start_height := 0.0

## Start node of the road being drawn, or -1 before the first click.
var start_node := -1
var start := Vector2.ZERO
## Bends placed so far in curved modes.
var bends: Array[Vector2] = []
## Direction the last road left the start node in; zero when there is none.
var heading := Vector2.ZERO

## Nodes made for the unfinished road; cancelling removes them and heals splits.
var _pending := PackedInt32Array()
var _reference_directions: Array[Vector2] = []
var _profiles := {}
var _cursor := Vector2.ZERO
var _snap := {}
var _plan := {}
var _aids: RoadGuides
## Guide lines to draw for the cursor, snapped to or only nearby.
var _near_rays: Array = []

var _ghost: MeshInstance3D
var _centre: MeshInstance3D
var _guides: MeshInstance3D
var _markers: MeshInstance3D
var _dot: MeshInstance3D


func _ready() -> void:
	_ghost = Overlay.instance(self, GOOD, 1)
	_centre = Overlay.instance(self, Color(1, 1, 1, 0.8), 2)
	_guides = Overlay.instance(self, GUIDE, 2)
	_markers = Overlay.instance(self, Color(1.0, 0.85, 0.3, 0.9), 3)
	_dot = Overlay.instance(self, Color.WHITE, 4)
	_aids = RoadGuides.new(bridge)
	reload_profiles()


func reload_profiles() -> void:
	_profiles.clear()
	for entry: Dictionary in bridge.get_road_profiles():
		_profiles[int(entry["id"])] = entry
	profiles_changed.emit()


func deactivate() -> void:
	_clear_preview()


func set_mode(value: Mode) -> void:
	mode = value
	bends.clear()
	manager.refresh()
	options_changed.emit()


func set_profile(id: int) -> void:
	profile_id = id
	manager.refresh()
	options_changed.emit()


## Raises or lowers the road ends still to be placed.
func change_elevation(steps: int) -> void:
	set_option("elevation", clampf(elevation + steps * ELEVATION_STEP, 0.0, MAX_ELEVATION))


func set_option(option: String, value: Variant) -> void:
	set(option, value)
	manager.refresh()
	options_changed.emit()


func profile() -> Dictionary:
	return _profiles.get(profile_id, {})


func hint() -> String:
	if start_node < 0:
		return "Click to start a road"
	var back := "  |  Right-click to step back"
	match mode:
		Mode.CURVE: return ("Click where the road bends" if bends.is_empty() else "Click to finish the curve") + back
		Mode.CUBIC: return ["Click the first bend", "Click the second bend", "Click to finish the curve"][bends.size()] + back
		Mode.FREEFORM: return "Click to add a smooth section" + back
	return "Click to build" + back


func takes_page_keys() -> bool:
	return true


func key(event: InputEventKey) -> bool:
	if event.physical_keycode == KEY_TAB:
		set_mode(((mode + 1) % Mode.size()) as Mode)
		return true
	if event.physical_keycode in [KEY_PAGEUP, KEY_PAGEDOWN]:
		change_elevation(1 if event.physical_keycode == KEY_PAGEUP else -1)
		return true
	return false


## Steps back one bend, then drops the start point.
func cancel() -> bool:
	if not bends.is_empty():
		bends.pop_back()
		return true
	if start_node < 0:
		return false
	_drop_pending()
	start_node = -1
	heading = Vector2.ZERO
	_clear_preview()
	return true


func _drop_pending() -> void:
	if not _pending.is_empty():
		bridge.cancel_road_nodes(_pending)
		_pending = PackedInt32Array()


func hover(point: Variant) -> void:
	if point == null:
		_clear_preview()
		return
	_snap = _resolve(Vector2(point.x, point.z))
	_cursor = _snap["pos"]
	_draw_cursor()
	if start_node < 0:
		_ghost.mesh = null
		_centre.mesh = null
		_markers.mesh = null
		_plan = {}
		manager.show_readout(_start_readout())
		return
	_plan = _make_plan(_cursor)
	_draw_plan()


func press(_point: Vector3, _event: InputEventMouseButton) -> void:
	if start_node < 0:
		if _blocked_by_water(_cursor):
			manager.notice.emit("Roads cannot start in water")
			return
		start_node = _node_for(_snap)
		start = _cursor
		_start_height = _end_height(_snap)
		_gather_references()
	elif bends.size() < _bends_needed():
		if _cursor.distance_to(start) >= 1.0:
			bends.append(_cursor)
	else:
		_build()
	manager.refresh()


func _bends_needed() -> int:
	match mode:
		Mode.CURVE: return 1
		Mode.CUBIC: return 2
	return 0


func _build() -> void:
	_plan = _make_plan(_cursor)
	if _plan["problem"] != "":
		manager.notice.emit(_plan["problem"])
		return
	var nodes_before := _node_ids()
	for id in _pending:
		nodes_before.erase(id)
	var end_node := _node_for(_snap)
	if end_node == start_node:
		manager.notice.emit("The road needs two different ends")
		return
	_split_crossed_roads(_plan["crossings"])
	var a: Vector2 = _plan["control_a"]
	var b: Vector2 = _plan["control_b"]
	var result: Dictionary
	var raised: bool = _plan["raised"]
	var heights: Vector2 = _plan["heights"]
	var end_height := heights.y
	match -1 if raised else int(_plan["kind"]):
		-1: result = bridge.add_elevated_road(start_node, end_node, profile_id, _plan["kind"], a, b, heights)
		KIND_STRAIGHT: result = bridge.add_road_segment(start_node, end_node, true, profile_id)
		KIND_QUADRATIC: result = bridge.add_road_segment_quadratic(start_node, end_node, a.x, a.y, true, profile_id)
		KIND_CUBIC: result = bridge.add_road_segment_curved(start_node, end_node, a.x, a.y, b.x, b.y, true, profile_id)
	if result.is_empty() or result.has("reason"):
		_drop_pending_except(start_node)
		manager.notice.emit(result.get("reason", "A road already connects these points"))
		return
	_pending = PackedInt32Array()
	var added := PackedInt32Array()
	for id: int in _node_ids():
		if not nodes_before.has(id):
			added.append(id)
	manager.push_undo("road", _undo_build.bind(_plan["points"], added))
	heading = _plan["end_direction"]
	start_node = end_node
	start = _cursor
	_start_height = end_height
	bends.clear()
	_gather_references()


## The bridge cuts crossed roads itself, but only remembers how to rejoin the
## ones cut on request. Cutting them first is what makes undo whole.
func _split_crossed_roads(crossings: PackedVector2Array) -> void:
	for crossing in crossings:
		if not bridge.pick_road_node(crossing.x, crossing.y, 0.5).is_empty():
			continue
		var road: Dictionary = bridge.closest_road_segment(crossing.x, crossing.y, 1.0)
		if not road.is_empty():
			var id: int = bridge.split_road_segment(road["seg_id"], road["d"])
			if id >= 0:
				_pending.append(id)


func _drop_pending_except(keep: int) -> void:
	var extra := PackedInt32Array()
	for id in _pending:
		if id != keep:
			extra.append(id)
	bridge.cancel_road_nodes(extra)
	_pending = PackedInt32Array([keep]) if _pending.has(keep) else PackedInt32Array()


## Remove the sections lying on the built path, then the nodes made for it,
## which also rejoins roads it had split.
func _undo_build(points: PackedVector2Array, added: PackedInt32Array) -> bool:
	var doomed := {}
	for index in points.size():
		var found: Dictionary = bridge.closest_road_segment(points[index].x, points[index].y, 1.0)
		if found.is_empty() or doomed.has(found["seg_id"]):
			continue
		var on_path := true
		for end: Vector2 in bridge.get_road_segment_endpoints(found["seg_id"]):
			on_path = on_path and _distance_to_path(end, points) < 1.0
		if on_path:
			doomed[found["seg_id"]] = true
	for id: int in doomed:
		bridge.delete_road_segment(id)
	bridge.cancel_road_nodes(added)
	return not doomed.is_empty()


func _distance_to_path(at: Vector2, points: PackedVector2Array) -> float:
	var best := INF
	for index in points.size() - 1:
		best = minf(best, at.distance_to(Geometry2D.get_closest_point_to_segment(at, points[index], points[index + 1])))
	return best


func _node_ids() -> Dictionary:
	var buffer: PackedFloat32Array = bridge.get_road_nodes_buffer()
	var out := {}
	for index in range(2, buffer.size(), 3):
		out[int(buffer[index])] = true
	return out


func _node_for(snap: Dictionary) -> int:
	if snap["kind"] == "node":
		return snap["node"]
	var id := -1
	if snap["kind"] == "road":
		id = bridge.split_road_segment(snap["segment"], snap["along"])
	if id < 0:
		id = bridge.add_road_node(snap["pos"].x, snap["pos"].y)
	_pending.append(id)
	return id


## Directions new roads may line up with: the ones already leaving the start,
## or the map axes when nothing does.
func _gather_references() -> void:
	_reference_directions.clear()
	for tangent: Vector2 in bridge.get_road_tangents_at_node(start_node):
		_reference_directions.append(tangent.normalized())
	if heading == Vector2.ZERO and not _reference_directions.is_empty():
		heading = _reference_directions[0]
	if _reference_directions.is_empty():
		_reference_directions = [Vector2.RIGHT]


## Alignment aids follow the angle switch; holding Shift places freely.
func _aligning() -> bool:
	return snap_to_angles and not Input.is_key_pressed(KEY_SHIFT)


func _resolve(raw: Vector2) -> Dictionary:
	var reach := clampf(manager.metres_per_pixel() * 14.0, 4.0, 40.0)
	var capture := clampf(reach * 0.6, 3.0, 8.0)
	var placing_bend := start_node >= 0 and bends.size() < _bends_needed()
	var aligning := _aligning()
	_near_rays = []
	if snap_to_roads and not placing_bend:
		var node: Dictionary = bridge.pick_road_node(raw.x, raw.y, reach * 1.3)
		if not node.is_empty() and node["id"] != start_node:
			return {"pos": Vector2(node["x"], node["y"]), "kind": "node", "node": node["id"]}
		var road: Dictionary = bridge.closest_road_segment(raw.x, raw.y, reach)
		if not road.is_empty():
			# A guide crossing this road beats the nearest point on it.
			var hit := _aids.road_hit(raw, capture, start_node) if aligning else {}
			if not hit.is_empty() and (start_node < 0 or hit["pos"].distance_to(start) > MIN_LENGTH):
				_near_rays = hit["rays"]
				return hit
			var on_road := Vector2(road["world_x"], road["world_y"])
			if start_node < 0 or on_road.distance_to(start) > MIN_LENGTH:
				return {"pos": on_road, "kind": "road", "segment": road["seg_id"], "along": road["d"]}
	if snap_to_grid:
		return {"pos": raw.snapped(Vector2(grid_size, grid_size)), "kind": "grid"}
	var guide := _aids.find(raw, capture, capture * 2.0, start_node) if aligning else {}
	if not guide.is_empty():
		_near_rays = guide["rays"]
	if aligning and placing_bend and bends.is_empty():
		var held := RoadGuides.align_handle(start, raw, bridge.get_road_tangents_at_node(start_node))
		if not held.is_empty():
			return _hold_tangent(held, capture)
	if not guide.is_empty() and guide["snaps"] and (start_node < 0 or guide["pos"].distance_to(start) > MIN_LENGTH):
		return {"pos": guide["pos"], "kind": "guide"}
	if snap_to_angles and start_node >= 0 and not Input.is_key_pressed(KEY_SHIFT):
		return _snap_direction(raw, reach)
	return {"pos": raw, "kind": ""}


## A handle on the start road's tangent, slid to where a guide crosses it so the
## curve can leave one road and meet another smoothly.
func _hold_tangent(held: Dictionary, capture: float) -> Dictionary:
	var pos: Vector2 = held["pos"]
	var direction: Vector2 = held["direction"]
	for ray: Dictionary in _near_rays:
		var meet: Variant = Geometry2D.line_intersects_line(start, direction, ray["origin"], ray["direction"])
		if meet != null and pos.distance_to(meet) <= capture * 2.0 and (meet - start).dot(direction) > 1.0:
			pos = meet
			break
	return {"pos": pos, "kind": "tangent", "origin": start, "direction": direction}


func _snap_direction(raw: Vector2, reach: float) -> Dictionary:
	var origin := start if bends.is_empty() else bends[-1]
	var offset := raw - origin
	var length := offset.length()
	if length < 1.0:
		return {"pos": raw, "kind": ""}
	var references := _reference_directions
	if not bends.is_empty():
		references = [(origin - (start if bends.size() == 1 else bends[-2])).normalized()]
	var best := Vector2.ZERO
	var best_error := ANGLE_TOLERANCE
	for reference in references:
		var turn := reference.angle_to(offset)
		var snapped_turn := snappedf(turn, ANGLE_STEP)
		if absf(turn - snapped_turn) < best_error:
			best_error = absf(turn - snapped_turn)
			best = reference.rotated(snapped_turn)
	if best == Vector2.ZERO:
		return {"pos": raw, "kind": ""}
	var whole := maxf(snappedf(length, LENGTH_STEP), LENGTH_STEP)
	if absf(whole - length) < minf(reach, LENGTH_STEP * 0.5):
		length = whole
	return {"pos": origin + best * length, "kind": "angle", "origin": origin, "direction": best}


func _make_plan(end: Vector2) -> Dictionary:
	var kind := KIND_STRAIGHT
	var a := Vector2.ZERO
	var b := Vector2.ZERO
	if mode == Mode.CURVE and not bends.is_empty():
		kind = KIND_QUADRATIC
		a = bends[0]
	elif mode == Mode.CUBIC and bends.size() == 1:
		kind = KIND_QUADRATIC
		a = bends[0]
	elif mode == Mode.CUBIC and bends.size() == 2:
		kind = KIND_CUBIC
		a = bends[0]
		b = bends[1]
	elif mode == Mode.FREEFORM and heading != Vector2.ZERO:
		var chord := end - start
		var turn := absf(heading.angle_to(chord))
		if turn > deg_to_rad(1.0) and turn < deg_to_rad(80.0):
			kind = KIND_QUADRATIC
			a = start + heading * chord.length() * 0.5 / cos(turn)
	# Arrive in line with the road being joined, unless only that is refused.
	if _aligning() and _snap.get("kind", "") in ["node", "road"] and end.distance_to(start) >= MIN_LENGTH:
		var directions := _aids.tangents(_snap)
		var moved: Variant = null
		if kind == KIND_QUADRATIC:
			moved = RoadGuides.align_quadratic_end(start, a, end, directions)
		elif kind == KIND_CUBIC:
			moved = RoadGuides.align_cubic_end(b, end, directions)
		if moved != null:
			var aligned := _plan_with(kind, end, moved if kind == KIND_QUADRATIC else a, moved if kind == KIND_CUBIC else b)
			if aligned["problem"] == "":
				aligned["tangent"] = true
				return aligned
	return _plan_with(kind, end, a, b)


func _plan_with(kind: int, end: Vector2, a: Vector2, b: Vector2) -> Dictionary:
	var points := _sample(kind, end, a, b)
	var out := {
		"kind": kind, "control_a": a, "control_b": b, "points": points,
		"end_direction": (points[-1] - points[-2]).normalized() if points.size() > 1 else Vector2.ZERO,
		"length": 0.0, "grade": 0.0, "crossings": PackedVector2Array(), "problem": "",
	}
	var heights := Vector2(_start_height, _end_height(_snap))
	out["heights"] = heights
	# Either end off the ground makes the whole section a fixed slope.
	out["raised"] = elevation > 0.0 or absf(heights.x - _ground(start)) > 0.5 \
		or absf(heights.y - _ground(end)) > 0.5
	_measure(out)
	if out["length"] >= MIN_LENGTH:
		if out["raised"]:
			out["crossings"] = bridge.preview_elevated_crossings(start_node, end, kind, a, b, heights)
		else:
			out["crossings"] = bridge.preview_road_intersections(
				start_node, end.x, end.y, kind, a.x, a.y, b.x, b.y)
	return out


func _sample(kind: int, end: Vector2, a: Vector2, b: Vector2) -> PackedVector2Array:
	var span := start.distance_to(end) if kind == KIND_STRAIGHT else start.distance_to(a) + a.distance_to(end)
	if kind == KIND_CUBIC:
		span = start.distance_to(a) + a.distance_to(b) + b.distance_to(end)
	var count := clampi(ceili(span / 4.0), 1, 400)
	var out := PackedVector2Array()
	for index in count + 1:
		var t := float(index) / count
		match kind:
			KIND_STRAIGHT: out.append(start.lerp(end, t))
			KIND_QUADRATIC: out.append(start.lerp(a, t).lerp(a.lerp(end, t), t))
			KIND_CUBIC: out.append(start.bezier_interpolate(a, b, end, t))
	return out


func _measure(plan: Dictionary) -> void:
	var points: PackedVector2Array = plan["points"]
	var bounds: Rect2 = camera.bounds
	var raised: bool = plan["raised"]
	var heights: Vector2 = plan["heights"]
	var total := 0.0
	for index in range(1, points.size()):
		total += points[index].distance_to(points[index - 1])
	var half: float = profile().get("width", 9.5) * 0.5
	var window_start := 0.0
	var window_height: float = bridge.get_terrain_height(points[0].x, points[0].y)
	var length := 0.0
	for index in points.size():
		if index > 0:
			length += points[index].distance_to(points[index - 1])
		if length - window_start >= GRADE_WINDOW or (index == points.size() - 1 and length - window_start > 5.0):
			var height: float = bridge.get_terrain_height(points[index].x, points[index].y)
			plan["grade"] = maxf(plan["grade"], absf(height - window_height) / (length - window_start))
			window_start = length
			window_height = height
		if not bounds.has_point(points[index]):
			plan["problem"] = "Outside the buildable area"
		elif plan["problem"] == "" and not raised and _blocked_by_water(points[index]):
			plan["problem"] = "Roads cannot cross open water: raise the road"
		elif plan["problem"] == "" and raised:
			var deck := lerpf(heights.x, heights.y, length / maxf(total, 0.01))
			var side := (points[mini(index + 1, points.size() - 1)] - points[maxi(index - 1, 0)]).normalized().orthogonal() * half
			for at: Vector2 in [points[index], points[index] + side, points[index] - side]:
				if _ground(at) > deck + CLIP_TOLERANCE:
					plan["problem"] = "The ground is in the way: raise the road"
			if camera.surface_height(points[index].x, points[index].y) > deck - 1.5 and _blocked_by_water(points[index]):
				plan["problem"] = "Too low over the water: raise the road"
	plan["length"] = length
	if raised:
		plan["grade"] = absf(heights.y - heights.x) / maxf(length, 0.01)
	if length < MIN_LENGTH:
		plan["problem"] = "Too short"
	elif plan["problem"] == "":
		plan["problem"] = bridge.get_road_refusal(points[0], points[-1], profile_id, plan["kind"],
			plan["control_a"], plan["control_b"], raised, heights)


func _ground(at: Vector2) -> float:
	return bridge.get_terrain_height(at.x, at.y)


## Deck height where a road would end: joined roads keep theirs.
func _end_height(snap: Dictionary) -> float:
	match snap["kind"]:
		"node": return bridge.get_road_node_height(snap["node"])
		"road": return _ground(snap["pos"]) if elevation == 0.0 else maxf(_ground(snap["pos"]), _road_height(snap))
	return _ground(snap["pos"]) + elevation


func _road_height(snap: Dictionary) -> float:
	return bridge.get_road_height_at(snap["segment"], snap["along"])


func _blocked_by_water(at: Vector2) -> bool:
	return camera.surface_height(at.x, at.y) > bridge.get_terrain_height(at.x, at.y) + 0.3


func _start_readout() -> String:
	match _snap["kind"]:
		"node": return "Join junction"
		"road": return "Join road"
		"guide": return "In line with road"
	return ""


func _draw_cursor() -> void:
	var pixel: float = manager.metres_per_pixel()
	_dot.mesh = Overlay.disc(bridge, _cursor, pixel * 6.0)
	Overlay.tint(_dot, Color(0.35, 0.95, 0.55, 0.95) if _snap["kind"] in ["node", "road"] else Color(1, 1, 1, 0.9))
	_guides.mesh = null
	for ray: Dictionary in _near_rays:
		var length := minf((_cursor - ray["origin"]).dot(ray["direction"]) + 30.0, RoadGuides.REACH)
		_guides.mesh = Overlay.merge(_guides.mesh, Overlay.dashes(bridge, ray["origin"],
			ray["origin"] + ray["direction"] * length, pixel * 1.6, 6.0))
	if _snap["kind"] in ["angle", "tangent"]:
		var origin: Vector2 = _snap["origin"]
		var direction: Vector2 = _snap["direction"]
		var reach := maxf(origin.distance_to(_cursor) * 1.5, 60.0)
		_guides.mesh = Overlay.merge(_guides.mesh, Overlay.dashes(bridge, origin,
			origin + direction * minf(reach, GUIDE_REACH), pixel * 1.6, 6.0))
	for index in bends.size():
		var from := start if index == 0 else bends[index - 1]
		_guides.mesh = Overlay.merge(_guides.mesh, Overlay.dashes(bridge, from, bends[index], pixel * 1.6, 4.0))
	manager.aids.show_grid(snap_to_grid, Vector2.ZERO, 0.0, grid_size)
	manager.aids.move_cursor(Vector3(_cursor.x, bridge.get_terrain_height(_cursor.x, _cursor.y), _cursor.y))


func _draw_plan() -> void:
	var points: PackedVector2Array = _plan["points"]
	var bad: bool = _plan["problem"] != ""
	var steep: bool = _plan["grade"] > STEEP_GRADE
	_ghost.mesh = Overlay.ribbon(bridge, points, profile().get("width", 9.5))
	Overlay.tint(_ghost, BAD if bad else (STEEP if steep else GOOD))
	_centre.mesh = Overlay.ribbon(bridge, points, manager.metres_per_pixel() * 1.6)
	_markers.mesh = null
	var crossings: PackedVector2Array = _plan["crossings"]
	var radius: float = profile().get("width", 9.5) * 0.5 + 1.5
	for crossing in crossings:
		_markers.mesh = Overlay.merge(_markers.mesh, Overlay.ring(bridge, crossing, radius, maxf(0.5, manager.metres_per_pixel() * 2.0)))
	var text := "%.0f m   grade %.1f %%" % [_plan["length"], _plan["grade"] * 100.0]
	if _snap["kind"] == "angle" and bends.is_empty():
		var turn := rad_to_deg(absf(_reference_directions[0].angle_to(_snap["direction"])))
		text += "   %d°" % roundi(turn)
	if _snap["kind"] == "tangent" or _plan.has("tangent"):
		text += "   tangent"
	elif _snap["kind"] == "guide":
		text += "   in line"
	if _plan["raised"]:
		text += "   %+.0f m" % (_plan["heights"].y - _ground(points[-1]))
	if not crossings.is_empty():
		text += "   %d junction%s" % [crossings.size(), "" if crossings.size() == 1 else "s"]
	if bad:
		text = _plan["problem"]
	elif steep:
		text += "   steep"
	manager.show_readout(text, bad or steep)


func _clear_preview() -> void:
	for shape: MeshInstance3D in [_ghost, _centre, _guides, _markers, _dot]:
		shape.mesh = null
	manager.aids.show_grid(false)
	manager.show_readout("")
