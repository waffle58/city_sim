extends Node3D
## Draws the sea, lakes and rivers. The map's water never changes while playing,
## so its meshes are uploaded once, a few per frame. Lakes the player makes are
## drawn again whenever one of them changes, and so are the player's rivers.

const Library := preload("res://assets/water/library.gd")
const OPEN_SHADER := preload("res://world/water/water_open.gdshader")
const RIVER_SHADER := preload("res://world/water/water_river.gdshader")

## The sea is a disc around the camera that reaches nearly to the far plane.
const SEA_RADII: Array[float] = [60.0, 250.0, 1000.0, 4000.0, 16000.0, 50000.0, 115000.0]
const SEA_SIDES := 48
const SEA_SNAP := 64.0
## Streams are a few metres wide and vanish under the trees beyond this.
const STREAM_DISTANCE := 5000.0
const RIVER_DISTANCE := 30000.0
const UPLOADS_PER_FRAME := 24
## Rivers in and out of one lake that the shader can take.
const MAX_PORTS := 8
const UNDERWATER_SHADER := preload("res://world/water/underwater.gdshader")

var _camera: Camera3D
var _bridge: Node
var _underwater: MeshInstance3D
var _sea: MeshInstance3D
var _waiting: Array[Dictionary] = []
var _render: RefCounted
var _lake_material: ShaderMaterial
var _player_lakes: Array[MeshInstance3D] = []
var _player_lakes_revision := 0
var _river_material: ShaderMaterial
var _player_rivers: Array[MeshInstance3D] = []
var _player_rivers_revision := 0


func setup(bridge: Node, render: RefCounted, camera: Camera3D) -> void:
	_bridge = bridge
	_camera = camera
	_render = render
	var open_sea := _material(OPEN_SHADER, 0)
	# The Pacific off Washington: dark slate green, as it scatters back only 2 % of the light.
	open_sea.set_shader_parameter("deep_color", Color(0.065, 0.17, 0.165))
	open_sea.set_shader_parameter("shallow_color", Color(0.21, 0.36, 0.35))
	open_sea.set_shader_parameter("face_lean", 0.16)
	var lake := _material(OPEN_SHADER, -1)
	lake.set_shader_parameter("wind", 0.4)
	lake.set_shader_parameter("surf", 0.0)
	lake.set_shader_parameter("deep_color", Color(0.16, 0.24, 0.24))
	lake.set_shader_parameter("shallow_color", Color(0.31, 0.37, 0.32))
	_lake_material = lake
	var river := _material(RIVER_SHADER, 1)
	river.set_shader_parameter("deep_color", Color(0.20, 0.27, 0.24))
	river.set_shader_parameter("shallow_color", Color(0.33, 0.37, 0.30))
	river.set_shader_parameter("murk", 1.3)

	_river_material = river
	_add_underwater()
	var sea_level: float = render.get_sea_level()
	if not is_nan(sea_level):
		_sea = MeshInstance3D.new()
		_sea.name = "Sea"
		_sea.mesh = _sea_disc()
		_sea.position.y = sea_level
		_sea.material_override = open_sea
		_sea.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(_sea)
	for data: Dictionary in render.get_lake_meshes():
		_waiting.append({"data": data, "material": _lake_with_ports(data["ports"]), "distance": 0.0})
	for data: Dictionary in render.get_river_chunks():
		_waiting.append({"data": data, "material": river,
			"distance": STREAM_DISTANCE if data["is_stream"] else RIVER_DISTANCE})


func pending_work() -> int:
	return _waiting.size()


func _process(_delta: float) -> void:
	for i in mini(UPLOADS_PER_FRAME, _waiting.size()):
		_add_surface(_waiting.pop_back())
	if _render.get_player_lakes_revision() != _player_lakes_revision:
		_rebuild_player_lakes()
	if _render.get_player_rivers_revision() != _player_rivers_revision:
		_rebuild_player_rivers()
	_look_underwater()
	if _sea != null:
		var at := _camera.global_position
		_sea.position.x = snappedf(at.x, SEA_SNAP)
		_sea.position.z = snappedf(at.z, SEA_SNAP)


func _add_underwater() -> void:
	var quad := QuadMesh.new()
	quad.size = Vector2(2.0, 2.0)
	_underwater = MeshInstance3D.new()
	_underwater.name = "Underwater"
	_underwater.mesh = quad
	var material := ShaderMaterial.new()
	material.shader = UNDERWATER_SHADER
	material.render_priority = 10
	material.set_shader_parameter("foam_map", load(Library.FOAM))
	_underwater.material_override = material
	_underwater.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_underwater.extra_cull_margin = 16384.0
	_underwater.visible = false
	add_child(_underwater)


## Draws nothing until the camera is below the water and above its bed. The player's camera stays above
## the water; this is for scripted ones.
func _look_underwater() -> void:
	var at := _camera.global_position
	# The sea may come or go under a camera that stands still; NaN where it does not reach.
	var level: float = _bridge.get_sea_surface(at.x, at.z)
	# The camera rig knows the lakes too, as the higher of water and ground.
	if _camera.has_method("surface_height"):
		level = _camera.surface_height(at.x, at.z)
	var ground: float = _bridge.get_terrain_height(at.x, at.z)
	_underwater.visible = at.y < level and level > ground + 0.01 and at.y > ground
	if _underwater.visible:
		_underwater.global_position = at
		var material: ShaderMaterial = _underwater.material_override
		material.set_shader_parameter("level", level)


func _material(shader: Shader, priority: int) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = shader
	# Lakes first, they hide the sea below them; rivers fade out over both.
	material.render_priority = priority
	material.set_shader_parameter("waves_map", load(Library.WAVES))
	material.set_shader_parameter("foam_map", load(Library.FOAM))
	return material


func _rebuild_player_lakes() -> void:
	_player_lakes_revision = _render.get_player_lakes_revision()
	for instance in _player_lakes:
		instance.queue_free()
	_player_lakes.clear()
	for data: Dictionary in _render.get_player_lakes():
		_player_lakes.append(_add_surface({"data": data, "material": _lake_with_ports(data["ports"]), "distance": 0.0}))


func _rebuild_player_rivers() -> void:
	_player_rivers_revision = _render.get_player_rivers_revision()
	for instance in _player_rivers:
		instance.queue_free()
	_player_rivers.clear()
	for data: Dictionary in _render.get_player_rivers():
		_player_rivers.append(_add_surface({"data": data, "material": _river_material,
			"distance": STREAM_DISTANCE if data["is_stream"] else RIVER_DISTANCE}))


## The lake material, with the currents of the rivers that meet this lake.
## `table` holds x, z and m3/s of each in turn.
func _lake_with_ports(table: PackedFloat32Array) -> ShaderMaterial:
	if table.is_empty():
		return _lake_material
	var ports: Array[Vector4] = []
	for i in range(0, table.size(), 3):
		ports.append(Vector4(table[i], table[i + 1], table[i + 2], 0.0))
	ports.sort_custom(func(a: Vector4, b: Vector4) -> bool: return absf(a.z) > absf(b.z))
	var count := mini(ports.size(), MAX_PORTS)
	ports.resize(MAX_PORTS)
	var material: ShaderMaterial = _lake_material.duplicate()
	material.set_shader_parameter("ports", ports)
	material.set_shader_parameter("port_count", count)
	return material


func _add_surface(item: Dictionary) -> MeshInstance3D:
	var data: Dictionary = item["data"]
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data["arrays"])
	var instance := MeshInstance3D.new()
	instance.mesh = mesh
	instance.position = data["origin"]
	instance.material_override = item["material"]
	instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	instance.visibility_range_end = item["distance"]
	add_child(instance)
	return instance


func _sea_disc() -> ArrayMesh:
	var positions := PackedVector3Array([Vector3.ZERO])
	var indices := PackedInt32Array()
	for ring in SEA_RADII.size():
		for side in SEA_SIDES:
			var angle := TAU * side / SEA_SIDES
			positions.append(Vector3(cos(angle), 0.0, sin(angle)) * SEA_RADII[ring])
			var next := (side + 1) % SEA_SIDES
			var outer := 1 + ring * SEA_SIDES
			if ring == 0:
				indices.append_array([0, outer + side, outer + next])
			else:
				var inner := outer - SEA_SIDES
				indices.append_array([inner + side, outer + side, outer + next, inner + side, outer + next, inner + next])
	var normals := PackedVector3Array()
	normals.resize(positions.size())
	normals.fill(Vector3.UP)
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = positions
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh
