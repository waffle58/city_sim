extends MultiMeshInstance3D

@onready var bridge: Node = $"../CityBridge"

func _ready() -> void:
	var save_path: String = ProjectSettings.globalize_path("res://../saves/bridge-test")
	save_path = save_path.simplify_path()

	bridge.init_world(save_path)

	var buf: PackedFloat32Array = bridge.get_render_buffer()
	var count: int = buf.size() / 12

	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.instance_count = count
	multimesh.visible_instance_count = count
	multimesh.buffer = buf

	print("cubes ready: %d civs" % count)

func _input(event: InputEvent) -> void:
	if event.is_action_pressed("ui_accept"):
		bridge.set_paused(not bridge.is_paused())
	elif event is InputEventKey and event.pressed:
		if event.keycode == KEY_EQUAL:
			bridge.set_speed(bridge.get_speed() * 2.0)
		elif event.keycode == KEY_MINUS:
			bridge.set_speed(bridge.get_speed() / 2.0)

func _process(delta: float) -> void:
	if bridge == null:
		return
	if bridge.tick(delta):
		multimesh.buffer = bridge.get_render_buffer()
	bridge.tick(delta)
	var buf: PackedFloat32Array = bridge.get_render_buffer()
	var count: int = int(buf.size() / 12.0)
	if count != multimesh.instance_count:
		multimesh.instance_count = count
		multimesh.visible_instance_count = count
	multimesh.buffer = buf
