extends MultiMeshInstance3D

## Relative to the Godot project folder (city_sim/godot).
@export var save_path := "res://../saves/bridge-test"

@onready var bridge: Node = get_node_or_null("../CityBridge")
@onready var site_meshes: MultiMeshInstance3D = get_node_or_null("../SiteMeshes")

func _ready() -> void:
	if bridge == null:
		push_error("CityBridge not found")
		return

	bridge.init_world(ProjectSettings.globalize_path(save_path))

	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	_sync_civs()
	print("cubes ready: %d civs" % multimesh.instance_count)

	if site_meshes != null:
		_build_sites()

func _build_sites() -> void:
	var buf: PackedFloat32Array = bridge.get_sites_buffer()
	var count: int = bridge.get_site_count()
	var mm := site_meshes.multimesh
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.instance_count = count
	mm.visible_instance_count = count
	# Strip the per-site kind float, keep only the 12-float transforms.
	var transforms := PackedFloat32Array()
	transforms.resize(count * 12)
	for i in count:
		for j in 12:
			transforms[i * 12 + j] = buf[i * 13 + j]
	mm.buffer = transforms
	print("sites ready: %d" % count)

func _sync_civs() -> void:
	var buf: PackedFloat32Array = bridge.get_render_buffer()
	var count := int(buf.size() / 12.0)
	if count != multimesh.instance_count:
		multimesh.instance_count = count
		multimesh.visible_instance_count = count
	multimesh.buffer = buf

var _last_civ_count: int = -1

func _process(delta: float) -> void:
	if bridge == null:
		return
	var ticked: bool = bridge.tick(delta)
	var count: int = bridge.get_civ_count()
	if ticked or count != _last_civ_count:
		_last_civ_count = count
		_sync_civs()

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
