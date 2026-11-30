extends MultiMeshInstance3D

@onready var bridge: Node = get_node_or_null("../CityBridge")
@onready var node_meshes: MultiMeshInstance3D = get_node_or_null("../NodeMeshes")

var last_pause := false
var last_speed := 1.0

func _ready() -> void:
	if bridge == null:
		push_error("CityBridge not found")
		return

	bridge.init_world("C:/Projects/city_sim/saves/bridge-test")

	# Citizens MultiMesh (this node)
	var civ_buf: PackedFloat32Array = bridge.get_render_buffer()
	var civ_count: int = int(civ_buf.size() / 12.0)
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.instance_count = civ_count
	multimesh.visible_instance_count = civ_count
	multimesh.buffer = civ_buf
	print("cubes ready: %d civs" % civ_count)

	# Nodes MultiMesh (sibling)
	if node_meshes != null:
		var node_buf: PackedFloat32Array = bridge.get_nodes_buffer()
		var node_count: int = int(node_buf.size() / 13.0)
		node_meshes.multimesh.transform_format = MultiMesh.TRANSFORM_3D
		node_meshes.multimesh.instance_count = node_count
		node_meshes.multimesh.visible_instance_count = node_count
		# Strip per-node kind float, keep only the 12-float transforms
		var node_transforms := PackedFloat32Array()
		node_transforms.resize(node_count * 12)
		for i in node_count:
			for j in 12:
				node_transforms[i * 12 + j] = node_buf[i * 13 + j]
		node_meshes.multimesh.buffer = node_transforms
		print("nodes ready: %d" % node_count)

func _process(delta: float) -> void:
	if bridge == null:
		return
	if bridge.tick(delta):
		multimesh.buffer = bridge.get_render_buffer()

func _input(event: InputEvent) -> void:
	if bridge == null:
		return
	if event.is_action_pressed("ui_accept"):
		bridge.set_paused(not bridge.is_paused())
		print("paused: ", bridge.is_paused())
	elif event is InputEventKey and event.pressed:
		if event.keycode == KEY_EQUAL:
			bridge.set_speed(bridge.get_speed() * 2.0)
			print("speed: ", bridge.get_speed())
		elif event.keycode == KEY_MINUS:
			bridge.set_speed(bridge.get_speed() / 2.0)
			print("speed: ", bridge.get_speed())
