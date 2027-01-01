extends MultiMeshInstance3D
## A grid of arrows around what the camera looks at, spaced to match the zoom.
## `sample(x, z)` returns {} for nothing there, or {direction: Vector2 (zero
## draws a dot), color, y}.

const SIDE := 36

var sample: Callable
## Spots tried per cell and axis, so narrow things such as streams are found.
var probes := 1
var _at := Vector3.INF
var _dots := MultiMeshInstance3D.new()
var _city: Node
var _revisions := []
var _wait := 0.0


## Adds or removes the field called `field_name` under the city's world.
static func show_in(city: Node, field_name: String, on: bool, sampler: Callable, tries := 1) -> void:
	var field: Node = city.world.get_node_or_null(field_name)
	if on and field == null:
		field = new()
		field.name = field_name
		field.sample = sampler
		field.probes = tries
		field._city = city
		city.world.add_child(field)
	elif not on and field != null:
		city.world.remove_child(field)
		field.queue_free()


func _init() -> void:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.vertex_color_use_as_albedo = true
	material.vertex_color_is_srgb = true
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	material.no_depth_test = true
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.render_priority = 110
	material_override = material
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_colors = true
	multimesh.mesh = _arrow()
	multimesh.instance_count = SIDE * SIDE
	multimesh.visible_instance_count = 0
	_dots.material_override = material
	_dots.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_dots.multimesh = multimesh.duplicate()
	_dots.multimesh.mesh = _dot()
	_dots.multimesh.instance_count = SIDE * SIDE
	_dots.multimesh.visible_instance_count = 0
	add_child(_dots)


## Flat disc, one unit across.
func _dot() -> ArrayMesh:
	var points := PackedVector3Array()
	for i in 12:
		for p: Vector2 in [Vector2.ZERO, Vector2.from_angle(TAU * i / 12.0) * 0.5, Vector2.from_angle(TAU * (i + 1) / 12.0) * 0.5]:
			points.append(Vector3(p.x, 0.0, p.y))
	return _mesh(points)


## Flat, pointing along +x, one unit long.
func _arrow() -> ArrayMesh:
	var points := PackedVector3Array()
	for p: Vector2 in [Vector2(-0.5, -0.07), Vector2(0.05, -0.07), Vector2(0.05, 0.07), Vector2(-0.5, -0.07),
			Vector2(0.05, 0.07), Vector2(-0.5, 0.07), Vector2(0.05, -0.25), Vector2(0.5, 0.0), Vector2(0.05, 0.25)]:
		points.append(Vector3(p.x, 0.0, p.y))
	return _mesh(points)


func _mesh(points: PackedVector3Array) -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


func _process(delta: float) -> void:
	_wait -= delta
	var camera := get_viewport().get_camera_3d()
	if _wait > 0.0 or camera == null:
		return
	_wait = 0.25
	var from := camera.global_position
	var ahead := -camera.global_basis.z
	var reach := from.y - 500.0
	var target := from + ahead * clampf(reach / maxf(-ahead.y, 0.2), 20.0, 8000.0)
	var distance := from.distance_to(target)
	var spacing := pow(2.0, roundf(log(maxf(distance / 16.0, 4.0)) / log(2.0)))
	var at := Vector3(snappedf(target.x, spacing), spacing, snappedf(target.z, spacing))
	# Sculpting and lakes change the water under an unmoved camera.
	var revisions := [_city.bridge.get_terrain_revision(), 0]
	if _city.render != null and _city.render.has_method("get_player_lakes_revision"):
		revisions[1] = _city.render.get_player_lakes_revision()
	if at == _at and revisions == _revisions:
		return
	_at = at
	_revisions = revisions
	var count := 0
	var dots := 0
	for row in SIDE:
		for column in SIDE:
			var x := at.x + (column - SIDE / 2) * spacing
			var z := at.z + (row - SIDE / 2) * spacing
			var found := _wet(x, z)
			# Off centre only for water too narrow to reach a neighbouring cell,
			# so that shores keep an even grid.
			if found.is_empty() and probes > 1 and _wet(x - spacing, z).is_empty() and _wet(x + spacing, z).is_empty() \
					and _wet(x, z - spacing).is_empty() and _wet(x, z + spacing).is_empty():
				for probe in probes * probes:
					var px := x + ((probe % probes + 0.5) / probes - 0.5) * spacing
					var pz := z + ((probe / probes + 0.5) / probes - 0.5) * spacing
					found = _wet(px, pz)
					if not found.is_empty():
						x = px
						z = pz
						break
			if found.is_empty():
				continue
			var direction: Vector2 = found["direction"]
			var still := direction == Vector2.ZERO
			var size := spacing * (0.18 if still else 0.7)
			var turn := Basis(Vector3.UP, -direction.angle()).scaled(Vector3(size, 1.0, size))
			var into := _dots.multimesh if still else multimesh
			var index := dots if still else count
			into.set_instance_transform(index, Transform3D(turn, Vector3(x, found["y"] + 1.0, z)))
			into.set_instance_color(index, found["color"])
			if still:
				dots += 1
			else:
				count += 1
	multimesh.visible_instance_count = count
	_dots.multimesh.visible_instance_count = dots


## The sample at a spot, leaving out the barely wet edge that looks like land.
func _wet(x: float, z: float) -> Dictionary:
	var found: Dictionary = sample.call(x, z)
	if found.is_empty() or found["y"] - _city.bridge.get_terrain_height(x, z) < 0.15:
		return {}
	return found
