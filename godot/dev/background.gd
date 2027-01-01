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

func _process(_delta: float) -> void:
	var window := get_window()
	if window.position != OFF_SCREEN:
		window.position = OFF_SCREEN
