extends RefCounted
## Drawing aids taken from the roads already built: guide lines running on from
## dead ends, and curve handles held tangent to the road a curve joins.

const REACH := 220.0
## A handle or end this far off a road's line, or less, is pulled onto it.
const TANGENT_TOLERANCE := deg_to_rad(10.0)
const END_TOLERANCE := deg_to_rad(15.0)

var _bridge: Node
var _revision := -1
var _rays: Array[Dictionary] = []


func _init(bridge: Node) -> void:
	_bridge = bridge


func _dead_ends() -> Array[Dictionary]:
	var revision: int = _bridge.get_roads_revision()
	if revision != _revision:
		_revision = revision
		_rays.clear()
		var buffer: PackedFloat32Array = _bridge.get_road_nodes_buffer()
		for index in range(0, buffer.size(), 3):
			var id := int(buffer[index + 2])
			var tangents: PackedVector2Array = _bridge.get_road_tangents_at_node(id)
			if tangents.size() == 1:
				_rays.append({"node": id, "origin": Vector2(buffer[index], buffer[index + 1]),
					"direction": tangents[0].normalized()})
	return _rays


## The guide line nearest `raw`, or the meeting point of two. Empty beyond
## `preview`; "snaps" is true within `capture`.
func find(raw: Vector2, capture: float, preview: float, exclude_node: int) -> Dictionary:
	var near: Array[Dictionary] = []
	for ray in _dead_ends():
		var origin: Vector2 = ray["origin"]
		var along := (raw - origin).dot(ray["direction"])
		if ray["node"] == exclude_node or along < 1.0 or along > REACH:
			continue
		var pos: Vector2 = origin + ray["direction"] * along
		var off := raw.distance_to(pos)
		if off <= preview:
			near.append({"ray": ray, "pos": pos, "off": off})
	if near.is_empty():
		return {}
	near.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a["off"] < b["off"])
	var first: Dictionary = near[0]["ray"]
	for index in range(1, near.size()):
		var second: Dictionary = near[index]["ray"]
		var meet: Variant = _meet(first["origin"], first["direction"], second["origin"], second["direction"])
		if meet != null and raw.distance_to(meet) <= capture:
			return {"pos": meet, "snaps": true, "rays": [first, second]}
	return {"pos": near[0]["pos"], "snaps": near[0]["off"] <= capture, "rays": [first]}


## Where a guide runs into a road near `raw`, as a road snap; empty when none does.
func road_hit(raw: Vector2, capture: float, exclude_node: int) -> Dictionary:
	var found := find(raw, capture, capture, exclude_node)
	if found.is_empty():
		return {}
	var ray: Dictionary = found["rays"][0]
	var direction: Vector2 = ray["direction"]
	var hit: Dictionary = _bridge.ray_hit_road_from_node(ray["node"], direction.x, direction.y,
		minf((raw - ray["origin"]).dot(direction) + capture, REACH))
	if hit.is_empty():
		return {}
	var pos := Vector2(hit["world_x"], hit["world_y"])
	if pos.distance_to(raw) > capture * 2.0:
		return {}
	return {"pos": pos, "kind": "road", "segment": hit["seg_id"], "along": hit["d"], "rays": [ray]}


## Directions a road may leave the snapped point in and stay smooth with what
## is there. Empty away from roads.
func tangents(snap: Dictionary) -> PackedVector2Array:
	match snap.get("kind", ""):
		"node":
			return _bridge.get_road_tangents_at_node(snap["node"])
		"road":
			var along := _direction_at(snap["segment"], snap["pos"])
			if along != Vector2.ZERO:
				return PackedVector2Array([along, -along])
	return PackedVector2Array()


func _direction_at(segment: int, at: Vector2) -> Vector2:
	var ends: PackedVector2Array = _bridge.get_road_segment_endpoints(segment)
	if ends.size() < 2:
		return Vector2.ZERO
	var controls: PackedVector2Array = _bridge.get_road_segment_curve_controls(segment)
	var best := Vector2.ZERO
	var best_distance := INF
	var previous := ends[0]
	for step in range(1, 65):
		var t := step / 64.0
		var point := ends[0].lerp(ends[1], t)
		if controls.size() == 1:
			point = ends[0].lerp(controls[0], t).lerp(controls[0].lerp(ends[1], t), t)
		elif controls.size() == 2:
			point = ends[0].bezier_interpolate(controls[0], controls[1], ends[1], t)
		var distance := at.distance_to(Geometry2D.get_closest_point_to_segment(at, previous, point))
		if distance < best_distance:
			best_distance = distance
			best = (point - previous).normalized()
		previous = point
	return best


## The first handle swung onto a tangent of the start road, or `cursor` when
## it is not close to one.
static func align_handle(start: Vector2, cursor: Vector2, directions: PackedVector2Array) -> Dictionary:
	var offset := cursor - start
	var best := TANGENT_TOLERANCE
	var out := {}
	for direction in directions:
		var error := absf(direction.angle_to(offset))
		if error < best and offset.length() >= 1.0:
			best = error
			out = {"pos": start + direction.normalized() * offset.length(), "direction": direction.normalized()}
	return out


## A quadratic handle moved along its first leg so the curve also arrives in
## line with the road at `end`. Null when that would move it far.
static func align_quadratic_end(start: Vector2, handle: Vector2, end: Vector2, directions: PackedVector2Array) -> Variant:
	var leg := (handle - start).normalized()
	for direction in directions:
		if absf((-direction).angle_to(end - handle)) > END_TOLERANCE:
			continue
		var meet: Variant = _meet(start, leg, end, direction)
		if meet != null and handle.distance_to(meet) < handle.distance_to(start) * 0.35:
			return meet
	return null


## The second cubic handle swung so the curve arrives in line with the road.
static func align_cubic_end(handle: Vector2, end: Vector2, directions: PackedVector2Array) -> Variant:
	var offset := handle - end
	for direction in directions:
		if absf(direction.angle_to(offset)) <= END_TOLERANCE:
			return end + direction.normalized() * offset.length()
	return null


## Meeting point of two rays, both travelling forwards at least a metre.
static func _meet(a: Vector2, a_direction: Vector2, b: Vector2, b_direction: Vector2) -> Variant:
	var cross := a_direction.cross(b_direction)
	if absf(cross) < 0.02:
		return null
	var first := (b - a).cross(b_direction) / cross
	var second := (b - a).cross(a_direction) / cross
	if first < 1.0 or second < 1.0 or first > REACH * 2.0:
		return null
	return a + a_direction * first
