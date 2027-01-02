extends Node3D
## Draws player-built roads from the chunks the bridge's mesh worker produces.

const SURFACE_SHADER := preload("res://world/roads/road_surface.gdshader")
const ASPHALT := Color(0.285, 0.283, 0.275)

## Mesh part -> shader settings. Parts are named as in the bridge's dictionaries.
const PARTS := {
	"terrain_blend": {"base_color": Color(0.36, 0.33, 0.25), "base_roughness": 1.0, "wear": 0.55},
	"asphalt": {"base_color": ASPHALT, "base_roughness": 0.88, "wear": 0.42},
	"concrete": {"base_color": Color(0.60, 0.59, 0.56), "base_roughness": 0.85, "wear": 0.25, "joint_spacing": 4.5},
	"sidewalk": {"base_color": Color(0.64, 0.63, 0.60), "base_roughness": 0.9, "wear": 0.25, "joint_spacing": 1.5},
	"sidewalk_cap": {"base_color": Color(0.64, 0.63, 0.60), "base_roughness": 0.9, "wear": 0.25},
	"marking": {"base_color": Color(0.86, 0.86, 0.83), "base_roughness": 0.7, "wear": 0.25, "paint": 1.0, "distant_color": ASPHALT, "layer": 1.0},
	"yellow_marking": {"base_color": Color(0.86, 0.64, 0.20), "base_roughness": 0.7, "wear": 0.25, "paint": 1.0, "distant_color": ASPHALT, "layer": 1.0},
}
## Kerbs and paint are too small to cast useful shadows, and the rest lies flat.
const SHADOWS := GeometryInstance3D.SHADOW_CASTING_SETTING_OFF

var _bridge: Node
var _materials := {}
var _chunks := {}
## Revision of the last chunks received; complete once a poll comes back empty.
var _revision_shown := -1
var _revision_done := -1


func setup(bridge: Node, _render: RefCounted, _camera: Camera3D) -> void:
	_bridge = bridge
	var noise_map := surface_noise()
	for part: String in PARTS:
		_materials[part] = surface_material(part, noise_map)


static func surface_noise() -> NoiseTexture2D:
	var noise := FastNoiseLite.new()
	noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
	noise.frequency = 0.02
	noise.fractal_octaves = 5
	var noise_map := NoiseTexture2D.new()
	noise_map.width = 512
	noise_map.height = 512
	noise_map.seamless = true
	noise_map.generate_mipmaps = true
	noise_map.noise = noise
	return noise_map


static func surface_material(part: String, noise_map: Texture2D) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = SURFACE_SHADER
	for key: String in PARTS[part]:
		material.set_shader_parameter(key, PARTS[part][key])
	material.set_shader_parameter("noise_map", noise_map)
	return material


func pending_work() -> int:
	return 0 if _bridge.get_road_geometry_revision() == _revision_done else 1


func _process(_delta: float) -> void:
	# The bridge ignores repeated requests for a revision it already accepted,
	# and hands over at most two chunks per poll.
	_bridge.request_road_mesh_buffer()
	var result: Dictionary = _bridge.poll_road_mesh_buffer()
	if result.is_empty():
		_revision_done = _revision_shown
		return
	var revision: int = result["revision"]
	for chunk: Dictionary in result["chunks"]:
		_show_chunk(Vector2i(chunk["chunk_x"], chunk["chunk_z"]), chunk)
		_bridge.acknowledge_road_mesh_chunk(revision, chunk["chunk_x"], chunk["chunk_z"], chunk["chunk_signature"])
	for chunk: Dictionary in result["removed_chunks"]:
		_drop_chunk(Vector2i(chunk["chunk_x"], chunk["chunk_z"]))
		_bridge.acknowledge_road_mesh_chunk_removed(revision, chunk["chunk_x"], chunk["chunk_z"])
	_revision_shown = revision


func _show_chunk(key: Vector2i, data: Dictionary) -> void:
	var mesh := ArrayMesh.new()
	for part: String in PARTS:
		var positions: PackedVector3Array = data[part + "_positions"]
		if positions.is_empty():
			continue
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = positions
		arrays[Mesh.ARRAY_NORMAL] = data[part + "_normals"]
		arrays[Mesh.ARRAY_TEX_UV] = data[part + "_uvs"]
		arrays[Mesh.ARRAY_INDEX] = data[part + "_indices"]
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		mesh.surface_set_material(mesh.get_surface_count() - 1, _materials[part])
	if mesh.get_surface_count() == 0:
		_drop_chunk(key)
		return
	if not _chunks.has(key):
		var instance := MeshInstance3D.new()
		instance.cast_shadow = SHADOWS
		add_child(instance)
		_chunks[key] = instance
	_chunks[key].mesh = mesh


func _drop_chunk(key: Vector2i) -> void:
	if _chunks.has(key):
		_chunks[key].queue_free()
		_chunks.erase(key)
