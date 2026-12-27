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
@onready var bridge: Node = get_node_or_null("../CityBridge")

signal placement_changed(enabled: bool)

func _ready() -> void:
	cube_mesh = BoxMesh.new()
	cube_mesh.size = CUBE_SIZE
	_load_materials()
	_build_preview()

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

func spawn_benchmark_layout() -> void:
	clear_placed_cubes()
	var heights := [2.0, 4.0, 8.0, 12.0, 18.0]
	var x_positions := [-80.0, -40.0, 0.0, 40.0, 80.0]
	var z_positions := [-60.0, 0.0, 60.0]
	for row in z_positions.size():
		for column in x_positions.size():
			var height: float = heights[(column + row * 2) % heights.size()]
			var mesh := BoxMesh.new()
			mesh.size = Vector3(3.0, height, 3.0)
			var caster := MeshInstance3D.new()
			caster.name = "SunFieldBenchmarkCaster_%02d_%02d" % [row, column]
			caster.mesh = mesh
			caster.material_override = materials[2]
			caster.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
			var x: float = x_positions[column]
			var z: float = z_positions[row]
			var ground_y: float = float(bridge.get_terrain_height(x, z)) if bridge != null else 0.0
			caster.position = Vector3(x, ground_y + height * 0.5, z)
			add_child(caster)
			placed_cubes.append(caster)
	# Organic silhouette probes: round and elongated ellipsoids.
	var ellipsoid_specs := [
		[Vector3(-25.0, 0.0, 35.0), Vector3(9.0, 6.0, 5.0)],
		[Vector3(25.0, 0.0, 35.0), Vector3(5.0, 10.0, 5.0)],
		[Vector3(0.0, 0.0, 85.0), Vector3(12.0, 7.0, 8.0)],
		# Overlapping lobes approximate a small irregular canopy.
		[Vector3(48.0, 0.0, 85.0), Vector3(5.5, 5.0, 5.0)],
		[Vector3(54.0, 0.0, 85.0), Vector3(5.0, 4.5, 5.0)],
		[Vector3(51.0, 0.0, 90.0), Vector3(5.0, 5.5, 5.0)]
	]
	for index in ellipsoid_specs.size():
		var spec: Array = ellipsoid_specs[index]
		var radii: Vector3 = spec[1]
		var mesh := SphereMesh.new()
		mesh.radius = 1.0
		mesh.height = 2.0
		var caster := MeshInstance3D.new()
		caster.name = "SunFieldOrganicCaster_%02d" % index
		caster.mesh = mesh
		caster.scale = radii
		caster.material_override = materials[2]
		caster.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
		var x := float(spec[0].x)
		var z := float(spec[0].z)
		var ground_y: float = float(bridge.get_terrain_height(x, z)) if bridge != null else 0.0
		caster.position = Vector3(x, ground_y + radii.y, z)
		add_child(caster)
		placed_cubes.append(caster)
	_sync_sunfield_debug_casters()
	print("Spawned deterministic SunField benchmark layout: %d casters." % placed_cubes.size())

func clear_placed_cubes() -> void:
	for cube in placed_cubes:
		if is_instance_valid(cube):
			cube.queue_free()
	placed_cubes.clear()
	_sync_sunfield_debug_casters()

func _sync_sunfield_debug_casters() -> void:
	if bridge == null or not bridge.has_method("set_sunfield_debug_casters"):
		return
	var records := PackedFloat32Array()
	for cube in placed_cubes:
		if not is_instance_valid(cube) or cube.mesh == null:
			continue
		var bounds: AABB = cube.mesh.get_aabb()
		var center := cube.global_transform * bounds.get_center()
		var half := bounds.size * 0.5
		var scale := cube.global_transform.basis.get_scale().abs()
		var half_x := maxf(half.x * scale.x, 0.1)
		var half_y := maxf(half.y * scale.y, 0.1)
		var half_z := maxf(half.z * scale.z, 0.1)
		var is_ellipsoid := cube.mesh is SphereMesh
		records.append(center.x)
		records.append(center.z)
		records.append(half_x)
		records.append(half_z)
		records.append(center.y + half_y)
		records.append(center.y)
		records.append(1.0 if is_ellipsoid else 0.0)
		records.append(half_y)
	bridge.set_sunfield_debug_casters(records)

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
	_sync_sunfield_debug_casters()
	print("Placed %s shadow test cube at %s" % [
		["Asphalt", "Concrete", "Neutral grey"][material_index],
		cube.position
	])
