extends MultiMeshInstance3D
## A grid of arrows around what the camera looks at, spaced to match the zoom.
## The bridge's ArrowGrid looks the cells up; `draw(grid)` turns it into
## MultiMesh buffers with one of the grid's own calls.

const SIDE := 36
## Time for looking up cells in one frame.
const BUDGET_MS := 1.5

var draw: Callable
var _grid := ArrowGrid.new()
## Middle of the grid and, as y, its spacing.
var _at := Vector3.INF
var _busy := false
var _dots := MultiMeshInstance3D.new()
var _city: Node
var _revisions := []
## The weather last drawn.
var _weather := -1
var _wait := 0.0


## Adds or removes the field called `field_name` under the city's world. It
## covers water only, or `everywhere`.
static func show_in(city: Node, field_name: String, on: bool, drawer: Callable, everywhere := false) -> void:
	var field: Node = city.world.get_node_or_null(field_name)
	if on and field == null:
		field = new()
		field.name = field_name
		field.draw = drawer
		field._grid.everywhere = everywhere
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
	if not _busy and _wait <= 0.0:
		_wait = 0.1
		_aim()
	if _busy and _grid.update(_city.bridge, Vector2(_at.x, _at.z), _at.y, SIDE, BUDGET_MS):
		_busy = false
		var found: Dictionary = draw.call(_grid)
		_fill(multimesh, found, "arrows", "arrow_count")
		_fill(_dots.multimesh, found, "dots", "dot_count")


## Starts an update if the camera, the ground or the water has changed.
func _aim() -> void:
	var camera := get_viewport().get_camera_3d()
	if camera == null:
		return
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
	var weather: int = _city.renderers["sky"].weather.revision if _grid.everywhere and _city.renderers.has("sky") else 0
	if at == _at and revisions == _revisions and weather == _weather:
		return
	if revisions != _revisions:
		_grid.clear()
	_at = at
	_revisions = revisions
	_weather = weather
	_busy = true


func _fill(into: MultiMesh, found: Dictionary, buffer: String, count: String) -> void:
	into.visible_instance_count = found.get(count, 0)
	if into.visible_instance_count > 0:
		into.buffer = found[buffer]
