extends RefCounted
## Map view: how steep each road is, from the terrain the road surface along its centre line.

const GENTLE := Color(0.25, 0.70, 0.35)
const STEEP := Color(0.93, 0.74, 0.20)
const SEVERE := Color(0.80, 0.18, 0.16)
const NAME := "RoadGrade"
const STEP := 8.0
## Road surface vertices are looked up within this distance of the centre line.
const REACH := 4.0


## Rebuilds the ribbons when roads or terrain change while the view is on.
class Ribbons extends MeshInstance3D:
	var bridge: Object
	var build: Callable
	var _revisions := []

	func _process(_delta: float) -> void:
		var revisions := [bridge.get_roads_revision(), bridge.get_terrain_revision()]
		if revisions != _revisions:
			_revisions = revisions
			build.call(bridge, self)


static func register() -> void:
	UiRegistry.add_overlay("road_grade", {"icon": "slope", "title": "Road grade", "order": 15, "combines": false,
		"legend": [[GENTLE, "Gentle, under 4 %"], [STEEP, "Steep, 8 %"], [SEVERE, "Very steep, 12 % and over"]],
		"set_active": _set_active})


static func _set_active(city: Node, on: bool) -> void:
	var old: Node = city.world.get_node_or_null(NAME)
	if old != null:
		city.world.remove_child(old)
		old.queue_free()
	if on:
		var node := Ribbons.new()
		node.name = NAME
		node.bridge = city.bridge
		node.build = _build
		city.world.add_child(node)


static func _color(grade: float) -> Color:
	if grade < 0.08:
		return GENTLE.lerp(STEEP, clampf((grade - 0.04) / 0.04, 0.0, 1.0))
	return STEEP.lerp(SEVERE, clampf((grade - 0.08) / 0.04, 0.0, 1.0))


static func _build(bridge: Object, node: MeshInstance3D) -> void:
	var points := PackedVector3Array()
	var colors := PackedColorArray()
	var nodes := {}
	var buffer: PackedFloat32Array = bridge.get_road_nodes_buffer()
	for i in range(0, buffer.size(), 3):
		nodes[Vector2(buffer[i], buffer[i + 1])] = int(buffer[i + 2])
	var surface := _surface(bridge)
	var left: int = bridge.get_road_segment_count()
	var id := 0
	# Ids have gaps where roads were removed.
	while left > 0 and id < 200000:
		var ends: PackedVector2Array = bridge.get_road_segment_endpoints(id)
		if not ends.is_empty():
			left -= 1
			var heights := Vector2(bridge.get_road_node_height(nodes.get(ends[0], -1)),
				bridge.get_road_node_height(nodes.get(ends[1], -1)))
			_ribbon(surface, ends, heights, bridge.get_road_segment_curve_controls(id), points, colors)
		id += 1
	node.mesh = null
	if points.is_empty():
		return
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_COLOR] = colors
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.vertex_color_use_as_albedo = true
	material.vertex_color_is_srgb = true
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	material.no_depth_test = true
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.render_priority = 110
	node.mesh = mesh
	node.material_override = material
	node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF


## Road surface vertices, bucketed by REACH-sized cell.
static func _surface(bridge: Object) -> Dictionary:
	var cells := {}
	var meshes: Dictionary = bridge.get_road_segments_buffer()
	for vertex: Vector3 in meshes.get("asphalt_positions", PackedVector3Array()):
		var cell := Vector2i((Vector2(vertex.x, vertex.z) / REACH).floor())
		if not cells.has(cell):
			cells[cell] = []
		cells[cell].append(vertex)
	return cells


## Height of the road surface at `at`. Where roads cross at two levels, the one
## closest to `expected` (the line between the end nodes) wins.
static func _height(surface: Dictionary, at: Vector2, expected: float) -> float:
	var best := INF
	var cell := Vector2i((at / REACH).floor())
	for x in range(-1, 2):
		for z in range(-1, 2):
			for vertex: Vector3 in surface.get(cell + Vector2i(x, z), []):
				if at.distance_squared_to(Vector2(vertex.x, vertex.z)) <= REACH * REACH \
						and absf(vertex.y - expected) < absf(best - expected):
					best = vertex.y
	return expected if is_inf(best) else best


## Straight, quadratic (one control) or cubic (two) centre line, cut into short quads.
static func _ribbon(surface: Dictionary, ends: PackedVector2Array, heights: Vector2, controls: PackedVector2Array,
		points: PackedVector3Array, colors: PackedColorArray) -> void:
	var a := ends[0]
	var b := ends[1]
	var length := a.distance_to(b)
	if controls.size() > 0:
		length = a.distance_to(controls[0]) + controls[controls.size() - 1].distance_to(b)
	var count := maxi(ceili(length / STEP), 1)
	var from := a
	var from_y := _height(surface, a, heights.x)
	for i in range(1, count + 1):
		var t := float(i) / count
		var to := a.lerp(b, t)
		if controls.size() == 1:
			to = a.lerp(controls[0], t).lerp(controls[0].lerp(b, t), t)
		elif controls.size() == 2:
			to = a.bezier_interpolate(controls[0], controls[1], b, t)
		var to_y := _height(surface, to, lerpf(heights.x, heights.y, t))
		var color := _color(absf(to_y - from_y) / maxf(from.distance_to(to), 0.1))
		var side := (to - from).normalized().orthogonal() * 3.0
		var corners: Array[Vector3] = []
		for corner: Array in [[from + side, from_y], [from - side, from_y], [to - side, to_y], [to + side, to_y]]:
			corners.append(Vector3(corner[0].x, corner[1] + 0.6, corner[0].y))
		for index: int in [0, 1, 2, 0, 2, 3]:
			points.append(corners[index])
			colors.append(color)
		from = to
		from_y = to_y
