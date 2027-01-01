extends Node3D
## A lamp over every road node after dusk. Only the nearest few cast real light,
## without shadows; the rest are glowing heads.

const HEIGHT := 7.0
const LIGHTS := 24
const REACH := 900.0

var _bridge: Node
var _camera: Camera3D
var _heads: MultiMeshInstance3D
var _pool: Array[OmniLight3D] = []
var _lamps := PackedVector3Array()
var _revision := -1
var _sorted_at := Vector3.INF


func setup(bridge: Node, camera: Camera3D) -> void:
	_bridge = bridge
	_camera = camera
	var glow := StandardMaterial3D.new()
	glow.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glow.albedo_color = Color(1.0, 0.78, 0.46) * 3.0
	var head := SphereMesh.new()
	head.radius = 0.35
	head.height = 0.4
	head.radial_segments = 8
	head.rings = 4
	head.material = glow
	var many := MultiMesh.new()
	many.transform_format = MultiMesh.TRANSFORM_3D
	many.mesh = head
	_heads = MultiMeshInstance3D.new()
	_heads.multimesh = many
	_heads.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_heads)
	for index in LIGHTS:
		var light := OmniLight3D.new()
		light.light_color = Color(1.0, 0.72, 0.42)
		light.light_energy = 3.0
		light.omni_range = 22.0
		light.distance_fade_enabled = true
		light.distance_fade_begin = REACH * 0.7
		light.distance_fade_length = REACH * 0.3
		light.visible = false
		add_child(light)
		_pool.append(light)
	visible = false


func set_lit(on: bool) -> void:
	visible = on
	set_process(on)


func _ready() -> void:
	set_process(visible)


func _process(_delta: float) -> void:
	var revision: int = _bridge.get_roads_revision()
	if revision != _revision:
		_revision = revision
		_place_lamps()
		_sorted_at = Vector3.INF
	var at := _camera.global_position
	if at.distance_squared_to(_sorted_at) < 400.0:
		return
	_sorted_at = at
	var order := range(_lamps.size())
	order.sort_custom(func(a: int, b: int) -> bool:
		return at.distance_squared_to(_lamps[a]) < at.distance_squared_to(_lamps[b]))
	for index in LIGHTS:
		_pool[index].visible = index < order.size()
		if _pool[index].visible:
			_pool[index].position = _lamps[order[index]] - Vector3(0.0, 0.5, 0.0)


func _place_lamps() -> void:
	var nodes: PackedFloat32Array = _bridge.get_road_nodes_buffer()
	_lamps.resize(nodes.size() / 3)
	_heads.multimesh.instance_count = _lamps.size()
	for index in _lamps.size():
		var x := nodes[index * 3]
		var z := nodes[index * 3 + 1]
		_lamps[index] = Vector3(x, _bridge.get_terrain_height(x, z) + HEIGHT, z)
		_heads.multimesh.set_instance_transform(index, Transform3D(Basis.IDENTITY, _lamps[index]))
