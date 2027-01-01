extends Node3D
## Sun, moon, sky, clouds, haze and shadows for an hour of the day and the weather setting.

## Degrees: Cape Flattery in early September, when the noon sun stands 48 degrees high.
const LATITUDE := 48.2
const DECLINATION := 6.0
## Share of sunlight left after one kilometre of haze is exp(-1000 * HAZE).
const HAZE := 0.000022
## Each of these lists holds values for the cloud amounts in WeatherState.COVER.
const SUNLIGHT := [1.0, 0.97, 0.32]
## Below 1 lets some light into shade, so forest interiors stay readable.
## Wind up there, compared with that on the ground.
const CLOUD_SPEED := 2.0
const CLOUD_HEIGHT := 2000.0
## As in weather.gdshaderinc.
const CLOUD_SCALE := 5.5e-5
const SHADOW_OPACITY := [0.86, 0.82, 0.65]
const AMBIENT := [2.2, 2.3, 2.8]
const SEA := 500.0
## Light of a grey sky that reaches into a wood.
const OVERCAST_GLOW := 0.8
## Picture of the gaps between crowns, see canopy_light.gdshaderinc: pixels, and metres it covers.
const GAP_PIXELS := 256
const GAP_TILE := 48.0
const GAPS := 3600
const WeatherState := preload("res://world/sky/weather_state.gd")
const StreetLights := preload("res://world/sky/street_lights.gd")

## The weather of this city, for everything that needs it.
var weather := WeatherState.new()
var _weather_shown := -1
var _wind_regions: ImageTexture
var _sun: DirectionalLight3D
var _sky: ShaderMaterial
var _environment: Environment
var _lamps: Node3D
var _camera: Camera3D
var _hours := 14.0
var _cloud_noise: ImageTexture
var _canopy_gaps: ImageTexture
## Noise level where cloud begins, and the darkness of its shadow.
var _clouds := Vector2(0.5, 0.0)
## Metres the gusts have travelled.
var _blown := Vector2.ZERO
var _rays: MeshInstance3D
var _ray_material: ShaderMaterial
var _to_sun := Vector3.UP
var _ray_strength := 0.0
var _beam_strength := 0.0


func setup(bridge: Node, _render: RefCounted, camera: Camera3D) -> void:
	_camera = camera
	_sun = DirectionalLight3D.new()
	_sun.directional_shadow_blend_splits = true
	_sun.directional_shadow_fade_start = 0.85
	# Finer near cascades than the default, for crisp shade among trunks and buildings.
	_sun.directional_shadow_split_1 = 0.07
	_sun.directional_shadow_split_2 = 0.18
	_sun.directional_shadow_split_3 = 0.45
	_sun.shadow_normal_bias = 1.5
	add_child(_sun)

	var noise := FastNoiseLite.new()
	noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
	noise.frequency = 0.012
	noise.fractal_octaves = 5
	var picture := noise.get_seamless_image(512, 512)
	picture.generate_mipmaps()
	_cloud_noise = ImageTexture.create_from_image(picture)
	RenderingServer.global_shader_parameter_set("cloud_noise", _cloud_noise.get_rid())
	_canopy_gaps = ImageTexture.create_from_image(_draw_gaps(picture))
	RenderingServer.global_shader_parameter_set("canopy_gaps", _canopy_gaps.get_rid())
	_sky = ShaderMaterial.new()
	_sky.shader = preload("res://world/sky/sky.gdshader")
	var sky := Sky.new()
	sky.sky_material = _sky
	sky.radiance_size = Sky.RADIANCE_SIZE_128
	sky.process_mode = Sky.PROCESS_MODE_INCREMENTAL
	_environment = Environment.new()
	_environment.background_mode = Environment.BG_SKY
	_environment.sky = sky
	_environment.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	# A clear sky alone turns shade deep blue; the rest stands for light off the ground and trees.
	_environment.ambient_light_sky_contribution = 0.5
	_environment.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	_environment.tonemap_mode = Environment.TONE_MAPPER_AGX
	_environment.tonemap_exposure = 1.25
	_environment.adjustment_enabled = true
	_environment.adjustment_contrast = 1.12
	_environment.adjustment_saturation = 1.1
	_environment.fog_enabled = true
	_environment.fog_density = HAZE
	_environment.fog_aerial_perspective = 0.6
	_environment.fog_sky_affect = 0.0
	_environment.fog_sun_scatter = 0.1
	var holder := WorldEnvironment.new()
	holder.environment = _environment
	add_child(holder)

	_lamps = StreetLights.new()
	add_child(_lamps)
	_lamps.setup(bridge, camera)

	_ray_material = ShaderMaterial.new()
	_ray_material.shader = preload("res://world/sky/god_rays.gdshader")
	_ray_material.render_priority = 5
	var quad := QuadMesh.new()
	quad.size = Vector2(2.0, 2.0)
	_rays = MeshInstance3D.new()
	_rays.name = "GodRays"
	_rays.mesh = quad
	_rays.material_override = _ray_material
	_rays.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_rays.extra_cull_margin = 16384.0
	_rays.visible = false
	add_child(_rays)

	Quality.changed.connect(_apply_quality)
	_apply_quality()


func _process(delta: float) -> void:
	if weather.revision != _weather_shown:
		set_time_of_day(_hours)
	_blow(delta)
	_aim_rays()
	# Low cameras get sharper shadows, high ones see them further.
	var at := _camera.global_position
	var height: float = at.y - _camera.surface_height(at.x, at.z)
	var base := maxf(Quality.shadow_distance, 1.0)
	var reach := clampf(height * 2.5, base * 0.65, base * 2.0)
	if absf(reach - _sun.directional_shadow_max_distance) > reach * 0.1:
		_sun.directional_shadow_max_distance = reach


## Draws the shafts only while the sun can be on or near the screen.
func _aim_rays() -> void:
	var facing := (-_camera.global_basis.z).dot(_to_sun)
	var shafts := _ray_strength if facing > 0.35 else 0.0
	var at := _camera.global_position
	# Crowns reach about 60 m; above them no beam is seen from inside. The shader asks where they stand.
	var beams := _beam_strength if at.y - _camera.surface_height(at.x, at.z) < 50.0 else 0.0
	_rays.visible = Quality.god_rays and maxf(shafts, beams) > 0.01
	if not _rays.visible:
		return
	var screen := _camera.unproject_position(_camera.global_position + _to_sun * 1000.0)
	_rays.global_position = _camera.global_position
	_ray_material.set_shader_parameter("sun_uv", screen / _camera.get_viewport().get_visible_rect().size)
	_ray_material.set_shader_parameter("strength", shafts * smoothstep(0.35, 0.65, facing))
	_ray_material.set_shader_parameter("beams", beams)
	_ray_material.set_shader_parameter("to_sun", _to_sun)


## Moves the wind and the clouds on. Everything outdoors reads them through weather.gdshaderinc.
func _blow(delta: float) -> void:
	_blown += weather.mean_wind() * WeatherState.FULL_WIND * delta
	RenderingServer.global_shader_parameter_set("wind", Vector4(_blown.x, _blown.y, 1.0, 0.0))
	var drift := Vector2(0.031, 0.012) * _hours - _blown * CLOUD_SPEED * CLOUD_SCALE
	RenderingServer.global_shader_parameter_set("cloud_field", Vector4(drift.x, drift.y, _clouds.x, _clouds.y))


## Hands the wind of each region to the shaders.
func _show_wind() -> void:
	_weather_shown = weather.revision
	var side := WeatherState.SIDE
	var image := Image.create_from_data(side, side, false, Image.FORMAT_RGF, weather.wind_regions().to_byte_array())
	if _wind_regions == null:
		_wind_regions = ImageTexture.create_from_image(image)
		RenderingServer.global_shader_parameter_set("wind_regions", _wind_regions.get_rid())
	else:
		_wind_regions.update(image)


## Value for the cloud amount from a list with one for each weather setting.
func _by_cover(values: Array) -> float:
	var stops := WeatherState.COVER
	var next := 1 if weather.cover < stops[1] else 2
	return lerpf(values[next - 1], values[next], clampf(inverse_lerp(stops[next - 1], stops[next], weather.cover), 0.0, 1.0))


func _exit_tree() -> void:
	RenderingServer.global_shader_parameter_set("wind_regions", RID())
	RenderingServer.global_shader_parameter_set("cloud_noise", RID())
	RenderingServer.global_shader_parameter_set("canopy_gaps", RID())


## Round spots, as the sun draws its own disc through any small hole, gathered where `clusters` is high.
func _draw_gaps(clusters: Image) -> Image:
	var random := RandomNumberGenerator.new()
	random.seed = 7
	var data := PackedByteArray()
	data.resize(GAP_PIXELS * GAP_PIXELS)
	var step := clusters.get_width() / GAP_PIXELS
	for i in GAPS:
		var at := Vector2(random.randf(), random.randf()) * GAP_PIXELS
		if clusters.get_pixel(int(at.x) * step, int(at.y) * step).r < random.randf_range(0.42, 0.68):
			continue
		var radius := (0.17 + 0.33 * random.randf() + 0.7 * pow(random.randf(), 8.0)) * GAP_PIXELS / GAP_TILE
		var reach := ceili(radius * 2.0)
		for y in range(-reach, reach + 1):
			for x in range(-reach, reach + 1):
				var px := int(at.x) + x
				var py := int(at.y) + y
				var value := int(255.0 * (1.0 - 0.5 * Vector2(px - at.x, py - at.y).length() / radius))
				var index := posmod(py, GAP_PIXELS) * GAP_PIXELS + posmod(px, GAP_PIXELS)
				if value > data[index]:
					data[index] = value
	var image := Image.create_from_data(GAP_PIXELS, GAP_PIXELS, false, Image.FORMAT_L8, data)
	image.generate_mipmaps()
	return image


func _apply_quality() -> void:
	_sun.shadow_enabled = Quality.shadow_quality > 0
	_sun.directional_shadow_max_distance = maxf(Quality.shadow_distance, 1.0)
	set_time_of_day(_hours)
	_sun.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS if Quality.shadow_quality > 1 \
		else DirectionalLight3D.SHADOW_PARALLEL_2_SPLITS


func get_sun_direction() -> Vector3:
	return _to_sun


## Solar time, 0..24. The world has +x east and +z south.
func set_time_of_day(hours: float) -> void:
	_hours = hours
	weather.follow(Quality.weather)
	if weather.revision != _weather_shown:
		_show_wind()
	var turn := deg_to_rad((hours - 12.0) * 15.0)
	var latitude := deg_to_rad(LATITUDE)
	var declination := deg_to_rad(DECLINATION)
	var to_sun := Vector3(
		-cos(declination) * sin(turn),
		sin(latitude) * sin(declination) + cos(latitude) * cos(declination) * cos(turn),
		sin(latitude) * cos(declination) * cos(turn) - cos(latitude) * sin(declination)).normalized()
	var day := smoothstep(-0.1, 0.2, to_sun.y)
	var night := 1.0 - smoothstep(-0.16, 0.0, to_sun.y)
	var low := 1.0 - smoothstep(0.0, 0.4, to_sun.y)
	var cover := weather.cover
	var grey := smoothstep(0.5, 0.95, cover)
	# Below the horizon a faint moon stands opposite the sun.
	var is_night := to_sun.y < -0.05
	var toward := -to_sun if is_night else to_sun
	toward.y = maxf(toward.y, 0.03)
	_to_sun = to_sun
	_ray_strength = (1.0 - grey) * smoothstep(-0.02, 0.08, to_sun.y) * (0.2 + 0.5 * low)
	_sun.look_at_from_position(Vector3.ZERO, -toward)
	var sunlight := Color(1.0, 0.95, 0.87).lerp(Color(1.0, 0.55, 0.28), low)
	_ray_material.set_shader_parameter("colour", sunlight)
	_sun.light_color = Color(0.55, 0.68, 1.0) if is_night else sunlight.lerp(Color(0.86, 0.9, 0.95), grey)
	_sun.light_energy = (0.7 if is_night else 2.2 * smoothstep(-0.05, 0.25, to_sun.y)) * _by_cover(SUNLIGHT)
	var scattered := _sun.light_color.srgb_to_linear() * _sun.light_energy
	RenderingServer.global_shader_parameter_set("canopy_sun", Vector4(
		scattered.r + OVERCAST_GLOW * grey * day, scattered.g + OVERCAST_GLOW * grey * day,
		scattered.b + OVERCAST_GLOW * grey * day, 1.0 if Quality.shadow_quality > 0 else 0.0))
	# Beams between the trees, drawn with the shafts.
	_beam_strength = (1.0 - grey) * smoothstep(0.03, 0.2, to_sun.y)
	_sun.shadow_opacity = _by_cover(SHADOW_OPACITY)

	var horizon := Color(0.60, 0.71, 0.82).lerp(Color(0.88, 0.58, 0.40), low * 0.75)
	horizon = horizon.lerp(Color(0.66, 0.69, 0.72).lerp(Color(0.55, 0.47, 0.45), low * 0.6), grey)
	horizon = Color(0.035, 0.05, 0.085).lerp(horizon, day)
	var top := Color(0.008, 0.014, 0.04).lerp(Color(0.16, 0.33, 0.62), day)
	var lit := Color(0.95, 0.95, 0.96).lerp(Color(1.0, 0.68, 0.48), low * 0.8).lerp(Color(0.78, 0.80, 0.83), grey)
	var shade := Color(0.55, 0.61, 0.70).lerp(Color(0.38, 0.32, 0.42), low * 0.8).lerp(Color(0.46, 0.49, 0.54), grey)
	_sky.set_shader_parameter("sun_direction", to_sun)
	_sky.set_shader_parameter("sun_color", sunlight * smoothstep(-0.08, 0.05, to_sun.y))
	_sky.set_shader_parameter("top_color", top)
	_sky.set_shader_parameter("horizon_color", horizon)
	_sky.set_shader_parameter("ground_color", Color(0.01, 0.012, 0.018).lerp(Color(0.22, 0.27, 0.27), day))
	_sky.set_shader_parameter("cloud_lit", Color(0.05, 0.065, 0.1).lerp(lit, day))
	_sky.set_shader_parameter("cloud_shade", Color(0.02, 0.026, 0.045).lerp(shade, day))
	_sky.set_shader_parameter("cover", cover)
	_sky.set_shader_parameter("night", night)
	# Overcast light is even already, and a low sun throws the shadows too far to follow.
	var edge := lerpf(0.80, 0.12, cover)
	_clouds = Vector2(edge, 0.45 * (1.0 - grey) * day * (1.0 - low * 0.7))
	RenderingServer.global_shader_parameter_set("cloud_sun", Vector2(to_sun.x, to_sun.z) / maxf(to_sun.y, 0.15) * CLOUD_HEIGHT)

	# Moonlit nights are blue and bright enough to build by.
	_environment.ambient_light_color = Color(0.36, 0.46, 0.75).lerp(Color(0.62, 0.64, 0.58), day)
	_environment.ambient_light_sky_contribution = lerpf(0.0, 0.5, day)
	_environment.ambient_light_energy = lerpf(1.2, _by_cover(AMBIENT), day)
	_environment.tonemap_exposure = lerpf(2.4, 1.25, day)
	_environment.fog_light_color = horizon
	_environment.fog_density = HAZE * (1.0 + grey)
	# Morning mist lies in the valleys and over the sea until midday.
	var mist := smoothstep(4.0, 6.0, hours) * (1.0 - smoothstep(8.5, 11.0, hours))
	_environment.fog_height = SEA + 60.0
	_environment.fog_height_density = 0.009 * mist
	_lamps.set_lit(to_sun.y < 0.05)
