extends Node3D
## What holds roads up: the map's bridge piers and parapets, and under raised
## player roads an earth bank with buttresses, or a deck on piers where the
## drop is deep or wet. Nothing here changes the terrain.

const RoadRenderer := preload("res://world/roads/road_renderer.gd")
const BANK_LIMIT := 6.0
const MIN_RISE := 0.2
const DECK_DEPTH := 1.0
const PARAPET := Vector2(0.35, 1.0)
const BANK_SLOPE := 1.2
const SUPPORT_SPACING := 30.0

var _bridge: Node
## The render view of the bridge, which holds the map meshes.
var _render: RefCounted
var _concrete := StandardMaterial3D.new()
var _earth := StandardMaterial3D.new()
var _map: MeshInstance3D
var _raised: MeshInstance3D
var _road_revision := -1
var _map_done := false
var _asphalt: ShaderMaterial


func setup(bridge: Node, render: RefCounted, _camera: Camera3D) -> void:
	_bridge = bridge
	_render = render
	_concrete.albedo_color = Color(0.58, 0.57, 0.54)
	_concrete.roughness = 0.9
	_earth.albedo_color = Color(0.27, 0.28, 0.17)
	_earth.roughness = 1.0
	_asphalt = RoadRenderer.surface_material("asphalt", RoadRenderer.surface_noise())
	for material: StandardMaterial3D in [_concrete, _earth]:
		material.cull_mode = BaseMaterial3D.CULL_DISABLED
	_map = MeshInstance3D.new()
	_raised = MeshInstance3D.new()
	add_child(_map)
	add_child(_raised)


func pending_work() -> int:
	return 0 if _bridge.get_road_geometry_revision() == _road_revision else 1


func _process(_delta: float) -> void:
	if not _map_done:
		_build_map()
	var revision: int = _bridge.get_road_geometry_revision()
	if revision != _road_revision:
		_road_revision = revision
		_build_raised()


## The map's bridges and the highways beyond the city never change; they arrive once its meshes are built.
func _build_map() -> void:
	var chunks: Array = _render.get_map_road_chunks()
	if chunks.is_empty():
		return
	_map_done = true
	for chunk: Dictionary in chunks:
		var mesh := ArrayMesh.new()
		for part: Array in [["bridge_arrays", _concrete], ["highway_arrays", _asphalt]]:
			if not chunk[part[0]].is_empty():
				mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, chunk[part[0]])
				mesh.surface_set_material(mesh.get_surface_count() - 1, part[1])
		if mesh.get_surface_count() == 0:
			continue
		var instance := MeshInstance3D.new()
		instance.mesh = mesh
		instance.position = chunk["origin"]
		_map.add_child(instance)


func _build_raised() -> void:
	var concrete := SurfaceTool.new()
	var earth := SurfaceTool.new()
	concrete.begin(Mesh.PRIMITIVE_TRIANGLES)
	earth.begin(Mesh.PRIMITIVE_TRIANGLES)
	var used := [false, false]
	for span: Dictionary in _bridge.get_elevated_spans():
		_build_span(span["points"], span["half_width"], concrete, earth, used)
	var mesh := ArrayMesh.new()
	for index in 2:
		if used[index]:
			var tool: SurfaceTool = [concrete, earth][index]
			tool.generate_normals()
			tool.commit(mesh)
			mesh.surface_set_material(mesh.get_surface_count() - 1, [_concrete, _earth][index])
	_raised.mesh = mesh


func _ground(at: Vector3) -> float:
	return _bridge.get_terrain_height(at.x, at.z)


func _build_span(points: PackedVector3Array, half: float, concrete: SurfaceTool, earth: SurfaceTool, used: Array) -> void:
	var along := 0.0
	var length := 0.0
	for index in points.size() - 1:
		length += Vector2(points[index].x, points[index].z).distance_to(Vector2(points[index + 1].x, points[index + 1].z))
	# Short spans still get a support.
	var next := minf(SUPPORT_SPACING, length) * 0.5
	for index in points.size() - 1:
		var a := points[index]
		var b := points[index + 1]
		var flat := Vector3(b.x - a.x, 0, b.z - a.z)
		along += flat.length()
		var right := flat.normalized().cross(Vector3.UP)
		var middle := a.lerp(b, 0.5)
		var rise := middle.y - _ground(middle)
		# One edge can hang over a dip while the centre rests on the ground.
		var gap := rise
		for side: float in [-1.0, 1.0]:
			gap = maxf(gap, middle.y - _ground(middle + right * side * half))
		var wet: bool = not _bridge.get_water_flow(middle.x, middle.z).is_empty()
		if gap < MIN_RISE and not wet:
			continue
		var bank := rise <= BANK_LIMIT and not wet
		var down := Vector3(0, -0.12, 0)
		for side: float in [-1.0, 1.0]:
			var out := right * side * half
			if bank:
				var foot_a := _foot(a + out, right * side)
				var foot_b := _foot(b + out, right * side)
				_quad(earth, a + out + down, b + out + down, foot_b, foot_a)
				used[1] = true
			else:
				var low := Vector3(0, -DECK_DEPTH, 0)
				var high := Vector3(0, PARAPET.y, 0)
				var lip := out + right * side * PARAPET.x
				_quad(concrete, a + lip + low, b + lip + low, b + lip + high, a + lip + high)
				_quad(concrete, a + out + high, b + out + high, b + out + down, a + out + down)
				_quad(concrete, a + out + high, b + out + high, b + lip + high, a + lip + high)
				_quad(concrete, a + lip + low, b + lip + low, b + low, a + low)
				used[0] = true
		# Closes the bank where it meets a bridge or ends in the air.
		if bank and (index == 0 or index == points.size() - 2):
			var end := a if index == 0 else b
			_quad(earth, end - right * half + down, end + right * half + down,
				_foot(end + right * half, right), _foot(end - right * half, -right))
		if along >= next:
			next = along + SUPPORT_SPACING
			if bank and rise > 2.0:
				for side: float in [-1.0, 1.0]:
					var top := middle + right * side * (half + 0.2)
					var foot := _foot(top, right * side)
					_post(concrete, top.lerp(foot, 0.5), Vector3(0.7, 0, 0.7), _ground(top) - 0.5, middle.y)
					used[0] = true
			elif not bank and rise > 2.5:
				_post(concrete, middle, Vector3(half * 0.4, 0, half * 0.4), _ground(middle) - 1.5, middle.y - DECK_DEPTH)
				used[0] = true


## Where a bank sloping out from a deck edge reaches the ground.
func _foot(edge: Vector3, outward: Vector3) -> Vector3:
	var reach := maxf(edge.y - _ground(edge), 0.0) * BANK_SLOPE
	var at := edge + outward * reach
	at.y = minf(_ground(at), edge.y) - 0.3
	return at


func _post(tool: SurfaceTool, centre: Vector3, size: Vector3, low: float, high: float) -> void:
	var corners: Array[Vector3] = []
	for offset: Vector2 in [Vector2(-1, -1), Vector2(1, -1), Vector2(1, 1), Vector2(-1, 1)]:
		corners.append(Vector3(centre.x + offset.x * size.x, low, centre.z + offset.y * size.z))
	var up := Vector3(0, high - low, 0)
	for index in 4:
		var p := corners[index]
		var q := corners[(index + 1) % 4]
		_quad(tool, p, q, q + up, p + up)


func _quad(tool: SurfaceTool, a: Vector3, b: Vector3, c: Vector3, d: Vector3) -> void:
	tool.set_smooth_group(-1)
	for vertex: Vector3 in [a, b, c, a, c, d]:
		tool.add_vertex(vertex)
