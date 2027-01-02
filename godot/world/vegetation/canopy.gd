extends MultiMeshInstance3D
## Forest beyond the impostors, to the horizon: one skin on the terrain's grid. See canopy.gdshader.

const Library := preload("res://assets/vegetation/library.gd")
const Ground := preload("res://world/terrain/terrain_renderer.gd")
const SHADER := preload("res://world/vegetation/canopy.gdshader")
const SHARED := ["color_far", "color_far_area", "cover_mask", "cover_mask_area", "noise_map", "sea_level"]
## Crowns stand this far above the ground the bridge culls by.
const TALLEST_M := 65.0
const FIRST_M := 520.0
const NO_LIMIT := 1.0e9
## With the camera at rest the skin is looked over this often.
const REFRESH_S := 0.5

var _bridge: Node
var _render: RefCounted
var _camera: Camera3D
## The skin lies below the ground up to this distance.
var _from := 0.0
var _age := INF
var _seen_from := Transform3D()
var _seen_fov := 0.0


func setup(bridge: Node, render: RefCounted, camera: Camera3D) -> void:
	_bridge = bridge
	_render = render
	_camera = camera
	if Ground.shared == null:
		set_process(false)
		return
	# After the terrain, which sets the view that both share.
	process_priority = 102
	var material := ShaderMaterial.new()
	material.shader = SHADER
	# The ground between single trees is painted with the same crowns.
	for key: String in ["canopy_albedo", "canopy_normal"]:
		var picture: Texture = load(Library.CANOPY_ALBEDO if key == "canopy_albedo" else Library.CANOPY_NORMAL)
		material.set_shader_parameter(key, picture)
		Ground.shared.set_shader_parameter(key, picture)
	for key: String in SHARED:
		material.set_shader_parameter(key, Ground.shared.get_shader_parameter(key))
	material_override = material
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.mesh = Ground.grid
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	custom_aabb = AABB(Vector3(-60000, -500, -60000), Vector3(120000, 4000, 120000))


## `far` is where the impostors end.
func set_start(far: float) -> void:
	# Nearer than FIRST_M the ground does not know of felled trees (FELLED_LEVEL in clipmap.rs).
	_from = maxf(FIRST_M, far * 0.2)
	_age = INF
	if material_override != null:
		material_override.set_shader_parameter("rise", Vector3(_from, _from * 2.0, far - 100.0))


func _process(delta: float) -> void:
	# The nodes change with the view; now and then look for edited ground as well.
	_age += delta
	if _age < REFRESH_S and _camera.global_transform == _seen_from and _camera.fov == _seen_fov:
		return
	_age = 0.0
	_seen_from = _camera.global_transform
	_seen_fov = _camera.fov
	var at := _camera.global_position
	var above := maxf(at.y - _bridge.get_terrain_height(at.x, at.z), 0.0)
	var planes := _camera.get_frustum()
	for i in planes.size():
		planes[i].d += TALLEST_M
	var all: PackedFloat32Array = _render.get_terrain_nodes(at, above, planes, NO_LIMIT)
	var nodes := PackedFloat32Array()
	for first in range(0, all.size(), 12):
		if not _is_sunk(all[first + 3], all[first + 11], all[first] * Ground.QUADS, at):
			nodes.append_array(all.slice(first, first + 12))
	var count := nodes.size() / 12
	visible = count > 0
	if count == 0:
		return
	if count > multimesh.instance_count:
		multimesh.instance_count = count + 128
	nodes.resize(multimesh.instance_count * 12)
	multimesh.buffer = nodes
	multimesh.visible_instance_count = count


## Whether all of a node is so near that its skin stays below the ground.
func _is_sunk(x: float, z: float, size: float, at: Vector3) -> bool:
	var away := Vector2(maxf(absf(x - at.x), absf(x + size - at.x)), maxf(absf(z - at.z), absf(z + size - at.z))).length()
	if away >= _from:
		return false
	# Room for slopes of about 45 degrees from the middle to a corner.
	var drop := absf(_bridge.get_terrain_height(x + size * 0.5, z + size * 0.5) - at.y) + size * 0.75
	return Vector2(away, drop).length() < _from
