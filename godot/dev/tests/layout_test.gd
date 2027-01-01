extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/layout_test.tscn
## Every panel must fit the window from 1280x720 to 3840x2160. Also takes close
## pictures of built roads.

const TestWorlds := preload("res://dev/test_worlds.gd")
const SIZES := [Vector2i(1280, 720), Vector2i(1920, 1080), Vector2i(2560, 1440), Vector2i(3440, 1440), Vector2i(3840, 2160)]

var main: Node3D


func run() -> void:
	Session.save_path = fresh_world("flat")
	main = preload("res://app/main.tscn").instantiate()
	add_child(main)
	await main.world_ready
	_add_ground()
	_build_roads()
	await seconds(0.6)
	for size: Vector2i in SIZES:
		set_window(size)
		await frames(6)
		var label := "%dx%d" % [size.x, size.y]
		check(get_viewport().get_texture().get_image().get_size() == size, "window is " + label)
		for tool_name: String in ["road", "terrain", "lake", "river", "trees"]:
			main.tools.use(tool_name)
			await frames(4)
			_check_inside(label + " " + tool_name)
			if size.y != 1080:
				await shot("layout_%s_%s" % [label, tool_name])
		await _check_editor(label)
		if size.y == 720:
			await _check_views()
			await _check_photo()
		await _check_overlays(label)
		main.ui.pause_menu.open()
		main.ui.pause_menu._show_settings(true)
		await frames(4)
		_check_inside(label + " settings")
		main.ui.pause_menu.close()
	await _check_bubble()
	var shown: int = main.ui._toolbar.get_child_count()
	var figures: int = main.ui._stats.get_child_count()
	UiRegistry.add_tool("dummy", {"icon": "plus", "title": "Dummy", "order": 50})
	UiRegistry.add_stat("dummy_stat", {"icon": "clock", "title": "Dummy", "order": 9,
		"value": func(_city: Node) -> String: return "7"})
	await frames(4)
	check(main.ui._toolbar.get_child_count() == shown + 1 and main.ui._stat_labels["dummy_stat"].text == "7",
		"a registered tool and statistic appear")
	UiRegistry.remove("dummy")
	UiRegistry.remove("dummy_stat")
	await frames(4)
	check(main.ui._toolbar.get_child_count() == shown and main.ui._stats.get_child_count() == figures, "and disappear")
	set_window(Vector2i(1920, 1080))
	main.tools.use("select")
	main.ui.visible = false
	await move_mouse(Vector2(5, 5))
	var views := {"junction": [Vector2(0, 0), 60.0, 0.5], "street": [Vector2(60, 2), 22.0, 1.3], "wide": [Vector2(0, 0), 500.0, 0.3]}
	for view: String in views:
		main.camera.jump_to(views[view][0], views[view][1], views[view][2])
		await seconds(0.3)
		await shot("roads_" + view)
	TestWorlds.remove(Session.save_path)


## Undo and redo: only while a tool is open, by mouse and by keys.
func _check_bubble() -> void:
	var bridge: Node = main.bridge
	main.tools.use("select")
	await frames(3)
	check(not main.ui._bubble.visible, "no bubble with nothing open")
	main.tools.use("road")
	await frames(3)
	check(main.ui._bubble.visible, "bubble shows with a tool open")
	var before: int = bridge.get_road_segment_count()
	main.tools.tools["select"].edit_roads("test road", func() -> void:
		bridge.add_road_segment(bridge.add_road_node(-100, 150), bridge.add_road_node(100, 150), true, 1))
	await frames(3)
	var built: int = bridge.get_road_segment_count()
	for round in 2:
		await click(center_of(main.ui._undo_button))
		await frames(3)
		check(bridge.get_road_segment_count() == before, "undo button removes the road")
		await click(center_of(main.ui._redo_button))
		await frames(3)
		check(bridge.get_road_segment_count() == built, "redo button brings it back")
	main.tools.use("select")
	await frames(2)
	await _history_key(KEY_Z, false)
	check(bridge.get_road_segment_count() == before, "Ctrl+Z undoes with no tool open")
	await _history_key(KEY_Z, true)
	check(bridge.get_road_segment_count() == built, "Ctrl+Shift+Z redoes")
	await _history_key(KEY_Z, false)
	await _history_key(KEY_Y, false)
	check(bridge.get_road_segment_count() == built, "Ctrl+Y redoes")
	await _history_key(KEY_Z, false)
	# Terrain redo repaints the recorded stroke.
	main.tools.use("terrain")
	var brush: Node3D = main.tools.tools["terrain"]
	var at := Vector3(150, bridge.get_terrain_height(150, 150), 150)
	var flat: float = at.y
	# Off the undo button, which covers the ground.
	await move_mouse(main.camera.unproject_position(at))
	brush.hover(at)
	brush.press(at, InputEventMouseButton.new())
	await seconds(0.5)
	brush.release()
	var shaped: float = bridge.get_terrain_height(150, 150)
	check(absf(shaped - flat) > 0.05, "the brush changes the ground")
	main.tools.undo()
	check(absf(bridge.get_terrain_height(150, 150) - flat) < 0.05, "terrain undo")
	main.tools.redo()
	check(absf(bridge.get_terrain_height(150, 150) - shaped) < 0.05, "terrain redo")
	main.tools.undo()


func _history_key(code: Key, shift: bool) -> void:
	for down: bool in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.ctrl_pressed = true
		event.shift_pressed = shift
		event.pressed = down
		Input.parse_input_event(event)
	await frames(3)


## The photo camera: by mouse, saves a picture, puts everything back.
func _check_photo() -> void:
	var camera: Camera3D = main.camera
	var environment := camera.get_world_3d().environment
	var before := [camera.global_transform, camera.fov, Quality.weather, main.fixed_hour,
		environment.tonemap_exposure, environment.fog_density, main.bridge.is_paused()]
	await click(center_of(main.ui._tool_buttons["photo"]))
	await frames(4)
	var mode: CanvasLayer = main.get_node_or_null("PhotoMode")
	check(mode != null and not main.ui.visible, "photo camera hides the interface")
	var window := Rect2(Vector2.ZERO, get_viewport().get_visible_rect().size)
	check(window.encloses(mode._panel.get_global_rect()), "photo panel fits")
	var start := camera.global_position
	await drag(Vector2(300, 300), Vector2(360, 330), MOUSE_BUTTON_LEFT)
	await drag(Vector2(300, 300), Vector2(340, 360), MOUSE_BUTTON_RIGHT)
	check(not camera.global_position.is_equal_approx(start), "photo camera moves by mouse")
	mode.hour = 23.0
	mode.darkness = 1.0
	mode.haze = 3.0
	mode.apply_look()
	await seconds(0.3)
	await shot("photo_night")
	await click(center_of(mode._save))
	await seconds(0.3)
	check(FileAccess.file_exists(mode.last_saved), "photo is saved")
	DirAccess.remove_absolute(mode.last_saved)
	await click(center_of(mode._close))
	await frames(4)
	var after := [camera.global_transform, camera.fov, Quality.weather, main.fixed_hour,
		environment.tonemap_exposure, environment.fog_density, main.bridge.is_paused()]
	check(main.ui.visible and str(after) == str(before), "leaving photo camera restores: %s / %s" % [before, after])


## Each map view alone, over the built roads.
func _check_views() -> void:
	main.tools.use("select")
	var menu: Control = main.ui._overlays
	await click(center_of(menu._toggle))
	await frames(3)
	for id: String in ["topography", "slope", "road_grade", "wind", "water_flow", "water_depth"]:
		await click(center_of(menu._buttons[id]))
		await seconds(0.5)
		check(menu._active.keys() == [id], "view %s shows alone" % id)
		_check_inside("view " + id)
		await shot("view_" + id)
		await click(center_of(menu._buttons[id]))
	await click(center_of(menu._toggle))
	check(main.world.get_node_or_null("WindArrows") == null, "views clean up")


## Statistics sit top right; the overlay list opens beside the tool rail.
func _check_overlays(label: String) -> void:
	var stats: Rect2 = main.ui._stats.get_parent().get_global_rect()
	check(stats.end.x > get_viewport().get_visible_rect().size.x - 30.0, label + " statistics are top right")
	var menu: Control = main.ui._overlays
	await click(center_of(menu._toggle))
	await frames(3)
	await click(center_of(menu._buttons["slope"]))
	await click(center_of(menu._buttons["contours"]))
	await frames(4)
	check(menu._active.size() == 2, label + " slope and contours show together")
	_check_inside(label + " overlays")
	await shot("overlay_" + label)
	await click(center_of(menu._buttons["slope"]))
	await click(center_of(menu._buttons["contours"]))
	await click(center_of(menu._toggle))
	check(menu._active.is_empty(), label + " overlays switch off")


## The road type editor, opened with the mouse.
func _check_editor(label: String) -> void:
	main.tools.use("road")
	await frames(3)
	await click(center_of(_button("Edit this road type")))
	await frames(4)
	var editor: Control = main.ui._panels[0]
	check(editor.visible, label + " edit button opens the editor")
	_check_inside(label + " road type editor")
	await shot("editor_" + label)
	var before: int = main.bridge.get_road_profiles().size()
	await click(center_of(editor._save))
	await frames(3)
	check(editor._confirm.visible, label + " saving a type with roads built asks first")
	_check_inside(label + " update question")
	await click(center_of(editor._confirm.get_child(1).get_child(2)))
	await frames(2)
	await click(center_of(editor._add))
	await frames(4)
	check(main.bridge.get_road_profiles().size() == before + 1, label + " save as new adds a type")
	await click(center_of(_button("Delete this road type")))
	await frames(4)
	check(main.bridge.get_road_profiles().size() == before, label + " the unused copy is deleted")


func _button(tooltip: String) -> Control:
	return main.ui.find_children("*", "Button", true, false).filter(
		func(button: Button) -> bool: return button.tooltip_text == tooltip)[0]


func _scrolled(control: Control) -> bool:
	var parent := control.get_parent()
	while parent != null and not parent is ScrollContainer:
		parent = parent.get_parent()
	return parent != null


func _check_inside(what: String) -> void:
	var screen := get_viewport().get_visible_rect()
	var outside := PackedStringArray()
	for control: Control in main.ui.find_children("*", "Control", true, false):
		if control.is_visible_in_tree() and not screen.grow(1.0).encloses(control.get_global_rect()) \
				and not _scrolled(control):
			outside.append("%s %s" % [control.get_class(), control.get_global_rect()])
	check(outside.is_empty(), "%s fits %s" % [what, ", ".join(outside.slice(0, 3))])


func _add_ground() -> void:
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(4000, 4000)
	var grass := StandardMaterial3D.new()
	grass.albedo_color = Color(0.20, 0.27, 0.12)
	plane.material = grass
	ground.mesh = plane
	ground.position.y = main.bridge.get_terrain_height(0, 0) - 0.05
	main.world.add_child(ground)


func _build_roads() -> void:
	var bridge: Node = main.bridge
	var ends := []
	for spot: Vector2 in [Vector2(-300, 0), Vector2(300, 0), Vector2(0, -250), Vector2(0, 250), Vector2(-250, -200), Vector2(280, -180)]:
		ends.append(bridge.add_road_node(spot.x, spot.y))
	bridge.add_road_segment(ends[0], ends[1], true, 1)
	bridge.add_road_segment(ends[2], ends[3], true, 0)
	bridge.add_road_segment_quadratic(ends[4], ends[5], 20, -60, true, 2)
