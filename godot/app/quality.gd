extends Node
## Graphics and interface settings, stored in user://settings.cfg.
## Renderers read the fields they need and refresh on `changed`.

signal changed

enum Preset { LOW, MEDIUM, HIGH, CUSTOM }
enum AntiAliasing { OFF, SMAA, MSAA_2X, MSAA_4X, TAA, FSR2 }

const SETTINGS_PATH := "user://settings.cfg"
const PRESET_NAMES := ["Low", "Medium", "High", "Custom"]
const ANTIALIASING_NAMES := ["Off", "SMAA", "MSAA 2x", "MSAA 4x", "TAA", "FSR 2"]
const SHADOW_NAMES := ["Off", "Low", "Medium", "High"]
const WEATHER_NAMES := ["Clear", "Scattered", "Overcast"]
## Raised when a default changes that older files should take over.
const SETTINGS_VERSION := 1
const WINDOW_NAMES := ["Windowed", "Maximised", "Fullscreen"]
const WINDOW_MODES := [Window.MODE_WINDOWED, Window.MODE_MAXIMIZED, Window.MODE_FULLSCREEN]

const PRESET_VALUES := {
	Preset.LOW: {"render_scale": 0.67, "antialiasing": AntiAliasing.SMAA, "shadow_quality": 1, "tree_distance": 0.6, "god_rays": false},
	Preset.MEDIUM: {"render_scale": 1.0, "antialiasing": AntiAliasing.SMAA, "shadow_quality": 2, "tree_distance": 1.0, "god_rays": true},
	Preset.HIGH: {"render_scale": 1.0, "antialiasing": AntiAliasing.TAA, "shadow_quality": 3, "tree_distance": 1.3, "god_rays": true},
}
## High keeps the 2048 map: 4096 cost 2.8 ms among trunks with no difference seen.
const SHADOW_MAP_SIZES := [256, 2048, 2048, 2048]
const SHADOW_DISTANCES := [0.0, 350.0, 700.0, 1000.0]
const SHADOW_FILTERS := [
	RenderingServer.SHADOW_QUALITY_HARD,
	RenderingServer.SHADOW_QUALITY_SOFT_VERY_LOW,
	RenderingServer.SHADOW_QUALITY_SOFT_LOW,
	RenderingServer.SHADOW_QUALITY_SOFT_LOW,
]
const STORED := [
	"preset", "render_scale", "antialiasing", "shadow_quality", "tree_distance",
	"vsync", "window_mode", "ui_scale", "edge_scrolling", "day_night_cycle", "daylight_hour",
	"weather", "god_rays",
]

var preset := Preset.MEDIUM
var render_scale := 1.0
var antialiasing := AntiAliasing.SMAA
var shadow_quality := 2
var tree_distance := 1.0
var shadow_distance: float:
	get:
		return SHADOW_DISTANCES[shadow_quality]

var vsync := true
var window_mode := 1
var ui_scale := 1.0
var edge_scrolling := true
var day_night_cycle := true
var daylight_hour := 14.0
var weather := 1
## Shafts of sunlight towards a low or half-hidden sun.
var god_rays := true

## Benchmarks and tests switch this off so they never touch the player's file.
var persistent := true


func _ready() -> void:
	_load()
	get_window().size_changed.connect(_apply_ui_scale)
	apply()


func use_preset(value: Preset) -> void:
	preset = value
	if PRESET_VALUES.has(value):
		for key: String in PRESET_VALUES[value]:
			set(key, PRESET_VALUES[value][key])
	commit()


## Change one setting. Graphics settings belonging to a preset turn it into Custom.
func change(key: String, value: Variant) -> void:
	if get(key) == value:
		return
	set(key, value)
	if PRESET_VALUES[Preset.LOW].has(key):
		preset = Preset.CUSTOM
	commit()


func commit() -> void:
	apply()
	if persistent:
		var file := ConfigFile.new()
		for key: String in STORED:
			file.set_value("settings", key, get(key))
		file.set_value("settings", "version", SETTINGS_VERSION)
		file.save(SETTINGS_PATH)
	changed.emit()


func apply() -> void:
	var viewport := get_viewport()
	viewport.scaling_3d_scale = render_scale
	if antialiasing == AntiAliasing.FSR2:
		viewport.scaling_3d_mode = Viewport.SCALING_3D_MODE_FSR2
	elif render_scale < 1.0:
		viewport.scaling_3d_mode = Viewport.SCALING_3D_MODE_FSR
	else:
		viewport.scaling_3d_mode = Viewport.SCALING_3D_MODE_BILINEAR
	viewport.use_taa = antialiasing == AntiAliasing.TAA
	viewport.screen_space_aa = Viewport.SCREEN_SPACE_AA_SMAA if antialiasing == AntiAliasing.SMAA \
		else Viewport.SCREEN_SPACE_AA_DISABLED
	match antialiasing:
		AntiAliasing.MSAA_2X: viewport.msaa_3d = Viewport.MSAA_2X
		AntiAliasing.MSAA_4X: viewport.msaa_3d = Viewport.MSAA_4X
		_: viewport.msaa_3d = Viewport.MSAA_DISABLED
	RenderingServer.directional_shadow_atlas_set_size(SHADOW_MAP_SIZES[shadow_quality], true)
	RenderingServer.directional_soft_shadow_filter_set_quality(SHADOW_FILTERS[shadow_quality])
	_apply_ui_scale()


## Only the menu and the settings panel call this, so scripted runs keep the window they asked for.
func apply_window() -> void:
	DisplayServer.window_set_vsync_mode(
		DisplayServer.VSYNC_ENABLED if vsync else DisplayServer.VSYNC_DISABLED)
	var wanted: Window.Mode = WINDOW_MODES[window_mode]
	if get_window().mode != wanted:
		get_window().mode = wanted


## The interface is laid out for 1080 lines; small windows shrink it less than
## proportionally so text stays readable. A window narrower than 3:2, such as a
## docked game view, counts by its width.
func _apply_ui_scale() -> void:
	var lines := minf(get_window().size.y, get_window().size.x / 1.5)
	get_window().content_scale_factor = maxf(lines / 1080.0, lerpf(1.0, lines / 1080.0, 0.45)) * ui_scale


func _load() -> void:
	var file := ConfigFile.new()
	if file.load(SETTINGS_PATH) != OK:
		return
	for key: String in STORED:
		var value: Variant = file.get_value("settings", key, get(key))
		if typeof(value) == typeof(get(key)):
			set(key, value)
	if file.get_value("settings", "version", 0) < 1:
		# Overcast was the default before, not a choice.
		weather = 1
	# A file may be older than some of its preset's settings.
	if PRESET_VALUES.has(preset):
		for key: String in PRESET_VALUES[preset]:
			set(key, PRESET_VALUES[preset][key])
	shadow_quality = clampi(shadow_quality, 0, SHADOW_MAP_SIZES.size() - 1)
	antialiasing = clampi(antialiasing, 0, ANTIALIASING_NAMES.size() - 1) as AntiAliasing
	window_mode = clampi(window_mode, 0, WINDOW_MODES.size() - 1)
	render_scale = clampf(render_scale, 0.5, 1.0)
	ui_scale = clampf(ui_scale, 0.75, 1.5)
	weather = clampi(weather, 0, WEATHER_NAMES.size() - 1)
