extends Node
## Keeps automated runs off the screen. tools/dev.sh sets CITY_SIM_BACKGROUND.
## The window is moved off-screen rather than minimized: a minimized window stops drawing.

const OFF_SCREEN := Vector2i(4000, 0)

func _ready() -> void:
	if OS.get_environment("CITY_SIM_BACKGROUND") != "1":
		set_process(false)
		return
	process_priority = 1000
	get_window().unfocusable = true
	var picture := OS.get_environment("CITY_SIM_CHECK")
	if picture != "":
		_check_export(picture)

func _process(_delta: float) -> void:
	var window := get_window()
	if window.position != OFF_SCREEN:
		window.position = OFF_SCREEN


## Checks an exported game, which cannot be given a scene: CITY_SIM_CHECK=<picture.png> makes a
## new city through the menu, then saves it, reports, takes a picture and quits.
func _check_export(picture: String) -> void:
	await get_tree().create_timer(2.0).timeout
	var menu := get_tree().current_scene
	menu.show_new()
	menu._name_input.text = menu._free_name("Export check")
	menu.create_city()
	var main: Node
	for tries in 120:
		await get_tree().create_timer(0.5).timeout
		main = get_tree().current_scene
		if main != null and main != menu and main.get("is_open"):
			break
	var is_open: bool = main != null and main.get("is_open") == true
	print("CHECK city open: %s, saved: %s, renderers: %s" % [is_open, is_open and main.save_city(),
		main.renderers.keys() if is_open else []])
	await get_tree().create_timer(4.0).timeout
	print("CHECK fps %d" % Engine.get_frames_per_second())
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(picture)
	get_tree().quit(0 if is_open else 1)
