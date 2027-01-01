extends "res://dev/tests/harness.gd"
## The clock and day come back with a city, and edits are noticed until saved.

const TestWorlds := preload("res://dev/test_worlds.gd")
const GAME := preload("res://app/main.tscn")


func run() -> void:
	var path := fresh_world("flat")
	Session.save_path = path
	var city := await _open()
	check(not city.has_unsaved_changes(), "a city just opened has nothing to save")
	var from: int = city.bridge.add_road_node(0.0, 0.0)
	var to: int = city.bridge.add_road_node(100.0, 0.0)
	city.bridge.add_road_segment(from, to, false, int(city.bridge.get_road_profiles()[0]["id"]))
	city.day = 7
	city.clock_hours = 15.5
	city.set_speed_step(0)
	get_window().propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	await frames(2)
	check(city.has_unsaved_changes() and city.ui.pause_menu.visible, "closing with a new road asks first")
	check(city.save_city() and not city.has_unsaved_changes(), "saving clears the changes")
	city.queue_free()
	await frames(3)
	city = await _open()
	check(city.day == 7 and absf(city.clock_hours - 15.5) < 0.5, "day and clock are restored")
	city.queue_free()
	await frames(3)
	TestWorlds.remove(path)


func _open() -> Node3D:
	var city: Node3D = GAME.instantiate()
	add_child(city)
	await city.world_ready
	return city
