extends MeshInstance3D

## Building aids drawn on the ground: contours, slope, grid, brush footprint and
## an angle guide. Costs nothing while every aid is off.

const SHADER := preload("res://world/overlays/ground_overlay.gdshader")

var _material := ShaderMaterial.new()
var _active := {}
## Height tinted as 0 m on a map without a sea.
const DRY_DATUM := 500.0


func _init() -> void:
	var quad := QuadMesh.new()
	quad.size = Vector2(2.0, 2.0)
	mesh = quad
	_material.shader = SHADER
	# Above water and roads, which are also drawn without writing depth.
	_material.render_priority = 100
	material_override = _material
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	# The quad is placed in clip space, so its world bounds mean nothing.
	custom_aabb = AABB(Vector3.ONE * -1e6, Vector3.ONE * 2e6)
	visible = false


func show_contours(on: bool, step_m: float = 5.0) -> void:
	_material.set_shader_parameter("contour_step", maxf(step_m, 0.1))
	_set_aid("contour_strength", 1.0 if on else 0.0)


func show_topography(on: bool, sea_level: float) -> void:
	_material.set_shader_parameter("base_height",
			sea_level if on and sea_level >= 0.0 else DRY_DATUM)
	_set_aid("topography_strength", 1.0 if on else 0.0)
	_set_aid("topography_lines", 1.0 if on else 0.0)


func show_slope(on: bool) -> void:
	_set_aid("slope_strength", 1.0 if on else 0.0)


func show_grid(on: bool, origin := Vector2.ZERO, angle := 0.0, cell_m := 8.0) -> void:
	_material.set_shader_parameter("grid_origin", origin)
	_material.set_shader_parameter("grid_angle", angle)
	_material.set_shader_parameter("grid_cell", maxf(cell_m, 0.5))
	_set_aid("grid_strength", 1.0 if on else 0.0)


func move_cursor(ground_point: Vector3) -> void:
	_material.set_shader_parameter("cursor_position", ground_point)


## A radius of 0 hides the brush.
func show_brush(radius_m: float, color := Color(0.35, 0.78, 1.0)) -> void:
	_material.set_shader_parameter("accent_color", color)
	_set_aid("brush_radius", maxf(radius_m, 0.0))


## Angle between two directions from `center`. A radius of 0 hides it.
func show_angle(center: Vector3, from: Vector2, to: Vector2, radius_m: float) -> void:
	_material.set_shader_parameter("protractor_center", center)
	_material.set_shader_parameter("protractor_from", from.angle())
	_material.set_shader_parameter("protractor_to", to.angle())
	_set_aid("protractor_radius", maxf(radius_m, 0.0))


func clear() -> void:
	for aid: String in _active.keys():
		_set_aid(aid, 0.0)


func _set_aid(parameter: String, amount: float) -> void:
	_material.set_shader_parameter(parameter, amount)
	if amount > 0.0:
		_active[parameter] = true
	else:
		_active.erase(parameter)
	visible = not _active.is_empty()
