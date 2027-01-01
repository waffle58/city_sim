extends Control
## Small map of the wind regions: an arrow for each, click or drag to pick one.

signal picked

const WeatherState := preload("res://world/sky/weather_state.gd")
const WindView := preload("res://ui/views/wind_view.gd")
const CELL := 26.0
## Pixels of the land and sea picture along each side.
const PIXELS := 104
const LAND := Color(0.30, 0.38, 0.33)
const SEA := Color(0.13, 0.20, 0.27)
const SEA_LEVEL := 500.0
const LINE := Color(1.0, 1.0, 1.0, 0.07)
const CHOSEN := Color(1.0, 1.0, 1.0, 0.85)

var region := 0
## All regions are chosen.
var all := false
var _main: Node3D
var _weather: WeatherState
var _ground: ImageTexture
var _drawn := Vector3.INF


func _init() -> void:
	custom_minimum_size = Vector2(CELL, CELL) * WeatherState.SIDE
	tooltip_text = "North is up. Click a region to change its wind"


func setup(main: Node3D, weather: WeatherState) -> void:
	_main = main
	_weather = weather
	var image := Image.create_empty(PIXELS, PIXELS, false, Image.FORMAT_RGB8)
	for y in PIXELS:
		for x in PIXELS:
			var at := ((Vector2(x, y) + Vector2(0.5, 0.5)) / PIXELS - Vector2(0.5, 0.5)) * WeatherState.SPAN
			image.set_pixel(x, y, LAND if main.bridge.get_terrain_height(at.x, at.y) > SEA_LEVEL else SEA)
	_ground = ImageTexture.create_from_image(image)


func pick(index: int) -> void:
	region = index
	all = false
	picked.emit()
	queue_redraw()


## Draws again if the camera or the weather has changed.
func refresh() -> void:
	var at: Vector3 = _main.camera.global_position
	var now := Vector3(at.x, _weather.revision, at.z)
	if now != _drawn:
		_drawn = now
		queue_redraw()


func _gui_input(event: InputEvent) -> void:
	var pressed: bool = (event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT) \
		or (event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT != 0)
	if not pressed or _weather == null:
		return
	accept_event()
	var cell: Vector2 = (event.position / CELL).floor().clampf(0.0, WeatherState.SIDE - 1.0)
	pick(int(cell.y) * WeatherState.SIDE + int(cell.x))


func _draw() -> void:
	if _weather == null:
		return
	var winds := _weather.wind_regions()
	draw_texture_rect(_ground, Rect2(Vector2.ZERO, size), false)
	for index in winds.size():
		var box := Rect2(Vector2(index % WeatherState.SIDE, index / WeatherState.SIDE) * CELL, Vector2(CELL, CELL))
		draw_rect(box, LINE, false)
		var strength := winds[index].length()
		var color := WindView.color_of(strength)
		if strength < 0.02:
			draw_circle(box.get_center(), 1.5, color)
			continue
		var along := winds[index] / strength * CELL * (0.22 + 0.22 * strength)
		var tip := box.get_center() + along
		draw_line(box.get_center() - along, tip, color, 1.5, true)
		for turn: float in [2.6, -2.6]:
			draw_line(tip, tip + along.normalized().rotated(turn) * 5.0, color, 1.5, true)
	var chosen := Rect2(Vector2.ZERO, size) if all else \
		Rect2(Vector2(region % WeatherState.SIDE, region / WeatherState.SIDE) * CELL, Vector2(CELL, CELL))
	draw_rect(chosen.grow(-0.5), CHOSEN, false, 1.5)
	var camera: Vector3 = _main.camera.global_position
	draw_circle((Vector2(camera.x, camera.z) / WeatherState.SPAN + Vector2(0.5, 0.5)) * size, 2.5, CHOSEN)
