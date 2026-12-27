extends Node3D

## Temporary editor-only shadow probe. Placed cubes are session-only and are
## intentionally not part of the city save or simulation state.

const CUBE_SIZE := Vector3(2.0, 2.0, 2.0)
const ASPHALT_MATERIAL_PATH := "res://assets/road/materials/asphalt/default/material.tres"
const CONCRETE_MATERIAL_PATH := "res://assets/road/materials/concrete/default/material.tres"

var is_active := false
var material_index := 0
var cube_mesh: BoxMesh
var materials: Array[Material] = []
var preview: MeshInstance3D
var preview_material: StandardMaterial3D
var placed_cubes: Array[MeshInstance3D] = []
var calibration_root: Node3D
var calibration_material: StandardMaterial3D

signal placement_changed(enabled: bool)

func _ready() -> void:
	cube_mesh = BoxMesh.new()
	cube_mesh.size = CUBE_SIZE
	_load_materials()
	_build_preview()
	calibration_material = StandardMaterial3D.new()
	calibration_material.albedo_color = Color(0.62, 0.62, 0.62, 1.0)
	calibration_material.roughness = 0.9

func _load_materials() -> void:
	var asphalt: Material = load(ASPHALT_MATERIAL_PATH)
	var concrete: Material = load(CONCRETE_MATERIAL_PATH)
	var neutral := StandardMaterial3D.new()
	neutral.albedo_color = Color(0.55, 0.55, 0.55, 1.0)
	neutral.roughness = 0.9
	materials = [asphalt if asphalt != null else neutral, concrete if concrete != null else neutral, neutral]
	if asphalt == null:
		push_warning("Shadow test tool could not load the asphalt material.")
	if concrete == null:
		push_warning("Shadow test tool could not load the concrete material.")

func _build_preview() -> void:
	preview_material = StandardMaterial3D.new()
	preview_material.albedo_color = Color(0.2, 0.85, 1.0, 0.38)
	preview_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	preview_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	preview_material.cull_mode = BaseMaterial3D.CULL_DISABLED

	preview = MeshInstance3D.new()
	preview.name = "ShadowProbePlacementPreview"
	preview.mesh = cube_mesh
	preview.material_override = preview_material
	preview.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	preview.visible = false
	add_child(preview)

func set_active(enabled: bool) -> void:
	if is_active == enabled:
		return
	is_active = enabled
	if preview != null:
		preview.visible = false
	placement_changed.emit(enabled)
	if enabled:
		print("Shadow test placement enabled. Left-click to place; Escape to stop.")

func set_material_index(index: int) -> void:
	material_index = clampi(index, 0, materials.size() - 1)

func clear_placed_cubes() -> void:
	for cube in placed_cubes:
		if is_instance_valid(cube):
			cube.queue_free()
	placed_cubes.clear()

func _process(_delta: float) -> void:
	if not is_active or preview == null:
		return
	var viewport := get_viewport()
	if viewport.gui_get_hovered_control() != null:
		preview.visible = false
		return
	var camera := viewport.get_camera_3d()
	if camera == null or not camera.has_method("pick_ground"):
		preview.visible = false
		return
	var hit = camera.pick_ground(viewport.get_mouse_position())
	if hit == null:
		preview.visible = false
		return
	preview.position = Vector3(hit.x, hit.y + CUBE_SIZE.y * 0.5, hit.z)
	preview.visible = true

func _unhandled_input(event: InputEvent) -> void:
	if not is_active:
		return
	if event is InputEventKey and event.pressed and not event.echo and event.keycode == KEY_ESCAPE:
		set_active(false)
		get_viewport().set_input_as_handled()
		return
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		if get_viewport().is_input_handled():
			return
		var camera := get_viewport().get_camera_3d()
		if camera == null or not camera.has_method("pick_ground"):
			return
		var hit = camera.pick_ground(event.position)
		if hit == null:
			return
		_place_cube(hit)
		get_viewport().set_input_as_handled()


## Creates a temporary, repeatable shadow test layout in front of the current camera.
## Uses built-in BoxMesh primitives only: no hand-authored triangles, winding, or
## custom culling changes are involved in this calibration tool.
func build_calibration_rig() -> bool:
	clear_calibration_rig()
	var viewport := get_viewport()
	var camera := viewport.get_camera_3d()
	if camera == null or not camera.has_method("pick_ground"):
		push_warning("Shadow calibration rig requires the active city camera.")
		return false
	var center_screen := viewport.get_visible_rect().size * 0.5
	var ground_hit = camera.pick_ground(center_screen)
	if ground_hit == null:
		push_warning("Shadow calibration rig could not find terrain beneath the viewport center.")
		return false

	var forward := -camera.global_transform.basis.z
	forward.y = 0.0
	if forward.length_squared() < 0.0001:
		push_warning("Shadow calibration rig could not determine a horizontal camera direction.")
		return false
	forward = forward.normalized()
	var right := forward.cross(Vector3.UP).normalized()
	calibration_root = Node3D.new()
	calibration_root.name = "TemporaryShadowCalibrationRig"
	add_child(calibration_root)

	# Engine-authored BoxMesh gives the pad known closed geometry and normals.
	var floor_mesh := BoxMesh.new()
	floor_mesh.size = Vector3(36.0, 0.2, 300.0)
	var floor_instance := MeshInstance3D.new()
	floor_instance.name = "CalibrationGround"
	floor_instance.mesh = floor_mesh
	floor_instance.material_override = calibration_material
	floor_instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	floor_instance.position = ground_hit + forward * 100.0 + Vector3.UP * 4.9
	floor_instance.rotation.y = atan2(-forward.x, -forward.z)
	calibration_root.add_child(floor_instance)

	var stations := [
		{"distance": 5.0, "size": Vector3(1.0, 1.0, 1.0), "height": 1.0, "label": "5 m — small"},
		{"distance": 20.0, "size": Vector3(2.0, 3.0, 2.0), "height": 3.0, "label": "20 m — medium"},
		{"distance": 45.0, "size": Vector3(4.0, 8.0, 4.0), "height": 8.0, "label": "45 m — tall"},
		{"distance": 85.0, "size": Vector3(8.0, 2.0, 8.0), "height": 2.0, "label": "85 m — wide"},
		{"distance": 140.0, "size": Vector3(2.0, 12.0, 2.0), "height": 12.0, "label": "140 m — far"},
	]
	for station in stations:
		var mesh := BoxMesh.new()
		mesh.size = station["size"]
		var caster := MeshInstance3D.new()
		caster.name = "Caster_%03d" % int(station["distance"])
		caster.mesh = mesh
		caster.material_override = calibration_material
		caster.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
		var distance: float = station["distance"]
		var height: float = station["height"]
		caster.position = ground_hit + forward * (distance + 80.0) + right * 5.0
		caster.position.y += 5.0 + height * 0.5
		calibration_root.add_child(caster)
		var label := Label3D.new()
		label.name = "Label_%03d" % int(distance)
		label.text = station["label"]
		label.position = caster.position + Vector3.UP * (height * 0.5 + 1.0)
		label.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		label.no_depth_test = true
		calibration_root.add_child(label)

	print("Built temporary shadow calibration rig in front of the camera. Clear it before normal editing.")
	return true

func clear_calibration_rig() -> void:
	if is_instance_valid(calibration_root):
		calibration_root.queue_free()
	calibration_root = null

func _place_cube(ground_point: Vector3) -> void:
	var cube := MeshInstance3D.new()
	cube.name = "ShadowTestCube"
	cube.mesh = cube_mesh
	cube.material_override = materials[material_index]
	cube.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	cube.position = Vector3(
		ground_point.x,
		ground_point.y + CUBE_SIZE.y * 0.5,
		ground_point.z
	)
	add_child(cube)
	placed_cubes.append(cube)
	print("Placed %s shadow test cube at %s" % [
		["Asphalt", "Concrete", "Neutral grey"][material_index],
		cube.position
	])
