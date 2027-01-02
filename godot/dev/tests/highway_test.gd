extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/highway_test.tscn
## A new Cape Flattery city has the map's highways as its own roads.

const TestWorlds := preload("res://dev/test_worlds.gd")


func run() -> void:
	set_window(Vector2i(1920, 1080))
	var path := fresh_world("cape")
	Session.save_path = path
	var started := Time.get_ticks_msec()
	var main := preload("res://app/main.tscn").instantiate()
	get_tree().root.add_child(main)
	await main.world_ready
	print("  world ready after %d ms" % (Time.get_ticks_msec() - started))
	var bridge: Node = main.bridge
	var count: int = bridge.get_road_segment_count()
	check(count > 1500 and count < 3000, "highway segments: %d" % count)
	var types: Array = bridge.get_road_profiles().map(func(p: Dictionary) -> String: return p["name"])
	check("State Highway" in types, "highway road type exists")
	check("Divided Highway" in types, "divided highway road type exists")
	var exits: Array = bridge.get_outside_connections()
	check(exits.size() == 2, "roads out of the city: %s" % [exits])
	# A node half way along SR 112.
	var nodes: PackedFloat32Array = bridge.get_road_nodes_buffer()
	var middle := Vector2(nodes[nodes.size() / 6 * 3], nodes[nodes.size() / 6 * 3 + 1])
	main.camera.jump_to(middle, 120.0)
	await seconds(6.0)
	await shot("highway_near")
	main.camera.jump_to(middle, 1500.0)
	await seconds(4.0)
	await shot("highway_far")
	# Where the city's roads hand over to the scenery, and where SR 112 widens.
	for spot: Array in [["edge_sr112", 19980, -4417], ["edge_hoko", 19980, -2349], ["widen", 17463, -5713]]:
		main.camera.jump_to(Vector2(spot[1], spot[2]), 220.0)
		await seconds(5.0)
		await shot("highway_" + spot[0])
	var start: Vector3 = bridge.get_start_area()
	check(start.z > 0.0, "starting patch at %s" % start)
	var ground: float = bridge.get_terrain_height(start.x, start.y)
	var spread := 0.0
	for offset: Vector2 in [Vector2(60, 0), Vector2(-60, 0), Vector2(0, 60), Vector2(0, -60)]:
		spread = maxf(spread, absf(bridge.get_terrain_height(start.x + offset.x, start.y + offset.y) - ground))
	check(spread < 2.5, "starting patch is gently flat: %.2f m" % spread)
	main.camera.jump_to(Vector2(start.x, start.y), 600.0)
	await seconds(6.0)
	await shot("highway_start")
	# The terrain brush works on the map's ground.
	var centre := Vector2(get_viewport().get_visible_rect().size) * 0.5
	var spot: Vector3 = main.camera.pick_ground(centre)
	var before: float = bridge.get_terrain_height(spot.x, spot.z)
	await key(KEY_T)
	var terrain: Node3D = main.tools.tools["terrain"]
	terrain.set_option("radius", 30.0)
	terrain.set_option("mode", terrain.Mode.RAISE)
	await move_mouse(centre)
	await mouse_button(MOUSE_BUTTON_LEFT, true, centre)
	await seconds(0.5)
	await mouse_button(MOUSE_BUTTON_LEFT, false, centre)
	var raised: float = bridge.get_terrain_height(spot.x, spot.z) - before
	check(raised > 0.2, "raise brush on the map ground: %.2f m" % raised)
	await key(KEY_Z, true)
	check(absf(bridge.get_terrain_height(spot.x, spot.z) - before) < 0.05, "undo restores it")
	check(main.save_city(), "city saves")
	var saved: int = bridge.get_road_segment_count()
	main.queue_free()
	await frames(3)
	main = preload("res://app/main.tscn").instantiate()
	get_tree().root.add_child(main)
	await main.world_ready
	check(main.bridge.get_road_segment_count() == saved, "highways survive a reload")
	check(main.bridge.get_outside_connections() == exits, "and so do the roads out of the city")
	check(main.bridge.get_start_area() == start, "the starting patch is remembered")
	check(absf(main.bridge.get_terrain_height(start.x, start.y) - ground) < 0.05, "and stays level")
	TestWorlds.remove(path)
