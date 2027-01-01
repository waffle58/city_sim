extends RefCounted
## The weather over the map, one object per city: `renderers["sky"].weather`.
## Everything that shows or uses weather reads it here; the sky hands it to the
## shaders (weather.gdshaderinc). It starts from the weather setting, and the
## developer panel can change parts of it. Nothing here is saved.

## Per Quality.Weather: clear, scattered cloud, overcast.
const COVER := [0.18, 0.36, 0.95]
const WIND := [0.4, 0.5, 0.7]
## Where the wind blows to: inland from the Pacific, a little north.
const WIND_TOWARD := Vector2(0.94, -0.34)
## Metres a second at strength 1.
const FULL_WIND := 14.0
## Wind regions along each side of the map, and the metres they cover together.
const SIDE := 8
const SPAN := 80000.0
## How far regions differ from the main wind unless set: radians, and share of its strength.
const TURN := 0.45
const UNEVEN := 0.25

## Goes up with every change.
var revision := 0
## Rainfall, 0..1. Nothing makes or reads it yet.
var rain := 0.0
## Share of the sky under cloud, 0..1.
var cover: float:
	get: return _cover_set if _cover_set >= 0.0 and _cover_preset == _preset else float(COVER[_preset])

var _preset := 1
## A cloud amount set by hand counts for the setting it was made under, so that choosing other weather works.
var _cover_set := -1.0
var _cover_preset := -1
## Region index to wind, for regions set by hand.
var _wind_set := {}
var _wind := PackedVector2Array()
var _mean := Vector2.ZERO


func _init() -> void:
	_spread_wind()


## Takes up the weather setting.
func follow(preset: int) -> void:
	if preset != _preset:
		_preset = preset
		_spread_wind()


func set_cover(amount: float) -> void:
	_cover_set = clampf(amount, 0.0, 1.0)
	_cover_preset = _preset
	revision += 1


## Wind per region in rows along +x: where it blows to, as long as it is strong, 0..1.
func wind_regions() -> PackedVector2Array:
	return _wind


## Wind at a place, blended between the middles of the regions.
func wind_at(at: Vector2) -> Vector2:
	return ArrowGrid.wind_at(_wind, SPAN, at)


## The wind over the whole map, which drives the clouds.
func mean_wind() -> Vector2:
	return _mean


## Sets the wind of the regions with these indices.
func set_winds(regions: Array, wind: Vector2) -> void:
	for region: int in regions:
		_wind_set[region] = wind.limit_length(1.0)
	_spread_wind()


func region_at(at: Vector2) -> int:
	var cell := ((at / SPAN + Vector2(0.5, 0.5)) * SIDE).floor().clampf(0.0, SIDE - 1.0)
	return int(cell.y) * SIDE + int(cell.x)


func region_middle(region: int) -> Vector2:
	return (Vector2(region % SIDE, region / SIDE) + Vector2(0.5, 0.5)) * SPAN / SIDE - Vector2(SPAN, SPAN) * 0.5


## Back to what the weather setting gives.
func reset() -> void:
	_cover_set = -1.0
	_wind_set.clear()
	rain = 0.0
	_spread_wind()


func _spread_wind() -> void:
	var noise := FastNoiseLite.new()
	noise.seed = 11
	noise.frequency = 0.17
	_wind.resize(SIDE * SIDE)
	_mean = Vector2.ZERO
	for region in _wind.size():
		var x := region % SIDE
		var z := region / SIDE
		var usual: Vector2 = WIND_TOWARD.normalized().rotated(TURN * noise.get_noise_2d(x, z)) \
			* float(WIND[_preset]) * (1.0 + UNEVEN * noise.get_noise_2d(x + 50.0, z))
		_wind[region] = _wind_set.get(region, usual)
		_mean += _wind[region] / _wind.size()
	revision += 1
