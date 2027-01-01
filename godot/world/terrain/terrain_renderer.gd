extends Node3D
## Draws the ground: a grid of nodes picked by the bridge, raised in the vertex shader by
## height windows that worker threads fill. See "Terrain" in docs/ARCHITECTURE.md.

const Library := preload("res://assets/terrain/library.gd")
const GROUND_SHADER := preload("res://world/terrain/terrain.gdshader")
const SHADOW_SHADER := preload("res://world/terrain/terrain_shadow.gdshader")
const LEVELS := 9
const SIDE := 512
const QUADS := 32
## Distance at which level 0 has faded out; each level doubles it.
const RANGE := 256.0
const NO_LIMIT := 1.0e9
## Height range a shadow caster may have around the camera's ground.
const CASTER_DEPTH := 500.0

## The ground's material while a world is open; the meadow reads its pictures from it.
static var shared: ShaderMaterial
## The grid mesh, for the forest canopy that lies over it.
static var grid: ArrayMesh

var _bridge: Node
var _render: RefCounted
var _camera: Camera3D
var _height: Texture2DArray
var _normal: Texture2DArray
var _control: Texture2DArray
## Corner of each loaded window, INF while it has none.
var _origins: Array[Vector2] = []
var _ground: MultiMeshInstance3D
var _casters: MultiMeshInstance3D


func setup(bridge: Node, render: RefCounted, camera: Camera3D) -> void:
	_bridge = bridge
	_render = render
	_camera = camera
	# Everyone else may move the camera first.
	process_priority = 100
	_origins.resize(LEVELS)
	_origins.fill(Vector2.INF)
	_height = _window_texture(Image.FORMAT_RF)
	_normal = _window_texture(Image.FORMAT_RGH)
	_control = _window_texture(Image.FORMAT_RGBA8)
	RenderingServer.global_shader_parameter_set("terrain_height_map", _height.get_rid())
	RenderingServer.global_shader_parameter_set("terrain_normal_map", _normal.get_rid())
	RenderingServer.global_shader_parameter_set("terrain_control_map", _control.get_rid())
	var mesh := _grid_mesh()
	grid = mesh
	shared = _ground_material()
	_ground = _add_grid(mesh, shared)
	_ground.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_ground.custom_aabb = AABB(Vector3(-60000, -500, -60000), Vector3(120000, 4000, 120000))
	var shadow := ShaderMaterial.new()
	shadow.shader = SHADOW_SHADER
	_casters = _add_grid(mesh, shadow)
	_casters.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY
	_process(0.0)


func pending_work() -> int:
	return _render.pending_clipmap()


func _exit_tree() -> void:
	shared = null
	grid = null
	for map: String in ["terrain_height_map", "terrain_normal_map", "terrain_control_map"]:
		RenderingServer.global_shader_parameter_set(map, RID())


func _process(_delta: float) -> void:
	var at := _camera.global_position
	var ground: float = _bridge.get_terrain_height(at.x, at.z)
	var above := maxf(at.y - ground, 0.0)
	# Keep one finer level than is drawn, ready for a descent.
	var finest := clampi(floori(log(maxf(above / (RANGE * 0.5), 1.0)) / log(2.0)), 0, LEVELS - 1)
	_render.request_clipmap(at, maxi(finest - 1, 0))
	_receive_window()

	RenderingServer.global_shader_parameter_set("terrain_view",
		Vector4(at.x, at.z, above, _first_level(Vector2(at.x, at.z), finest)))
	_show(_ground, _render.get_terrain_nodes(at, above, _camera.get_frustum(), NO_LIMIT))
	var reach := Quality.shadow_distance
	_casters.visible = reach > 0.0 and above < reach
	if _casters.visible:
		_show(_casters, _render.get_terrain_nodes(at, above, [] as Array[Plane], reach))
		# The shadow map's depth spans this box, so it stays as small as it can be.
		var wide := reach * 1.5
		_casters.custom_aabb = AABB(Vector3(at.x - wide, ground - CASTER_DEPTH, at.z - wide),
			Vector3(wide * 2.0, CASTER_DEPTH * 2.0, wide * 2.0))


## At most one a frame, about 3 MB.
func _receive_window() -> void:
	var window: Dictionary = _render.poll_clipmap()
	if window.is_empty():
		return
	var level: int = window["level"]
	_height.update_layer(Image.create_from_data(SIDE, SIDE, false, Image.FORMAT_RF, window["height"]), level)
	_normal.update_layer(Image.create_from_data(SIDE, SIDE, false, Image.FORMAT_RGH, window["normal"]), level)
	_control.update_layer(Image.create_from_data(SIDE, SIDE, false, Image.FORMAT_RGBA8, window["control"]), level)
	_origins[level] = window["origin"]


## The finest level from which on every window covers the part it is drawn for.
func _first_level(at: Vector2, finest: int) -> int:
	# The coarsest window spans three times the world, so it always fits.
	for level in range(LEVELS - 2, finest - 1, -1):
		var cell := 2.0 * (1 << level)
		var reach := RANGE * (1 << level) + cell
		var far := (SIDE - 1) * cell - reach
		var inside := at - _origins[level]
		if not (inside.x >= reach and inside.y >= reach and inside.x <= far and inside.y <= far):
			return level + 1
	return finest


func _show(grid: MultiMeshInstance3D, transforms: PackedFloat32Array) -> void:
	var multimesh := grid.multimesh
	var count := transforms.size() / 12
	if count > multimesh.instance_count:
		multimesh.instance_count = count + 128
	transforms.resize(multimesh.instance_count * 12)
	multimesh.buffer = transforms
	multimesh.visible_instance_count = count


func _add_grid(mesh: Mesh, material: Material) -> MultiMeshInstance3D:
	var grid := MultiMeshInstance3D.new()
	grid.multimesh = MultiMesh.new()
	grid.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	grid.multimesh.mesh = mesh
	grid.multimesh.instance_count = 512
	grid.material_override = material
	add_child(grid)
	return grid


func _window_texture(format: Image.Format) -> Texture2DArray:
	var images: Array[Image] = []
	for level in LEVELS:
		images.append(Image.create_empty(SIDE, SIDE, false, format))
	var texture := Texture2DArray.new()
	texture.create_from_images(images)
	return texture


## Unit quads with one diagonal direction, so the halved grid is the coarser one exactly.
func _grid_mesh() -> ArrayMesh:
	var vertices := PackedVector3Array()
	var quads := PackedVector2Array()
	var indices := PackedInt32Array()
	for z in QUADS + 1:
		for x in QUADS + 1:
			vertices.append(Vector3(x, 0, z))
			quads.append(Vector2(x, z))
	for z in QUADS:
		for x in QUADS:
			var a := z * (QUADS + 1) + x
			var c := a + QUADS + 1
			indices.append_array([a, a + 1, c + 1, a, c + 1, c])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_TEX_UV] = quads
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


func _ground_material() -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = GROUND_SHADER
	material.set_shader_parameter("ground_surface", load(Library.SURFACE))
	material.set_shader_parameter("ground_detail", load(Library.DETAIL))
	var layers := PackedVector4Array()
	for layer: Dictionary in Library.LAYERS:
		var mean: Color = layer["mean_linear"]
		layers.append(Vector4(mean.r, mean.g, mean.b, layer["tile_m"]))
	material.set_shader_parameter("layers", layers)
	_set_raster(material, "COLR", "color_near", Color(0.27, 0.31, 0.25), false)
	_set_raster(material, "COL1", "color_far", Color(0.27, 0.31, 0.25), true)
	_set_raster(material, "MASK", "cover_mask", Color(0, 0, 0, 0), false)
	# Everything lit by the sun asks whether it stands in a wood, see canopy_light.gdshaderinc.
	var mask: Texture2D = material.get_shader_parameter("cover_mask")
	var mask_area: Vector3 = material.get_shader_parameter("cover_mask_area")
	RenderingServer.global_shader_parameter_set("forest_cover", mask.get_rid())
	RenderingServer.global_shader_parameter_set("forest_area", Vector4(mask_area.x, mask_area.y, mask_area.z, 0.0))
	var sea: float = _render.get_sea_level()
	if not is_nan(sea):
		material.set_shader_parameter("sea_level", sea)
	var noise := FastNoiseLite.new()
	noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
	noise.frequency = 0.012
	noise.fractal_octaves = 5
	var picture := noise.get_seamless_image(512, 512)
	picture.generate_mipmaps()
	material.set_shader_parameter("noise_map", ImageTexture.create_from_image(picture))
	return material


## Maps without the picture get one plain colour.
func _set_raster(material: ShaderMaterial, tag: String, parameter: String, plain: Color, compress: bool) -> void:
	var raster: Dictionary = _render.get_raster(tag)
	var picture: Image
	var area := Vector3(0, 0, 1.0e-5)
	if raster.is_empty():
		picture = Image.create_empty(4, 4, false, Image.FORMAT_RGBA8)
		picture.fill(plain)
	else:
		var side: int = raster["side"]
		var spacing: float = raster["spacing"]
		var origin: Vector2 = raster["origin"]
		picture = Image.create_from_data(side, side, false,
			Image.FORMAT_RGBA8 if tag == "MASK" else Image.FORMAT_RGB8, raster["data"])
		picture.generate_mipmaps()
		if compress:
			picture.compress(Image.COMPRESS_S3TC, Image.COMPRESS_SOURCE_GENERIC)
		area = Vector3(origin.x - spacing * 0.5, origin.y - spacing * 0.5, 1.0 / (side * spacing))
	material.set_shader_parameter(parameter, ImageTexture.create_from_image(picture))
	material.set_shader_parameter(parameter + "_area", area)
