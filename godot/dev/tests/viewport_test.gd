extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/viewport_test.tscn
## The interface at the sizes of the editor's embedded Game view, and while the
## window is being resized: every screen and tool panel stays on screen and no
## two panels overlap. Pictures: captures/tests/view_<size>_<screen>.png.

const TestWorlds := preload("res://dev/test_worlds.gd")
const SIZES := [Vector2i(1536, 864), Vector2i(1600, 820), Vector2i(1280, 650), Vector2i(1920, 1080), Vector2i(1000, 760), Vector2i(800, 900)]
const TOOLS := ["select", "road", "terrain", "lake", "river", "trees", "bulldoze"]

## What the editor's floating game window adds around the game on Windows: its
## title bar and toolbar above, its borders on both sides. Measured in 4.7.2.
const EDITOR_ABOVE := 74
const EDITOR_SIDES := 28

var label := ""


func run() -> void:
	var world := fresh_world("flat")
	await _check_larger_than_screen()
	await _check_menu()
	Session.save_path = world
	var main: Node3D = preload("res://app/main.tscn").instantiate()
	add_child(main)
	await main.world_ready
	for size: Vector2i in SIZES:
		await _resize(size)
		await _check_city(main)
	# A window dragged by its corner, with the widest panels open.
	main.tools.use("road")
	await click(center_of(main.ui._options["road"]._cards.get_child(0)))
	main.ui._panels[0].open_edit(main.tools.tools["road"].profile())
	# Off every panel, so that the pointer's own readout is out of the way.
	await move_mouse(Vector2(900, 200))
	for step in 24:
		var share := 0.5 + 0.5 * cos(TAU * step / 24.0)
		set_window(Vector2i(roundi(lerpf(1000, 1920, share)), roundi(lerpf(600, 1080, share))))
		await frames(4)
		label = "resizing %s" % get_window().size
		_check_panels(main.ui._root, "road type editor", step % 6 != 0)
	main.queue_free()
	await frames(3)
	TestWorlds.remove(world)


## The editor centres the game on the screen at the project's window size, with
## its own frame around it, and never shrinks that to the screen. Judged on the
## baseline 1920x1080 screen with a taskbar.
func _check_larger_than_screen() -> void:
	var start := Vector2i(
		ProjectSettings.get_setting("display/window/size/window_width_override"),
		ProjectSettings.get_setting("display/window/size/window_height_override"))
	check(_fits_in_editor(start), "editor game window %s is on screen with its frame" % start)
	check(not _fits_in_editor(Vector2i(1920, 1080)), "a game window as large as the screen is caught")


func _fits_in_editor(size: Vector2i) -> bool:
	var usable := Vector2i(1920, 1032)
	return size.x + EDITOR_SIDES <= usable.x and (usable.y - size.y) / 2 >= EDITOR_ABOVE


func _resize(size: Vector2i) -> void:
	set_window(size)
	await frames(8)
	label = "%dx%d" % [size.x, size.y]


func _check_menu() -> void:
	var menu: Control = preload("res://app/menu.tscn").instantiate()
	add_child(menu)
	# The menu applies the player's window mode; the test needs its own.
	for size: Vector2i in SIZES:
		await _resize(size)
		for screen: String in ["title", "new", "flat", "heightmap", "load", "settings"]:
			match screen:
				"title": menu.show_title()
				"load": menu.show_load()
				"settings": menu.show_settings()
				_:
					menu._terrain = ["new", "flat", "heightmap"].find(screen)
					menu.show_new()
			await frames(5)
			_check_panels(menu, screen)
			if screen != "flat":
				await shot("view_%s_menu_%s" % [label, screen])
	menu.queue_free()
	await frames(3)


func _check_city(main: Node3D) -> void:
	var ui: CanvasLayer = main.ui
	for tool_name: String in TOOLS:
		main.tools.use(tool_name)
		await frames(5)
		_check_panels(ui._root, tool_name)
		await shot("view_%s_%s" % [label, tool_name])
	main.tools.use("road")
	ui._panels[0].open_edit(main.tools.tools["road"].profile())
	await frames(5)
	_check_panels(ui._root, "road type editor")
	await shot("view_%s_editor" % label)
	ui._panels[0].hide()
	main.tools.use("select")
	await click(center_of(ui._overlays._toggle))
	await click(center_of(ui._overlays._buttons["slope"]))
	await frames(4)
	_check_panels(ui._root, "map views")
	await shot("view_%s_views" % label)
	await click(center_of(ui._overlays._buttons["slope"]))
	await click(center_of(ui._overlays._toggle))
	ui.pause_menu.open()
	await frames(3)
	_check_panels(ui.pause_menu, "pause menu")
	ui.pause_menu._show_settings(true)
	await frames(3)
	_check_panels(ui.pause_menu, "pause settings")
	await shot("view_%s_pause" % label)
	ui.pause_menu.close()


## Panels inside the window, and none over another. Nested ones belong together.
func _check_panels(root: Node, what: String, quiet := false) -> void:
	var screen := get_viewport().get_visible_rect().grow(1.0)
	var faults := PackedStringArray()
	var panels: Array[Control] = []
	for control: Control in root.find_children("*", "Control", true, false):
		if not control.is_visible_in_tree() or control.modulate.a == 0.0 or _scrolled(control):
			continue
		if not screen.encloses(control.get_global_rect()) and not control is TextureRect:
			faults.append("%s outside %s" % [_name(control), control.get_global_rect()])
		if control is PanelContainer and not panels.any(func(other: Control) -> bool: return other.is_ancestor_of(control)):
			panels.append(control)
	for i in panels.size():
		for j in i:
			if panels[i].get_global_rect().grow(-1.0).intersects(panels[j].get_global_rect()):
				faults.append("%s %s over %s %s" % [_name(panels[i]), panels[i].get_global_rect(), _name(panels[j]), panels[j].get_global_rect()])
	if not quiet or not faults.is_empty():
		check(faults.is_empty(), "%s %s  %s" % [label, what, "; ".join(faults.slice(0, 3))])


func _name(control: Control) -> String:
	var script: Script = control.get_script()
	return script.resource_path.get_file() if script != null else "%s %s" % [control.get_class(), control.theme_type_variation]


func _scrolled(control: Control) -> bool:
	var parent := control.get_parent()
	while parent != null and not parent is ScrollContainer:
		parent = parent.get_parent()
	return parent != null
