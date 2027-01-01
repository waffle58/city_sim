extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/flow_test.tscn
## Menu to city and back: create, loading screen, build, save, exit, reopen.

const TestWorlds := preload("res://dev/test_worlds.gd")

var longest_gap := 0.0
var _last := 0


func _process(_delta: float) -> void:
	var now := Time.get_ticks_usec()
	if _last > 0:
		longest_gap = maxf(longest_gap, (now - _last) / 1000.0)
	_last = now


func run() -> void:
	var city := "flow_test_%d" % Time.get_unix_time_from_system()
	var menu := preload("res://app/menu.tscn").instantiate()
	get_tree().root.add_child(menu)
	# The scene change must replace the menu and leave this test alone.
	get_tree().current_scene = menu
	await frames(3)
	set_window(Vector2i(1920, 1080))
	menu.show_new()
	menu._name_input.text = city
	longest_gap = 0.0
	menu.create_city()
	var main := await _city()
	await shot("loading")
	await main.world_ready
	print("  longest frame while creating and opening: %.0f ms" % longest_gap)
	check(main.city_name() == city, "the new city opens")
	await shot("flow_city")
	var at: Vector2 = Vector2(main.camera.focus.x, main.camera.focus.z)
	var roads_before: int = main.bridge.get_road_segment_count()
	var a: int = main.bridge.add_road_node(at.x, at.y)
	var b: int = main.bridge.add_road_node(at.x + 80.0, at.y)
	main.bridge.add_road_segment(a, b, true, 0)
	main.ui.pause_menu.open()
	main.ui.pause_menu._save_and_exit()
	while get_tree().current_scene == main or get_tree().current_scene == null:
		await get_tree().process_frame
	menu = get_tree().current_scene
	check(menu.list_saves()[0]["name"] == city, "back in the menu, newest city first")
	longest_gap = 0.0
	menu.open_save(city)
	main = await _city()
	await main.world_ready
	print("  longest frame while reopening: %.0f ms" % longest_gap)
	check(main.bridge.get_road_segment_count() == roads_before + 1,
		"the saved road is there: %d before, %d now" % [roads_before, main.bridge.get_road_segment_count()])
	check(Vector2(main.camera.focus.x, main.camera.focus.z).distance_to(at) < 1.0, "the camera starts at the city")
	TestWorlds.remove(Session.save_path)


func _city() -> Node3D:
	while not get_tree().current_scene is Node3D:
		await get_tree().process_frame
	return get_tree().current_scene
