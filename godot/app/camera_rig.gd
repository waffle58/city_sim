extends Camera3D
## Cities-style camera: orbits a focus point on the ground, zooms towards the
## cursor and tilts from a near-level street view to a map view as it climbs.

const MIN_DISTANCE := 20.0
const MAX_DISTANCE := 12400.0
const MIN_PITCH := 4.0
const MAX_PITCH := 89.0
## Camera height kept above terrain and water.
const CLEARANCE := 3.0
const ZOOM_STEP := 0.84
const ROTATE_SPEED := 1.6
const DRAG_RADIANS_PER_PIXEL := 0.0045
const DRAG_THRESHOLD := 6.0
const EDGE_PIXELS := 6.0
const LAKE_CELL := 1000.0
## Higher settles faster; the exponential form makes it frame-rate independent.
const SMOOTHING := 11.0

## Off while something else (the benchmark) drives the camera.
var controlled := true
## The focus stays inside this rectangle (x, z).
var bounds := Rect2(-20000, -20000, 40000, 40000)

var focus := Vector3.ZERO
var distance := 900.0
var yaw := 0.0
var pitch_offset := 0.0

## Off while a tool uses Page Up and Page Down itself.
var tilt_keys := true

var _bridge: Node
var _sea_level := -INF
## Square of LAKE_CELL metres -> lakes touching it, so a height query checks only a few.
var _lakes := {}

var _target_focus := Vector2.ZERO
var _target_distance := 900.0
var _target_yaw := 0.0
var _target_pitch_offset := 0.0

var _zoom_anchor := Vector3.ZERO
var _zoom_screen := Vector2.ZERO
var _zoom_anchored := false

var _drag_button := MOUSE_BUTTON_NONE
var _drag_start := Vector2.ZERO
var _orbiting := false
var _mouse := Vector2(-1, -1)
var _mouse_inside := false


func setup(bridge: Node, render: RefCounted) -> void:
	_bridge = bridge
	var extent: Vector4 = bridge.get_terrain_extent()
	bounds = Rect2(extent.x, extent.y, extent.z - extent.x, extent.w - extent.y)
	if render != null:
		_sea_level = render.get_sea_level()
		for lake: Dictionary in render.get_lake_meshes():
			_add_lake(lake)
	else:
		_sea_level = bridge.get_terrain_water_level()
	if not is_finite(_sea_level):
		_sea_level = -INF


func _add_lake(lake: Dictionary) -> void:
	var box: AABB = lake["aabb"]
	box.position += lake.get("origin", Vector3.ZERO)
	var shore := Rect2(box.position.x, box.position.z, box.size.x, box.size.z)
	var entry := {"shore": shore, "surface_y": lake["surface_y"]}
	for x in range(floori(shore.position.x / LAKE_CELL), floori(shore.end.x / LAKE_CELL) + 1):
		for z in range(floori(shore.position.y / LAKE_CELL), floori(shore.end.y / LAKE_CELL) + 1):
			_lakes.get_or_add(Vector2i(x, z), []).append(entry)


## Ground or water surface, whichever is higher. A spot inside a lake's bounds
## and below its surface is taken as water.
func surface_height(x: float, z: float) -> float:
	# A spot that is not a number once crashed the game: docs/CRASH_2027-01-01.md.
	if _bridge == null or not (is_finite(x) and is_finite(z)):
		return 0.0
	var height: float = _bridge.get_terrain_height(x, z)
	if height < _sea_level and not is_nan(_bridge.get_sea_surface(x, z)):
		height = _sea_level
	for lake: Dictionary in _lakes.get(Vector2i(floori(x / LAKE_CELL), floori(z / LAKE_CELL)), []):
		if lake["shore"].has_point(Vector2(x, z)):
			height = maxf(height, lake["surface_y"])
	var made: float = _bridge.get_lake_surface(x, z)
	return height if is_nan(made) else maxf(height, made)


## Move at once, without smoothing.
func jump_to(point: Vector2, to_distance: float, to_yaw := 0.0) -> void:
	if not (point.is_finite() and is_finite(to_distance) and is_finite(to_yaw)):
		push_warning("camera: ignored a jump to %s" % point)
		return
	_target_focus = point
	_target_distance = clampf(to_distance, MIN_DISTANCE, MAX_DISTANCE)
	_target_yaw = to_yaw
	_target_pitch_offset = 0.0
	_zoom_anchored = false
	focus = Vector3(point.x, surface_height(point.x, point.y), point.y)
	distance = _target_distance
	yaw = to_yaw
	pitch_offset = 0.0
	_place()


## World point under a screen position on the terrain, or null.
func pick_ground(screen: Vector2) -> Variant:
	if _bridge == null:
		return null
	var origin := project_ray_origin(screen)
	var direction := project_ray_normal(screen)
	var hit: Dictionary = _bridge.raycast_terrain(
		origin.x, origin.y, origin.z, direction.x, direction.y, direction.z, 100000.0)
	return null if hit.is_empty() else Vector3(hit["x"], hit["y"], hit["z"])


## Pitch in degrees that a zoom distance settles at before the player tilts it.
static func resting_pitch(at_distance: float) -> float:
	var t := inverse_lerp(log(MIN_DISTANCE), log(MAX_DISTANCE), log(at_distance))
	return lerpf(22.0, 78.0, smoothstep(0.0, 1.0, t))


func _process(delta: float) -> void:
	if not controlled or _bridge == null:
		return
	_read_held_keys(delta)
	var blend := 1.0 - exp(-SMOOTHING * delta)
	var planar := Vector2(focus.x, focus.z).lerp(_target_focus, blend)
	yaw = lerp_angle(yaw, _target_yaw, blend)
	pitch_offset = lerpf(pitch_offset, _target_pitch_offset, blend)
	distance = exp(lerpf(log(distance), log(_target_distance), blend))
	var ground := surface_height(planar.x, planar.y)
	focus = Vector3(planar.x, lerpf(focus.y, ground, blend), planar.y)
	_place()
	if _zoom_anchored:
		_hold_zoom_anchor()


func _place() -> void:
	var pitch := deg_to_rad(clampf(resting_pitch(distance) + pitch_offset, MIN_PITCH, MAX_PITCH))
	var back := Basis.from_euler(Vector3(-pitch, yaw, 0.0)).z
	var eye := focus + back * distance
	# A hill behind the focus lifts the camera; it keeps looking at the focus.
	eye.y = maxf(eye.y, surface_height(eye.x, eye.z) + CLEARANCE)
	var tilt := atan2(eye.y - focus.y, Vector2(eye.x - focus.x, eye.z - focus.z).length())
	global_transform = Transform3D(Basis.from_euler(Vector3(-tilt, yaw, 0.0)), eye)
	near = clampf(distance * 0.01, 0.2, 40.0)
	far = 120000.0


## Slide the focus so the ground point the player zoomed on stays under the cursor.
func _hold_zoom_anchor() -> void:
	var direction := project_ray_normal(_zoom_screen)
	if direction.y < -0.02:
		var hit := global_position + direction * ((_zoom_anchor.y - global_position.y) / direction.y)
		var shift := Vector2(_zoom_anchor.x - hit.x, _zoom_anchor.z - hit.z).limit_length(distance)
		_move_focus(shift)
		focus.x = _target_focus.x
		focus.z = _target_focus.y
		_place()
	if absf(distance / _target_distance - 1.0) < 0.002:
		_zoom_anchored = false


func _move_focus(shift: Vector2) -> void:
	if not shift.is_finite():
		return
	_target_focus = (_target_focus + shift).clamp(bounds.position, bounds.end)


func _zoom(steps: float, screen: Vector2) -> void:
	_target_distance = clampf(_target_distance * pow(ZOOM_STEP, steps), MIN_DISTANCE, MAX_DISTANCE)
	_zoom_anchored = false
	var point: Variant = pick_ground(screen)
	if point == null:
		return
	# A point near the horizon would fling the camera, so aim at a nearer one.
	var away := Vector2(point.x - focus.x, point.z - focus.z).limit_length(distance * 2.0)
	_zoom_anchor = Vector3(focus.x + away.x, 0.0, focus.z + away.y)
	_zoom_anchor.y = surface_height(_zoom_anchor.x, _zoom_anchor.z)
	if is_position_behind(_zoom_anchor):
		return
	_zoom_screen = unproject_position(_zoom_anchor)
	_target_focus = Vector2(focus.x, focus.z)
	_zoom_anchored = true


func _read_held_keys(delta: float) -> void:
	var move := Vector2.ZERO
	var turn := 0.0
	if not _typing():
		move.x = _axis(KEY_A, KEY_D) + _axis(KEY_LEFT, KEY_RIGHT)
		move.y = _axis(KEY_W, KEY_S) + _axis(KEY_UP, KEY_DOWN)
		turn = _axis(KEY_E, KEY_Q)
		var tilt := _axis(KEY_PAGEDOWN, KEY_PAGEUP) if tilt_keys else 0.0
		if tilt != 0.0:
			_tilt(tilt * 45.0 * delta)
	if move == Vector2.ZERO:
		move = _edge_direction()
	if move != Vector2.ZERO:
		var speed := 60.0 + distance * 0.95
		if Input.is_key_pressed(KEY_SHIFT):
			speed *= 2.5
		_zoom_anchored = false
		_move_focus(move.limit_length().rotated(-yaw) * speed * delta)
	_target_yaw += turn * ROTATE_SPEED * delta


func _axis(negative: Key, positive: Key) -> float:
	return float(Input.is_physical_key_pressed(positive)) - float(Input.is_physical_key_pressed(negative))


func _typing() -> bool:
	var owner_control := get_viewport().gui_get_focus_owner()
	return owner_control is LineEdit or owner_control is TextEdit


func _edge_direction() -> Vector2:
	if not Quality.edge_scrolling or not _mouse_inside or _orbiting or not get_window().has_focus():
		return Vector2.ZERO
	var size := get_viewport().get_visible_rect().size
	return Vector2(
		float(_mouse.x >= size.x - EDGE_PIXELS) - float(_mouse.x <= EDGE_PIXELS),
		float(_mouse.y >= size.y - EDGE_PIXELS) - float(_mouse.y <= EDGE_PIXELS))


func _tilt(degrees: float) -> void:
	var rest := resting_pitch(_target_distance)
	_target_pitch_offset = clampf(rest + _target_pitch_offset + degrees, MIN_PITCH, MAX_PITCH) - rest


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_MOUSE_EXIT:
		_mouse_inside = false


## Motion is read before the interface so an orbit keeps going over panels.
func _input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		_mouse = event.position
		_mouse_inside = true
		if _drag_button == MOUSE_BUTTON_NONE:
			return
		if not _orbiting and event.position.distance_to(_drag_start) >= DRAG_THRESHOLD:
			_orbiting = true
			_zoom_anchored = false
		if _orbiting:
			_target_yaw -= event.relative.x * DRAG_RADIANS_PER_PIXEL
			_tilt(rad_to_deg(event.relative.y * DRAG_RADIANS_PER_PIXEL))
			get_viewport().set_input_as_handled()
	elif event is InputEventMouseButton and not event.pressed and event.button_index == _drag_button:
		_drag_button = MOUSE_BUTTON_NONE
		# Tools treat a right click without a drag as cancel, so they must not
		# see the release that ends an orbit.
		if _orbiting:
			_orbiting = false
			get_viewport().set_input_as_handled()


func _unhandled_input(event: InputEvent) -> void:
	if not controlled or not event is InputEventMouseButton or not event.pressed:
		return
	match event.button_index:
		MOUSE_BUTTON_WHEEL_UP:
			_zoom(event.factor if event.factor > 0.0 else 1.0, event.position)
		MOUSE_BUTTON_WHEEL_DOWN:
			_zoom(-event.factor if event.factor > 0.0 else -1.0, event.position)
		MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE:
			if _drag_button == MOUSE_BUTTON_NONE:
				_drag_button = event.button_index
				_drag_start = event.position
