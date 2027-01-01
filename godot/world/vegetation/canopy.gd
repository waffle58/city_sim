extends MultiMeshInstance3D
## Forest beyond the impostors, to the horizon: one skin on the terrain's grid. See canopy.gdshader.

const Library := preload("res://assets/vegetation/library.gd")
const Ground := preload("res://world/terrain/terrain_renderer.gd")
const SHADER := preload("res://world/vegetation/canopy.gdshader")
const SHARED := ["color_far", "color_far_area", "cover_mask", "cover_mask_area", "noise_map"]
## Crowns stand this far above the ground the bridge culls by.
const TALLEST_M := 65.0
const NO_LIMIT := 1.0e9

var _bridge: Node
var _render: RefCounted
var _camera: Camera3D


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
	material.set_shader_parameter("canopy_albedo", load(Library.CANOPY_ALBEDO))
	material.set_shader_parameter("canopy_normal", load(Library.CANOPY_NORMAL))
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
	if material_override != null:
		material_override.set_shader_parameter("rise", Vector2(far - 500.0, far - 100.0))


func _process(_delta: float) -> void:
	var at := _camera.global_position
	var above := maxf(at.y - _bridge.get_terrain_height(at.x, at.z), 0.0)
	var planes := _camera.get_frustum()
	for i in planes.size():
		planes[i].d += TALLEST_M
	var nodes: PackedFloat32Array = _render.get_terrain_nodes(at, above, planes, NO_LIMIT)
	var count := nodes.size() / 12
	if count > multimesh.instance_count:
		multimesh.instance_count = count + 128
	nodes.resize(multimesh.instance_count * 12)
	multimesh.buffer = nodes
	multimesh.visible_instance_count = count
