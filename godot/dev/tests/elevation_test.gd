extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/elevation_test.tscn
## Raised roads drawn with the road tool get banks and piers; map bridges show.

const TestWorlds := preload("res://dev/test_worlds.gd")


func run() -> void:
	set_window(Vector2i(1600, 900))
	var path := fresh_world("cape")
	Session.save_path = path
	var main := preload("res://app/main.tscn").instantiate()
	get_tree().root.add_child(main)
	await main.world_ready
	var bridge: Node = main.bridge
	var start: Vector3 = bridge.get_start_area()
	var centre := Vector2(start.x, start.y)
	main.camera.jump_to(centre, 350.0)
	await seconds(5.0)
	await key(KEY_R)
	var tool: Node3D = main.tools.tools["road"]
	var count: int = bridge.get_road_segment_count()
	# Up to 4 m on a bank, on to 12 m as a bridge.
	var ends := [centre + Vector2(-70, 0), centre + Vector2(-25, 0), centre + Vector2(25, 0), centre + Vector2(70, 0)]
	var lifts := [0.0, 5.0, 12.0, 12.0]
	for index in ends.size():
		tool.elevation = lifts[index]
		var at: Vector2 = ends[index]
		tool.hover(Vector3(at.x, bridge.get_terrain_height(at.x, at.y), at.y))
		if index > 0:
			check(tool._plan["problem"] == "", "section %d: %s" % [index, tool._plan["problem"]])
		tool.press(Vector3.ZERO, null)
		await frames(2)
	check(bridge.get_road_segment_count() >= count + 3, "raised sections built")
	check(bridge.get_elevated_spans().size() > 0, "raised spans reported")
	tool.cancel()
	_join_deck_from_ground(bridge, tool, centre)
	tool.cancel()
	await key(KEY_ESCAPE)
	main.camera.jump_to(centre, 220.0)
	await seconds(6.0)
	await shot("elevation_road")
	main.camera._target_pitch_offset = -0.15
	main.camera.jump_to(centre + Vector2(20, 0), 110.0)
	await seconds(5.0)
	await shot("elevation_side")
	main.camera._target_pitch_offset = 0.0
	var chunks: Array = main.render.get_map_road_chunks()
	var decks := chunks.filter(func(c: Dictionary) -> bool: return not c["bridge_arrays"].is_empty())
	check(not decks.is_empty(), "map bridges: %d chunks" % decks.size())
	if not decks.is_empty():
		var verts: PackedVector3Array = decks[0]["bridge_arrays"][Mesh.ARRAY_VERTEX]
		var at: Vector3 = decks[0]["origin"] + verts[verts.size() / 2]
		main.camera.jump_to(Vector2(at.x, at.z), 90.0)
		await seconds(6.0)
		await shot("elevation_map_bridge")
	TestWorlds.remove(path)


## At elevation 0 a road snapped to a raised one must meet its deck.
func _join_deck_from_ground(bridge: Node, tool: Node3D, centre: Vector2) -> void:
	tool.elevation = 0.0
	var on_deck := centre + Vector2(47, 0)
	var deck: float = bridge.get_terrain_height(centre.x + 25, centre.y) + 12.0
	_hover(bridge, tool, on_deck)
	tool.press(Vector3.ZERO, null)
	check(absf(tool._start_height - deck) < 3.0, "a road started on the deck leaves at its height: %.1f" % tool._start_height)
	tool.cancel()
	_hover(bridge, tool, on_deck + Vector2(0, -140))
	tool.press(Vector3.ZERO, null)
	_hover(bridge, tool, on_deck)
	check(tool._snap["kind"] == "road", "ground road snaps to the deck: %s" % tool._snap["kind"])
	check(tool._plan["raised"] and absf(tool._plan["heights"].y - deck) < 3.0,
		"its end meets the deck at %.1f m: %.1f" % [deck, tool._plan["heights"].y])
	check(tool._plan["problem"] == "", "the climb is allowed: %s" % tool._plan["problem"])
	var before: int = bridge.get_road_segment_count()
	var crossed: int = tool._plan["crossings"].size()
	tool.press(Vector3.ZERO, null)
	var added: int = bridge.get_road_segment_count() - before
	# One for the road, one for the split deck, two for each road crossed on the way.
	var expected: int = 2 + 2 * crossed
	check(added == expected, "the climb splits and joins the deck: %d of %d" % [added, expected])


func _hover(bridge: Node, tool: Node3D, at: Vector2) -> void:
	tool.hover(Vector3(at.x, bridge.get_terrain_height(at.x, at.y), at.y))
