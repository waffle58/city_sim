extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/tools_test.tscn
## Drives every tool on a flat world with synthetic mouse and key events.

const TestWorlds := preload("res://dev/test_worlds.gd")

var main: Node3D
var bridge: Node
var tools: Node3D


func at(x: float, z: float) -> Vector2:
	return main.camera.unproject_position(Vector3(x, bridge.get_terrain_height(x, z), z))


func counts() -> Vector2i:
	return Vector2i(bridge.get_road_node_count(), bridge.get_road_segment_count())


func run() -> void:
	Session.save_path = fresh_world("flat")
	main = preload("res://app/main.tscn").instantiate()
	add_child(main)
	await main.world_ready
	bridge = main.bridge
	tools = main.tools
	main.camera.jump_to(Vector2.ZERO, 420.0)
	main.camera._target_pitch_offset = 20.0
	await seconds(0.8)
	await _roads()
	await _road_types()
	await _select()
	await _bulldoze()
	await _terrain()
	await _shell()
	main._played_unsaved = 1000.0
	main.ui.pause_menu.open()
	main.ui.pause_menu._leave(false)
	check(main.ui.pause_menu._quit.visible, "leaving with changes asks first")
	await shot("pause_leave")
	main.ui.pause_menu.close()
	check(main.save_city(), "city saves")
	TestWorlds.remove(Session.save_path)


func _roads() -> void:
	await key(KEY_R)
	var road: Node3D = tools.tools["road"]
	check(tools.active_name == "road", "R activates the road tool")
	await click(at(-100, 0))
	await move_mouse(at(99, 1))
	check(road._snap["kind"] == "angle" and absf(road._cursor.y) < 0.05, "angle snap straightens the road")
	check(is_equal_approx(fposmod(road._plan["length"], 5.0), 0.0) or fposmod(road._plan["length"], 5.0) > 4.99, "length snaps to 5 m")
	await shot("tool_road_straight")
	await click(at(99, 1))
	check(counts() == Vector2i(2, 1), "straight road built: %s" % counts())
	await click(at(99, 1), MOUSE_BUTTON_RIGHT)
	check(road.start_node == -1, "right click ends the chain")

	# A curve crossing the first road makes a junction.
	road.set_mode(road.Mode.CURVE)
	await click(at(-40, -80))
	await click(at(-40, 40))
	await move_mouse(at(60, 70))
	check(road._plan["crossings"].size() == 1, "preview finds the crossing")
	await shot("tool_road_curve")
	await click(at(60, 70))
	check(counts() == Vector2i(5, 4), "curve splits the road it crosses: %s" % counts())
	await key(KEY_ESCAPE)
	await key(KEY_Z, true)
	check(counts() == Vector2i(2, 1), "undo removes the curve and heals the split: %s" % counts())

	# A cancelled start on a road heals the split too.
	await click(at(20, 0))
	check(road.start_node >= 0 and counts().x == 3, "start on a road splits it")
	await key(KEY_ESCAPE)
	check(counts() == Vector2i(2, 1), "escape rejoins it: %s" % counts())

	road.set_mode(road.Mode.CUBIC)
	for stop: Vector2 in [Vector2(-90, 60), Vector2(-40, 15), Vector2(20, 70), Vector2(80, 40)]:
		await click(at(stop.x, stop.y))
	check(bridge.get_road_segment_count() == 2, "double curve built: %s" % counts())
	await key(KEY_ESCAPE)

	road.set_mode(road.Mode.FREEFORM)
	road.set_profile(1)
	await click(at(99, 0))
	check(road._snap["kind"] in ["node", "angle"], "start joins the road end")
	for stop: Vector2 in [Vector2(140, -30), Vector2(150, -80), Vector2(110, -120)]:
		await click(at(stop.x, stop.y))
	await move_mouse(at(50, -125))
	await shot("tool_road_freeform")
	check(bridge.get_road_segment_count() == 5, "continuous sections chain: %d" % bridge.get_road_segment_count())
	await key(KEY_ESCAPE)
	road.set_option("snap_to_grid", true)
	await move_mouse(at(3, -51))
	check(road._cursor == Vector2(0, -50), "grid snap: %s" % road._cursor)
	await shot("tool_road_grid")
	road.set_option("snap_to_grid", false)
	# Too short is refused.
	var before := counts()
	await click(at(0, -50))
	await click(at(2, -50))
	check(bridge.get_road_segment_count() == before.y, "too short is refused")
	await key(KEY_ESCAPE)
	check(counts() == before, "nothing is left behind: %s %s" % [before, counts()])
	await _road_aids(road)
	_stacked_roads(road)


## Guides run on from dead ends; curve handles hold the joined road's tangent.
func _road_aids(road: Node3D) -> void:
	road.set_mode(road.Mode.STRAIGHT)
	var end: Dictionary = road._aids._dead_ends()[0]
	var origin: Vector2 = end["origin"]
	var direction: Vector2 = end["direction"]
	var on_line := origin + direction * 40.0
	var near := on_line + direction.orthogonal() * 2.0
	await move_mouse(at(near.x, near.y))
	check(road._snap["kind"] == "guide" and road._cursor.distance_to(on_line) < 0.5,
		"cursor snaps to the guide: %s %s" % [road._snap["kind"], road._cursor])
	await shot("tool_road_guide")
	road.set_option("snap_to_angles", false)
	await move_mouse(at(near.x, near.y))
	check(road._snap["kind"] == "", "guides can be switched off: %s" % road._snap["kind"])
	road.set_option("snap_to_angles", true)

	road.set_mode(road.Mode.CURVE)
	await click(at(origin.x, origin.y))
	var handle := origin + direction.rotated(deg_to_rad(6.0)) * 40.0
	await move_mouse(at(handle.x, handle.y))
	check(road._snap["kind"] == "tangent" and absf(direction.angle_to(road._cursor - origin)) < 0.01,
		"curve handle holds the tangent: %s" % road._snap["kind"])
	await shot("tool_road_tangent")
	handle = origin + direction.rotated(deg_to_rad(35.0)) * 40.0
	await move_mouse(at(handle.x, handle.y))
	check(road._snap["kind"] != "tangent", "a handle well off the tangent stays free")
	await key(KEY_ESCAPE)
	# A curve ending on that road end, its handle a little off line.
	await click(at(origin.x - 90.0, origin.y + 40.0))
	await click(at(origin.x - 60.0, origin.y + 6.0))
	await move_mouse(at(origin.x, origin.y))
	check(road._plan.has("tangent") and absf(road._plan["end_direction"].angle_to(-direction)) < 0.1,
		"curve arrives in line: %s %s" % [road._plan.get("end_direction"), road._plan["problem"]])
	await shot("tool_road_arrive")
	await key(KEY_ESCAPE)
	road.set_mode(road.Mode.STRAIGHT)


## Building and undoing leave roads far above or below the new one alone.
func _stacked_roads(road: Node3D) -> void:
	while road.cancel():
		pass
	road.set_option("snap_to_grid", true)
	var token: int = bridge.snapshot_roads()
	var ground: float = bridge.get_terrain_height(0, 200)
	var node := func(x: float, z: float) -> int: return bridge.add_road_node(x, z)
	# A deck and a ground road over the same spot, where the new road crosses.
	bridge.add_elevated_road(node.call(-90, 170), node.call(90, 230), 0, 0, Vector2.ZERO, Vector2.ZERO, Vector2(ground + 9, ground + 9))
	bridge.add_road_segment(node.call(-60, 200), node.call(60, 200), true, 0)
	road.set_mode(road.Mode.STRAIGHT)
	road.set_profile(0)
	var before := counts()
	var build := func(from: Vector2, to: Vector2, lift: float) -> void:
		road.elevation = lift
		for stop: Vector2 in [from, to]:
			road.hover(Vector3(stop.x, ground, stop.y))
			road.press(Vector3.ZERO, null)
		check(road._plan.get("problem", "") == "", "stacked road: %s" % road._plan.get("problem", ""))
		road.cancel()
		road.elevation = 0.0
	build.call(Vector2(0, 150), Vector2(0, 250), 0.0)
	var built := counts()
	check(built == before + Vector2i(3, 3), "only the road on the ground is cut: %s to %s" % [before, built])
	tools.undo()
	check(counts() == before, "undo heals it: %s to %s" % [before, counts()])
	tools.redo()
	check(counts() == built, "redo builds it again: %s to %s" % [built, counts()])
	tools.undo()
	check(counts() == before, "undo after redo: %s to %s" % [before, counts()])
	road.set_option("snap_to_grid", false)
	bridge.restore_roads(token)


func _road_types() -> void:
	await key(KEY_R)
	var road: Node3D = tools.tools["road"]
	var editor: Control = main.ui.find_children("*", "PanelContainer", true, false).filter(
		func(panel: Control) -> bool: return panel.has_method("delete_selected"))[0]
	editor.show()
	await frames(2)
	await click(center_of(editor._name))
	await type_text("rural b")
	check(tools.active_name == "road", "typing does not trigger shortcuts")
	editor._sidewalk.value = 0.0
	await frames(2)
	await shot("ui_road_type")
	editor.create()
	check(road.profile_id >= 4 and road.profile()["name"] == "rural b", "new road type is created and chosen")
	editor.delete_selected()
	check(road.profile_id == 0 and bridge.get_road_profiles().size() == 4, "unused type is deleted")


func _select() -> void:
	await key(KEY_V)
	var select: Node3D = tools.tools["select"]
	await click(at(0, 0))
	check(select.selection.size() == 1 and select.selection[0]["kind"] == "segment", "click selects a road")
	await shot("tool_select_road")
	var id: int = select.selection[0]["id"]
	await drag(at(0, 0), at(0, 25))
	var controls: PackedVector2Array = bridge.get_road_segment_curve_controls(id)
	check(controls.size() == 1 and controls[0].y > 20.0, "dragging bends the road: %s" % controls)
	await shot("tool_select_handles")
	await key(KEY_Z, true)
	controls = bridge.get_road_segment_curve_controls(id)
	check(absf(controls[0].y) < 0.5, "undo straightens it: %s" % controls)
	await click(at(-100, 0))
	check(select.selection.size() == 1 and select.selection[0]["kind"] == "node", "click selects a junction")
	var node: int = select.selection[0]["id"]
	await drag(at(-100, 0), at(-120, -30))
	var moved: Vector2 = select._node_positions()[node]
	check(moved.distance_to(Vector2(-120, -30)) < 4.0, "dragging moves it: %s" % moved)
	await key(KEY_Z, true)
	check(select._node_positions()[node].distance_to(Vector2(-100, 0)) < 1.0, "undo moves it back: %s" % select._node_positions()[node])


func _bulldoze() -> void:
	await key(KEY_B)
	var before: int = bridge.get_road_segment_count()
	await move_mouse(at(0, 0))
	await shot("tool_bulldoze")
	await click(at(0, 0))
	check(bridge.get_road_segment_count() == before - 1, "bulldozer removes one road")
	await key(KEY_Z, true)
	check(bridge.get_road_segment_count() == before, "undo brings it back")
	var overlay: Control = main.ui.dev_overlay
	overlay._show_paths(true)
	var paths: MeshInstance3D = overlay._paths
	await key(KEY_V)
	await click(at(0, 0))
	await key(KEY_DELETE)
	check(bridge.get_road_segment_count() == before - 1, "delete key removes the selected road")
	await key(KEY_Z, true)
	check(bridge.get_road_segment_count() == before, "undo brings the selection back")
	check(overlay._paths != paths, "debug paths follow road edits")
	overlay._show_paths(false)
	await click(at(0, 0))
	var revision: int = bridge.get_roads_revision()
	tools.active.set_profile(1)
	check(bridge.get_roads_revision() != revision, "selected road changes type")
	await key(KEY_Z, true)
	check(bridge.get_road_segment_count() == before, "undo restores the type")
	await key(KEY_B)
	await move_mouse(at(0, 0))
	await click(at(0, 0))
	await click(at(-20, -160))
	check(bridge.get_road_segment_count() == before - 1, "empty ground removes nothing")
	await key(KEY_Z, true)
	await _bulldoze_others()


func _bulldoze_others() -> void:
	await key(KEY_R)
	var road: Node3D = tools.tools["road"]
	road.set_mode(road.Mode.STRAIGHT)
	await click(at(0, 0))
	await click(at(0, 90))
	await click(at(0, 90), MOUSE_BUTTON_RIGHT)
	await key(KEY_B)
	var before: int = bridge.get_road_segment_count()
	var buffer: PackedFloat32Array = bridge.get_road_nodes_buffer()
	var stride: int = buffer.size() / bridge.get_road_node_count()
	var junction := Vector2.INF
	for i in range(0, buffer.size(), stride):
		var spot := Vector2(buffer[i], buffer[i + 1])
		var node: Dictionary = bridge.pick_road_node(spot.x, spot.y, 1.0)
		if not node.is_empty() and bridge.get_road_tangents_at_node(node["id"]).size() > 2:
			junction = spot
	check(junction != Vector2.INF, "the city has a junction")
	if junction != Vector2.INF:
		await move_mouse(at(junction.x, junction.y))
		await shot("tool_bulldoze_junction")
		await click(at(junction.x, junction.y))
		check(bridge.get_road_segment_count() <= before - 3, "a click on a junction removes its roads")
		check(main.ui._bubble.visible, "undo can be clicked")
		await key(KEY_V)
		check(main.ui._bubble.visible, "also with the select tool")
		main.ui._undo_button.pressed.emit()
		check(bridge.get_road_segment_count() == before, "the undo button brings the junction back")
		await key(KEY_B)
	var river: int = bridge.create_river(PackedVector2Array([Vector2(-60, -150), Vector2(60, -150)]), 10.0, 2.0, -1)
	check(river >= 0, "a river to remove")
	await frames(3)
	await move_mouse(at(0, -150))
	await shot("tool_bulldoze_river")
	await click(at(0, -150))
	check(bridge.get_river(river).is_empty(), "bulldozer fills in a river")
	await key(KEY_Z, true)
	check(not bridge.get_river(river).is_empty(), "undo digs it again")
	await key(KEY_Y, true)
	check(bridge.get_river(river).is_empty(), "redo fills it in")
	bridge.begin_terrain_stroke(9000)
	for i in 6:
		bridge.apply_terrain_brush_sweep(9000, 0.0, -150.0, 1.0, -150.0, 30.0, 1.5, 1, 0.0)
	bridge.finish_terrain_stroke(9000)
	var probe: Dictionary = bridge.probe_lake(0.0, -150.0)
	check(probe["ok"] and bridge.create_lake(0.0, -150.0, probe["max_y"] - 0.5) >= 0, "a lake to remove")
	await frames(3)
	await move_mouse(at(0, -150))
	await click(at(0, -150))
	check(bridge.get_lake_at(0.0, -150.0) < 0, "bulldozer removes a lake")
	await key(KEY_Z, true)
	check(bridge.get_lake_at(0.0, -150.0) >= 0, "undo fills it again")
	await key(KEY_Y, true)
	bridge.undo_terrain_stroke(9000)
	check(bridge.get_road_segment_count() == before, "the roads are as before")


func _terrain() -> void:
	await key(KEY_T)
	var terrain: Node3D = tools.tools["terrain"]
	terrain.set_option("radius", 30.0)
	var spot := Vector2(-40, 20)
	var before: float = bridge.get_terrain_height(spot.x, spot.y)
	for mode in 5:
		terrain.set_option("mode", mode)
		terrain.set_option("show_contours", mode == terrain.Mode.RAISE)
		terrain.set_option("level_height", before + 6.0)
		if mode == terrain.Mode.SMOOTH or mode == terrain.Mode.FLATTEN:
			# They need uneven ground to have anything to do.
			terrain.set_option("mode", terrain.Mode.RAISE)
			terrain.set_option("radius", 10.0)
			await drag(at(spot.x + 8, spot.y), at(spot.x + 9, spot.y), MOUSE_BUTTON_LEFT, 60)
			terrain.set_option("radius", 30.0)
			terrain.set_option("mode", mode)
		var probe := Vector2(spot.x + (8 if mode == terrain.Mode.SMOOTH else 15), spot.y)
		var start: float = bridge.get_terrain_height(probe.x, probe.y)
		await move_mouse(at(spot.x, spot.y))
		await mouse_button(MOUSE_BUTTON_LEFT, true, at(spot.x, spot.y))
		await seconds(0.5)
		await mouse_button(MOUSE_BUTTON_LEFT, false, at(spot.x, spot.y))
		var change: float = bridge.get_terrain_height(probe.x, probe.y) - start
		check(absf(change) > 0.2, "%s changes the ground by %.2f m" % [terrain.MODE_NAMES[mode], change])
		if mode == terrain.Mode.RAISE:
			check(change > 0.0, "raise goes up")
			await shot("tool_terrain")
		if mode == terrain.Mode.LOWER:
			check(change < 0.0, "lower goes down")
		await key(KEY_Z, true)
		check(absf(bridge.get_terrain_height(probe.x, probe.y) - start) < 0.01, "undo restores it")
		if mode == terrain.Mode.SMOOTH or mode == terrain.Mode.FLATTEN:
			await key(KEY_Z, true)
	check(absf(bridge.get_terrain_height(spot.x, spot.y) - before) < 0.01, "all strokes undone")


func _shell() -> void:
	await key(KEY_V)
	await key(KEY_SPACE)
	check(bridge.is_paused(), "space pauses")
	await key(KEY_3)
	check(not bridge.is_paused() and bridge.get_speed() == 4.0, "3 runs at the fastest speed")
	await key(KEY_F3)
	main.bridge.spawn_civs_at_road(20)
	await seconds(0.6)
	check(bridge.get_civ_count() > 0, "citizens spawn")
	await shot("ui_developer")
	await key(KEY_F3)
	await key(KEY_ESCAPE)
	await frames(2)
	check(main.ui.pause_menu.visible and bridge.is_paused(), "escape opens the menu and pauses")
	await key(KEY_R)
	check(tools.active_name == "select", "tool keys are off in the menu")
	await shot("ui_pause")
	main.ui.pause_menu._show_settings(true)
	await frames(2)
	await shot("ui_settings")
	await key(KEY_ESCAPE)
	await key(KEY_ESCAPE)
	check(not main.ui.pause_menu.visible and bridge.get_speed() == 4.0 and not bridge.is_paused(), "escape closes it and resumes")
