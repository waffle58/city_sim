extends MultiMeshInstance3D
## A grid of arrows around what the camera looks at, spaced to match the zoom.
## `sample(x, z)` returns {} for nothing there, or {direction: Vector2 (zero
## draws a dot), color, y}.

const SIDE := 36

var sample: Callable
## Spots tried per cell and axis, so narrow things such as streams are found.
var probes := 1
var _at := Vector3.INF
var _wait := 0.0


## Adds or removes the field called `field_name` under the city's world.
static func show_in(city: Node, field_name: String, on: bool, sampler: Callable, tries := 1) -> void:
	var field: Node = city.world.get_node_or_null(field_name)
	if on and field == null:
		field = new()
		field.name = field_name
		field.sample = sampler
		field.probes = tries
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


## Flat, pointing along +x, one unit long.
func _arrow() -> ArrayMesh:
	var points := PackedVector3Array()
	for p: Vector2 in [Vector2(-0.5, -0.07), Vector2(0.05, -0.07), Vector2(0.05, 0.07), Vector2(-0.5, -0.07),
			Vector2(0.05, 0.07), Vector2(-0.5, 0.07), Vector2(0.05, -0.25), Vector2(0.5, 0.0), Vector2(0.05, 0.25)]:
		points.append(Vector3(p.x, 0.0, p.y))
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
	if at == _at:
		return
	_at = at
	var count := 0
	for row in SIDE:
		for column in SIDE:
			var x := at.x + (column - SIDE / 2) * spacing
			var z := at.z + (row - SIDE / 2) * spacing
			var found := {}
			for probe in probes * probes:
				var px := x + (probe % probes) * spacing / probes
				var pz := z + (probe / probes) * spacing / probes
				found = sample.call(px, pz)
				if not found.is_empty():
					x = px
					z = pz
					break
			if found.is_empty():
				continue
			var direction: Vector2 = found["direction"]
			var size := spacing * (0.7 if direction != Vector2.ZERO else 0.25)
			var turn := Basis(Vector3.UP, -direction.angle()).scaled(Vector3(size, 1.0, size))
			multimesh.set_instance_transform(count, Transform3D(turn, Vector3(x, found["y"] + 1.0, z)))
			multimesh.set_instance_color(count, found["color"])
			count += 1
	multimesh.visible_instance_count = count
