extends MultiMeshInstance3D
## Simple upright figures for citizens, placed from the simulation's buffer.

const FIGURE_HEIGHT := 1.75

var _bridge: Node
var _last_count := -1


func setup(bridge: Node) -> void:
	_bridge = bridge
	var figure := CapsuleMesh.new()
	figure.height = FIGURE_HEIGHT
	figure.radius = 0.28
	figure.radial_segments = 8
	figure.rings = 2
	var cloth := StandardMaterial3D.new()
	cloth.albedo_color = Color(0.28, 0.33, 0.42)
	cloth.roughness = 0.9
	figure.material = cloth
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.mesh = figure
	# The buffer puts instances half a metre above ground; figures are centred on their middle.
	position.y = FIGURE_HEIGHT * 0.5 - 0.5


func _process(_delta: float) -> void:
	var count: int = _bridge.get_civ_count()
	if count == 0 and _last_count <= 0:
		return
	if _bridge.is_paused() and count == _last_count:
		return
	_last_count = count
	var buffer: PackedFloat32Array = _bridge.get_render_buffer()
	multimesh.instance_count = int(buffer.size() / 12.0)
	if not buffer.is_empty():
		multimesh.buffer = buffer
