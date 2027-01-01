extends Node3D
## Draws the sea, lakes and rivers. The water itself never changes while playing,
## so its meshes are uploaded once, a few per frame.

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

var _camera: Camera3D
var _sea: MeshInstance3D
var _waiting: Array[Dictionary] = []


func setup(_bridge: Node, render: RefCounted, camera: Camera3D) -> void:
	_camera = camera
	var open_sea := _material(OPEN_SHADER, 0)
	var lake := _material(OPEN_SHADER, -1)
	lake.set_shader_parameter("wind", 0.4)
	lake.set_shader_parameter("surf", 0.0)
	lake.set_shader_parameter("deep_color", Color(0.16, 0.24, 0.24))
	lake.set_shader_parameter("shallow_color", Color(0.31, 0.37, 0.32))
	var river := _material(RIVER_SHADER, 1)
	river.set_shader_parameter("deep_color", Color(0.20, 0.27, 0.24))
	river.set_shader_parameter("shallow_color", Color(0.33, 0.37, 0.30))
	river.set_shader_parameter("murk", 1.3)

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
		_waiting.append({"data": data, "material": lake, "distance": 0.0})
	for data: Dictionary in render.get_river_chunks():
		_waiting.append({"data": data, "material": river,
			"distance": STREAM_DISTANCE if data["is_stream"] else RIVER_DISTANCE})


func pending_work() -> int:
	return _waiting.size()


func _process(_delta: float) -> void:
	for i in mini(UPLOADS_PER_FRAME, _waiting.size()):
		_add_surface(_waiting.pop_back())
	if _sea != null:
		var at := _camera.global_position
		_sea.position.x = snappedf(at.x, SEA_SNAP)
		_sea.position.z = snappedf(at.z, SEA_SNAP)


func _material(shader: Shader, priority: int) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = shader
	# Lakes first, they hide the sea below them; rivers fade out over both.
	material.render_priority = priority
	material.set_shader_parameter("waves_map", load(Library.WAVES))
	material.set_shader_parameter("foam_map", load(Library.FOAM))
	return material


func _add_surface(item: Dictionary) -> void:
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
