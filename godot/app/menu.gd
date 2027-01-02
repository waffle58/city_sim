extends Control
## Front end over the map of Cape Flattery: the title screen, and separate screens
## to create a city, load or delete one, and change settings.

const Kit := preload("res://ui/ui_kit.gd")
const Session := preload("res://app/session.gd")
const Saves := preload("res://app/saves.gd")
const MAP := preload("res://ui/images/cape_flattery_map.webp")
## The part of the title map holding the cape, for the preview on the new city screen.
const MAP_PREVIEW := Rect2(840, 0, 1440, 1440)
const SettingsPanel := preload("res://ui/settings_panel.gd")
const HeightmapForm := preload("res://ui/heightmap_form.gd")
const GAME_SCENE := "res://app/main.tscn"

const PRESET_PLAYABLE_M := 40000.0
const TERRAIN_CHOICES := [
	["Cape Flattery", "The north-west tip of Washington: sea cliffs, rainforest, Ozette Lake and the Hoko River. 40 km to build on."],
	["Flat plain", "Level, dry ground for trying out roads and layouts."],
	["Your heightmap", "Import a greyscale image or elevation file."],
]

var importer := MapImporter.new()
var page_title: Label
var page: VBoxContainer
var status: Label

var _terrain := 0
var _name_input: LineEdit
var _playable: SpinBox
var _heightmap: Control
var _selected_save := ""
var _screen: MarginContainer
var _preview: VBoxContainer
var _shade: ColorRect

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	Quality.apply_window()
	recover_saves()
	var map := TextureRect.new()
	map.texture = MAP
	map.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	map.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
	map.mouse_filter = MOUSE_FILTER_IGNORE
	map.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(map)
	# The map is the title screen's picture; the other screens push it back.
	_shade = ColorRect.new()
	_shade.color = Color(0.04, 0.08, 0.12, 0.6)
	_shade.mouse_filter = MOUSE_FILTER_IGNORE
	_shade.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(_shade)
	_screen = Kit.margin(Control.new(), 48)
	_screen.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(_screen)
	show_title()


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("ui_cancel"):
		show_title()


func _clear_screen() -> void:
	for child in _screen.get_children():
		_screen.remove_child(child)
		child.queue_free()
	page_title = null
	_shade.show()
	status = Kit.wrapped("")
	status.add_theme_color_override("font_color", Color(1.0, 0.78, 0.45))


## A frosted panel holding a column.
func _panel(into: Control, width: float) -> VBoxContainer:
	var panel := PanelContainer.new()
	panel.custom_minimum_size.x = width
	Kit.glass(panel)
	into.add_child(panel)
	var body := VBoxContainer.new()
	body.add_theme_constant_override("separation", 12)
	panel.add_child(Kit.margin(body, 12))
	return body


## A panel headed by Back and the screen's name; content goes into `page`.
func _headed_panel(into: Control, width: float, title: String) -> void:
	var body := _panel(into, width)
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 14)
	body.add_child(head)
	head.add_child(Kit.button("Back", show_title))
	page_title = Kit.label(title, "Heading")
	head.add_child(page_title)
	page = VBoxContainer.new()
	page.size_flags_vertical = SIZE_EXPAND_FILL
	page.add_theme_constant_override("separation", 10)
	body.add_child(page)
	body.add_child(status)


func show_title() -> void:
	_clear_screen()
	_shade.hide()
	var root := Control.new()
	root.mouse_filter = MOUSE_FILTER_IGNORE
	_screen.add_child(root)
	var column := VBoxContainer.new()
	column.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE)
	column.alignment = BoxContainer.ALIGNMENT_CENTER
	column.offset_left = 48
	column.offset_right = 348
	root.add_child(column)
	page = _panel(column, 300)
	var title := Kit.label("City Sim", "Title")
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	page.add_child(title)
	var entries := [["New city", show_new, "PrimaryButton"], ["Load city", show_load, ""],
			["Settings", show_settings, ""], ["Quit", get_tree().quit, ""]]
	# The city saved most recently, which autosaves keep up to date while playing.
	var saves := list_saves()
	if not saves.is_empty():
		var last: String = saves[0]["name"]
		entries[0][2] = ""
		entries.push_front(["Continue", open_save.bind(last), "PrimaryButton"])
	for entry: Array in entries:
		var item := Kit.button(entry[0], entry[1], entry[2])
		item.custom_minimum_size.y = 42
		page.add_child(item)
		if entry[0] == "Continue":
			var city := Kit.label(saves[0]["name"], "Caption")
			city.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
			city.clip_text = true
			page.add_child(city)
	var credit := Kit.label("Map data: (c) OpenStreetMap contributors, USGS, NOAA, ESA WorldCover, Meta/WRI canopy height (CC BY 4.0)", "Caption")
	credit.add_theme_color_override("font_shadow_color", Color(0, 0, 0, 0.8))
	credit.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT)
	credit.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	credit.grow_vertical = Control.GROW_DIRECTION_BEGIN
	root.add_child(credit)


## World creation: choices on the left, what will be built on the right.
func show_new() -> void:
	_clear_screen()
	var columns := HBoxContainer.new()
	columns.add_theme_constant_override("separation", 24)
	_screen.add_child(columns)
	_headed_panel(columns, 420, "New city")
	var cards := VBoxContainer.new()
	cards.add_theme_constant_override("separation", 6)
	page.add_child(cards)
	for index in TERRAIN_CHOICES.size():
		cards.add_child(_terrain_card(index))
	_name_input = LineEdit.new()
	_name_input.max_length = 48
	_name_input.placeholder_text = "City name"
	page.add_child(Kit.row("Name", _name_input, 110))
	_playable = Kit.spin(1.0, 40.0, 1.0, 20.0, " km")
	_heightmap = null
	if _terrain == 0:
		_name_input.text = _free_name("Cape Flattery")
	else:
		page.add_child(Kit.row("Buildable width", _playable, 110))
	var gap := Control.new()
	gap.size_flags_vertical = SIZE_EXPAND_FILL
	page.add_child(gap)
	var create := Kit.button("Create city", create_city, "PrimaryButton")
	create.custom_minimum_size.y = 46
	page.add_child(create)

	if _terrain == 1:
		return
	_preview = _panel(columns, 0)
	_preview.get_parent().get_parent().size_flags_horizontal = SIZE_EXPAND_FILL
	if _terrain == 2:
		_heightmap = HeightmapForm.new()
		_heightmap.size_flags_vertical = SIZE_EXPAND_FILL
		_heightmap.setup(importer, _playable)
		_heightmap.message.connect(func(text: String) -> void: status.text = text)
		_preview.add_child(_heightmap)
		return
	_preview.add_child(Kit.label("Cape Flattery, Washington", "Heading"))
	_preview.add_child(_map_picture())
	_preview.add_child(Kit.wrapped("40 km to build on  |  Pacific coast and the Strait of Juan de Fuca  |  Existing roads, rivers and lakes"))


func _map_picture() -> Control:
	var region := AtlasTexture.new()
	region.atlas = MAP
	region.region = MAP_PREVIEW
	var picture := TextureRect.new()
	picture.texture = region
	picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	picture.size_flags_vertical = SIZE_EXPAND_FILL
	return picture


func _terrain_card(index: int) -> Button:
	var card := Button.new()
	card.toggle_mode = true
	card.button_pressed = index == _terrain
	card.theme_type_variation = "SaveRow"
	card.custom_minimum_size.y = 84
	card.size_flags_horizontal = SIZE_EXPAND_FILL
	card.pressed.connect(func() -> void:
		_terrain = index
		show_new.call_deferred())
	var text := VBoxContainer.new()
	text.mouse_filter = MOUSE_FILTER_IGNORE
	text.add_child(Kit.label(TERRAIN_CHOICES[index][0], "Value"))
	var note := Kit.wrapped(TERRAIN_CHOICES[index][1])
	if index == _terrain:
		note.add_theme_color_override("font_color", Color(0.9, 0.95, 1.0))
	text.add_child(note)
	var inset := Kit.margin(text, 10)
	inset.mouse_filter = MOUSE_FILTER_IGNORE
	inset.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	card.add_child(inset)
	return card


## Saved cities: the list on the left, the chosen one's details on the right.
func show_load() -> void:
	_clear_screen()
	_selected_save = ""
	var centre := CenterContainer.new()
	_screen.add_child(centre)
	_headed_panel(centre, 860, "Load city")
	page.custom_minimum_size.y = 460
	var saves := list_saves()
	if saves.is_empty():
		page.add_child(Kit.wrapped("No saved cities yet. Go back and start a new one."))
		return
	var columns := HBoxContainer.new()
	columns.size_flags_vertical = SIZE_EXPAND_FILL
	columns.add_theme_constant_override("separation", 20)
	page.add_child(columns)
	var scroll := ScrollContainer.new()
	scroll.size_flags_horizontal = SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	columns.add_child(scroll)
	var rows := VBoxContainer.new()
	rows.size_flags_horizontal = SIZE_EXPAND_FILL
	rows.add_theme_constant_override("separation", 6)
	scroll.add_child(rows)
	var details := VBoxContainer.new()
	details.custom_minimum_size.x = 300
	details.add_theme_constant_override("separation", 10)
	columns.add_child(details)
	var chosen := Kit.wrapped("", "Heading")
	var saved := Kit.wrapped("Choose a city. Double-click one to open it.")
	details.add_child(chosen)
	details.add_child(saved)
	var gap := Control.new()
	gap.size_flags_vertical = SIZE_EXPAND_FILL
	details.add_child(gap)
	var open := Kit.button("Open", func() -> void: _with_selection(open_save), "PrimaryButton")
	open.custom_minimum_size.y = 46
	details.add_child(open)
	details.add_child(Kit.button("Rename", func() -> void: _with_selection(_ask_rename)))
	details.add_child(Kit.button("Delete", func() -> void: _with_selection(_confirm_delete), "DangerButton"))
	var group := ButtonGroup.new()
	for save: Dictionary in saves:
		var when := Time.get_datetime_string_from_unix_time(
			save["modified"] + Time.get_time_zone_from_system()["bias"] * 60, true).left(16)
		var entry := Button.new()
		entry.theme_type_variation = "SaveRow"
		entry.toggle_mode = true
		entry.button_group = group
		entry.text = save["name"]
		entry.alignment = HORIZONTAL_ALIGNMENT_LEFT
		entry.clip_text = true
		entry.custom_minimum_size.y = 42
		entry.pressed.connect(func() -> void:
			_selected_save = save["name"]
			chosen.text = save["name"]
			saved.text = "Last saved %s" % when)
		entry.gui_input.connect(func(event: InputEvent) -> void:
			if event is InputEventMouseButton and event.double_click:
				open_save(save["name"]))
		rows.add_child(entry)


func show_settings() -> void:
	_clear_screen()
	var centre := HBoxContainer.new()
	centre.alignment = BoxContainer.ALIGNMENT_CENTER
	_screen.add_child(centre)
	_headed_panel(centre, 720, "Settings")
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	var settings := SettingsPanel.new()
	settings.size_flags_horizontal = SIZE_EXPAND_FILL
	scroll.add_child(Kit.beside_bar(settings))
	page.add_child(scroll)


## Puts cities back whose save was cut off between its two last steps: moving the old
## folder to .bak and the finished new one from .tmp into its place. The .bak stays until
## the next save replaces it. A .tmp without the "complete" marker was never finished.
func recover_saves() -> void:
	if not DirAccess.dir_exists_absolute(Session.saves_root):
		return
	for folder in DirAccess.get_directories_at(Session.saves_root):
		var path := Session.saves_root.path_join(folder.left(-4))
		if not _is_leftover(folder) or DirAccess.dir_exists_absolute(path):
			continue
		# A lone finished .tmp is a first save whose last rename failed. A .bak.tmp is
		# not one: its base name is itself a leftover.
		if folder.to_lower().ends_with(".tmp") and (_is_leftover(path)
				or DirAccess.dir_exists_absolute(path + ".bak")):
			continue
		if FileAccess.file_exists(path + ".tmp/complete") \
				and DirAccess.rename_absolute(path + ".tmp", path) == OK:
			continue
		if FileAccess.file_exists(path + ".bak/meta.json") \
				and FileAccess.file_exists(path + ".bak/households/data.json"):
			DirAccess.rename_absolute(path + ".bak", path)


## Saved cities, newest first.
func list_saves() -> Array[Dictionary]:
	recover_saves()
	var out: Array[Dictionary] = []
	if not DirAccess.dir_exists_absolute(Session.saves_root):
		return out
	for folder in DirAccess.get_directories_at(Session.saves_root):
		var meta := Session.saves_root.path_join(folder).path_join("meta.json")
		if _is_leftover(folder) or not FileAccess.file_exists(meta):
			continue
		out.append({"name": folder, "modified": FileAccess.get_modified_time(meta)})
	out.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a["modified"] > b["modified"])
	return out


func _with_selection(action: Callable) -> void:
	if _selected_save.is_empty():
		status.text = "Choose a city first."
	else:
		action.call(_selected_save)


func _confirm_delete(city: String) -> void:
	var dialog := ConfirmationDialog.new()
	dialog.title = "Delete city"
	dialog.dialog_text = "Delete \"%s\"? It goes to the recycle bin." % city
	dialog.ok_button_text = "Delete"
	dialog.confirmed.connect(func() -> void: delete_save(city))
	dialog.visibility_changed.connect(func() -> void:
		if not dialog.visible:
			dialog.queue_free())
	add_child(dialog)
	dialog.popup_centered()


func _ask_rename(city: String) -> void:
	var dialog := ConfirmationDialog.new()
	dialog.title = "Rename city"
	dialog.ok_button_text = "Rename"
	var input := LineEdit.new()
	input.max_length = 48
	input.text = city
	input.custom_minimum_size.x = 340
	dialog.add_child(input)
	dialog.register_text_enter(input)
	dialog.confirmed.connect(func() -> void: rename_save(city, input.text.strip_edges()))
	dialog.visibility_changed.connect(func() -> void:
		if not dialog.visible:
			dialog.queue_free())
	add_child(dialog)
	dialog.popup_centered()
	input.grab_focus()
	input.select_all()


func rename_save(city: String, to: String) -> void:
	recover_saves()
	var why := Saves.rename(city, to)
	show_load()
	status.text = why


func delete_save(city: String) -> void:
	if not _usable_name(city):
		return
	var path := Session.saves_root.path_join(city)
	var error := OK
	# The leftovers go first: a .bak left behind would be recovered as the city.
	for folder: String in [path + ".bak", path + ".tmp", path + ".bak.tmp", path]:
		if error == OK and DirAccess.dir_exists_absolute(folder):
			error = OS.move_to_trash(folder)
	show_load()
	if error != OK:
		status.text = "Could not delete \"%s\": %s." % [city, error_string(error)]


func open_save(city: String) -> void:
	Session.save_path = Session.saves_root.path_join(city)
	get_tree().change_scene_to_file(GAME_SCENE)


func create_city() -> void:
	recover_saves()
	var city := _name_input.text.strip_edges()
	var why := Saves.refusal(city)
	if why != "":
		status.text = why
		return
	var path := Session.saves_root.path_join(city)
	if _terrain == 2 and not _heightmap.has_source():
		status.text = "Choose a heightmap first."
		return
	status.text = "Building the world..."
	for frame in 2:
		await get_tree().process_frame
	DirAccess.make_dir_recursive_absolute(Session.saves_root)
	var result: Dictionary
	match _terrain:
		0: result = importer.create_preset_world(path, Session.absolute(Session.PRESET_MAP), PRESET_PLAYABLE_M)
		1: result = importer.create_flat_world(path, _playable.value * 1000.0)
		2: result = _heightmap.create_world(path)
	if result.get("error", "") != "":
		status.text = result["error"]
		return
	open_save(city)


func _usable_name(city: String) -> bool:
	return Saves.usable_name(city)


## The folders a save leaves beside a city.
func _is_leftover(folder: String) -> bool:
	return Saves.is_leftover(folder)


func _name_taken(city: String) -> bool:
	return Saves.name_taken(city)


func _free_name(base: String) -> String:
	var candidate := base
	var number := 2
	while _name_taken(candidate):
		candidate = "%s %d" % [base, number]
		number += 1
	return candidate
