extends RefCounted
## Where woods stand around the camera, counted from the trees that are drawn, so it
## follows felling, planting, roads and building. Read by in_wood() in canopy_light.gdshaderinc.
## The picture repeats over the world: nothing moves in it when the camera travels.

const CHUNK_M := 256.0
## Pixels of 8 m, as WorldRender.poll_trees() gives them, and chunks along a side.
const CHUNK_PX := 32
const CHUNKS := 8
const SIDE_M := CHUNK_M * CHUNKS

var _picture := Image.create_empty(CHUNK_PX * CHUNKS, CHUNK_PX * CHUNKS, false, Image.FORMAT_RG8)
var _texture: ImageTexture
var _centre := Vector2i.MAX
var _changed := true


func _init() -> void:
	_texture = ImageTexture.create_from_image(_with_mipmaps())
	RenderingServer.global_shader_parameter_set("forest_cover", _texture.get_rid())


func clear() -> void:
	RenderingServer.global_shader_parameter_set("forest_cover", RID())


## Follows the camera. `chunks`: every loaded chunk, each with its "wood".
func follow(at: Vector3, chunks: Dictionary) -> void:
	var centre := Vector2i((Vector2(at.x, at.z) / CHUNK_M).round())
	if centre == _centre:
		return
	var before := _window()
	_centre = centre
	var now := _window()
	for z in range(now.position.y, now.end.y):
		for x in range(now.position.x, now.end.x):
			var chunk := Vector2i(x, z)
			if not before.has_point(chunk):
				put(chunk, chunks[chunk]["wood"] if chunks.has(chunk) else PackedByteArray())
	# Rim of the picture in world metres, for the fade towards it.
	RenderingServer.global_shader_parameter_set("forest_area",
		Vector4(centre.x * CHUNK_M, centre.y * CHUNK_M, 1.0 / SIDE_M, SIDE_M * 0.5))


func put(chunk: Vector2i, wood: PackedByteArray) -> void:
	if not _window().has_point(chunk):
		return
	var place := Vector2i(posmod(chunk.x, CHUNKS), posmod(chunk.y, CHUNKS)) * CHUNK_PX
	var square := Rect2i(Vector2i.ZERO, Vector2i(CHUNK_PX, CHUNK_PX))
	if wood.is_empty():
		_picture.fill_rect(Rect2i(place, square.size), Color.BLACK)
	else:
		_picture.blit_rect(Image.create_from_data(CHUNK_PX, CHUNK_PX, false, Image.FORMAT_RG8, wood), square, place)
	_changed = true


## Once a frame.
func upload() -> void:
	if _changed:
		_changed = false
		_texture.update(_with_mipmaps())


## Crown area over ground area around a spot, as the shaders see it.
func cover_at(at: Vector2) -> float:
	var small := _with_mipmaps()
	small.resize(CHUNK_PX * CHUNKS / 4, CHUNK_PX * CHUNKS / 4, Image.INTERPOLATE_BILINEAR)
	var pixel := Vector2i((at / SIDE_M * small.get_width()).floor())
	return small.get_pixel(posmod(pixel.x, small.get_width()), posmod(pixel.y, small.get_height())).r * 8.0


func _window() -> Rect2i:
	if _centre == Vector2i.MAX:
		return Rect2i()
	return Rect2i(_centre - Vector2i(CHUNKS, CHUNKS) / 2, Vector2i(CHUNKS, CHUNKS))


func _with_mipmaps() -> Image:
	var copy: Image = _picture.duplicate()
	copy.generate_mipmaps()
	return copy
