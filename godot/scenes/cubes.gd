extends MultiMeshInstance3D

const Session := preload("res://session.gd")

## Used when main.tscn is run directly, without the menu.
@export var save_path := "res://../saves/bridge-test"

@onready var bridge: Node = get_node_or_null("../CityBridge")
@onready var site_meshes: MultiMeshInstance3D = get_node_or_null("../SiteMeshes")

var _last_civ_count: int = -1
var _inspected_civ: int = -1
var _route_mi: MeshInstance3D
var _route_material: StandardMaterial3D

func _ready() -> void:
	if bridge == null:
		push_error("CityBridge not found")
		return
	var chosen: String = Session.save_path
	bridge.init_world(chosen if chosen != "" else ProjectSettings.globalize_path(save_path))
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	_sync_civs()
	print("cubes ready: %d civs" % multimesh.instance_count)
	if site_meshes != null:
		_build_sites()

	_route_mi = MeshInstance3D.new()
	add_child(_route_mi)
	_route_material = StandardMaterial3D.new()
	_route_material.albedo_color = Color(1.0, 1.0, 0.0)
	_route_material.emission_enabled = true
	_route_material.emission = Color(1.0, 1.0, 0.0)
	_route_material.emission_energy_multiplier = 8.0
	_route_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_route_material.no_depth_test = true

func _build_sites() -> void:
	var buf: PackedFloat32Array = bridge.get_sites_buffer()
	var count: int = bridge.get_site_count()
	var mm := site_meshes.multimesh
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.instance_count = count
	mm.visible_instance_count = count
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

func _process(delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/scenes_cubes._process")
	_process_profiled(delta)
	PerformanceMonitor.end_scope("Godot/scenes_cubes._process", profile_started)

func _process_profiled(delta: float) -> void:
	if bridge == null: return
	var ticked: bool = bridge.tick(delta)
	var count: int = bridge.get_civ_count()
	if ticked or count != _last_civ_count:
		_last_civ_count = count
		_sync_civs()
		_refresh_route_overlay()

func _unhandled_input(event: InputEvent) -> void:
	if bridge == null: return
	if event.is_action_pressed("ui_accept"):
		bridge.set_paused(not bridge.is_paused())
		print("paused: ", bridge.is_paused())
		return
	if event is InputEventKey and event.pressed:
		if event.keycode == KEY_EQUAL:
			bridge.set_speed(bridge.get_speed() * 2.0)
			print("speed: ", bridge.get_speed())
		elif event.keycode == KEY_MINUS:
			bridge.set_speed(bridge.get_speed() / 2.0)
			print("speed: ", bridge.get_speed())
		elif event.keycode == KEY_ESCAPE:
			_deselect_civ()
	elif event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		_try_pick_civ(event.position)

func _try_pick_civ(screen_pos: Vector2) -> void:
	if get_viewport().is_input_handled(): return
	var cam := get_viewport().get_camera_3d()
	if cam == null: return
	var hit = cam.pick_ground(screen_pos)
	if hit == null: return
	var civ_id: int = bridge.pick_civ_at(hit.x, hit.z, 5.0)
	if civ_id < 0:
		_deselect_civ()
		return
	var info: Dictionary = bridge.inspect_civ(civ_id)
	var hud := get_node_or_null("../Hud")
	if hud != null:
		hud.show_inspect(info)
	_inspected_civ = civ_id
	_refresh_route_overlay()
	print("selected civ: %09d" % civ_id)

func _deselect_civ() -> void:
	_inspected_civ = -1
	var hud := get_node_or_null("../Hud")
	if hud != null:
		hud.hide_inspect()
	if _route_mi != null:
		_route_mi.mesh = null

func _refresh_route_overlay() -> void:
	if _inspected_civ < 0 or _route_mi == null:
		return
	var verts: PackedVector3Array = bridge.get_civ_route_buffer(_inspected_civ)
	if verts.is_empty():
		_route_mi.mesh = null
		return
	var im := ImmediateMesh.new()
	im.surface_begin(Mesh.PRIMITIVE_LINE_STRIP, _route_material)
	for v in verts:
		im.surface_add_vertex(v)
	im.surface_end()
	_route_mi.mesh = im
