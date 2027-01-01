extends Control
## Title screen: start a city on Cape Flattery, a flat plain or a heightmap,
## open or delete a saved one, and change settings.

const Kit := preload("res://ui/ui_kit.gd")
const Session := preload("res://app/session.gd")
const Backdrop := preload("res://ui/backdrop.gd")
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
var nav: VBoxContainer

var _terrain := 0
var _name_input: LineEdit
var _playable: SpinBox
var _heightmap: Control
var _selected_save := ""
var _side_space: Control


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	Quality.apply_window()
	_build()
	show_new()


func _build() -> void:
	add_child(Backdrop.new())
	var columns := HBoxContainer.new()
	columns.add_theme_constant_override("separation", 56)
	var frame := Kit.margin(columns, 64)
	frame.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(frame)

	var left := VBoxContainer.new()
	left.custom_minimum_size.x = 250
	left.add_theme_constant_override("separation", 12)
	columns.add_child(left)
	var title := Kit.label("City Sim", "Title")
	title.add_theme_color_override("font_shadow_color", Color(0, 0, 0, 0.35))
	title.add_theme_constant_override("shadow_offset_y", 2)
	left.add_child(title)
	nav = VBoxContainer.new()
	nav.add_theme_constant_override("separation", 8)
	left.add_child(nav)
	for entry: Array in [["New city", show_new], ["Load city", show_load], ["Settings", show_settings]]:
		var item := Kit.button(entry[0], entry[1])
		item.toggle_mode = true
		item.alignment = HORIZONTAL_ALIGNMENT_LEFT
		item.custom_minimum_size.y = 46
		nav.add_child(item)
	var gap := Control.new()
	gap.size_flags_vertical = SIZE_EXPAND_FILL
	left.add_child(gap)
	left.add_child(Kit.button("Quit", get_tree().quit))

	var panel := PanelContainer.new()
	panel.size_flags_horizontal = SIZE_EXPAND_FILL
	panel.size_flags_stretch_ratio = 4.0
	columns.add_child(panel)
	# Keeps lines readable on very wide screens.
	_side_space = Control.new()
	_side_space.size_flags_horizontal = SIZE_EXPAND_FILL
	columns.add_child(_side_space)
	resized.connect(_fit_width)
	_fit_width()
	var body := VBoxContainer.new()
	body.add_theme_constant_override("separation", 14)
	panel.add_child(Kit.margin(body, 14))
	page_title = Kit.label("", "Heading")
	body.add_child(page_title)
	page = VBoxContainer.new()
	page.size_flags_vertical = SIZE_EXPAND_FILL
	page.add_theme_constant_override("separation", 12)
	body.add_child(page)
	status = Kit.wrapped("")
	status.add_theme_color_override("font_color", Color(1.0, 0.78, 0.45))
	body.add_child(status)


func _fit_width() -> void:
	_side_space.visible = size.x > 1700.0


func _open_page(index: int, title: String) -> void:
	for item in nav.get_child_count():
		(nav.get_child(item) as Button).set_pressed_no_signal(item == index)
	page_title.text = title
	status.text = ""
	for child in page.get_children():
		page.remove_child(child)
		child.queue_free()


func show_new() -> void:
	_open_page(0, "New city")
	var cards := HBoxContainer.new()
	page.add_child(cards)
	for index in TERRAIN_CHOICES.size():
		cards.add_child(_terrain_card(index))
	_name_input = LineEdit.new()
	_name_input.max_length = 48
	_name_input.placeholder_text = "City name"
	page.add_child(Kit.row("Name", _name_input))
	_playable = Kit.spin(1.0, 40.0, 1.0, 20.0, " km")
	_heightmap = null
	if _terrain == 0:
		_name_input.text = _free_name("Cape Flattery")
	else:
		page.add_child(Kit.row("Buildable width", _playable))
	if _terrain == 2:
		_heightmap = HeightmapForm.new()
		_heightmap.size_flags_vertical = SIZE_EXPAND_FILL
		_heightmap.setup(importer, _playable)
		_heightmap.message.connect(func(text: String) -> void: status.text = text)
		page.add_child(_heightmap)
	elif _terrain == 0:
		page.add_child(_map_picture())
	else:
		var gap := Control.new()
		gap.size_flags_vertical = SIZE_EXPAND_FILL
		page.add_child(gap)
	var create := Kit.button("Create city", create_city, "PrimaryButton")
	create.custom_minimum_size.y = 46
	page.add_child(create)


func _map_picture() -> Control:
	var picture := TextureRect.new()
	picture.texture = preload("res://ui/images/cape_flattery.webp")
	picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
	picture.size_flags_vertical = SIZE_EXPAND_FILL
	picture.clip_contents = true
	return picture


func _terrain_card(index: int) -> Button:
	var card := Button.new()
	card.toggle_mode = true
	card.button_pressed = index == _terrain
	card.theme_type_variation = "SaveRow"
	card.custom_minimum_size.y = 132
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
	var inset := Kit.margin(text, 14)
	inset.mouse_filter = MOUSE_FILTER_IGNORE
	inset.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	card.add_child(inset)
	return card


func show_load() -> void:
	_open_page(1, "Load city")
	_selected_save = ""
	var saves := list_saves()
	if saves.is_empty():
		page.add_child(Kit.wrapped("No saved cities yet. Start one under New city."))
		return
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	page.add_child(scroll)
	var rows := VBoxContainer.new()
	rows.size_flags_horizontal = SIZE_EXPAND_FILL
	rows.add_theme_constant_override("separation", 6)
	scroll.add_child(rows)
	var group := ButtonGroup.new()
	for save: Dictionary in saves:
		var entry := Button.new()
		entry.theme_type_variation = "SaveRow"
		entry.toggle_mode = true
		entry.button_group = group
		entry.text = save["name"]
		entry.alignment = HORIZONTAL_ALIGNMENT_LEFT
		entry.custom_minimum_size.y = 48
		entry.pressed.connect(func() -> void: _selected_save = save["name"])
		entry.gui_input.connect(func(event: InputEvent) -> void:
			if event is InputEventMouseButton and event.double_click:
				open_save(save["name"]))
		var when := Kit.label(Time.get_datetime_string_from_unix_time(
			save["modified"] + Time.get_time_zone_from_system()["bias"] * 60, true).left(16), "Caption")
		when.set_anchors_and_offsets_preset(Control.PRESET_CENTER_RIGHT)
		when.grow_horizontal = Control.GROW_DIRECTION_BEGIN
		when.grow_vertical = Control.GROW_DIRECTION_BOTH
		when.offset_right = -16
		when.offset_left = -16
		entry.add_child(when)
		rows.add_child(entry)
	var actions := HBoxContainer.new()
	page.add_child(actions)
	var open := Kit.button("Open", func() -> void: _with_selection(open_save), "PrimaryButton")
	open.size_flags_horizontal = SIZE_EXPAND_FILL
	open.custom_minimum_size.y = 46
	actions.add_child(open)
	actions.add_child(Kit.button("Delete", func() -> void: _with_selection(_confirm_delete), "DangerButton"))


func show_settings() -> void:
	_open_page(2, "Settings")
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	var settings := SettingsPanel.new()
	settings.size_flags_horizontal = SIZE_EXPAND_FILL
	scroll.add_child(settings)
	page.add_child(scroll)


## Saved cities, newest first.
func list_saves() -> Array[Dictionary]:
	var out: Array[Dictionary] = []
	if not DirAccess.dir_exists_absolute(Session.saves_root):
		return out
	for folder in DirAccess.get_directories_at(Session.saves_root):
		var meta := Session.saves_root.path_join(folder).path_join("meta.json")
		if folder.ends_with(".tmp") or folder.ends_with(".bak") or not FileAccess.file_exists(meta):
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


func delete_save(city: String) -> void:
	if not _usable_name(city):
		return
	var error := OS.move_to_trash(Session.saves_root.path_join(city))
	show_load()
	if error != OK:
		status.text = "Could not delete \"%s\": %s." % [city, error_string(error)]


func open_save(city: String) -> void:
	Session.save_path = Session.saves_root.path_join(city)
	get_tree().change_scene_to_file(GAME_SCENE)


func create_city() -> void:
	var city := _name_input.text.strip_edges()
	if not _usable_name(city):
		status.text = "Enter a name that can also be a folder name."
		return
	var path := Session.saves_root.path_join(city)
	if DirAccess.dir_exists_absolute(path):
		status.text = "There is already a city called \"%s\"." % city
		return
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
	return not city.is_empty() and city.is_valid_filename() and not city.begins_with(".") \
		and not city.ends_with(".") and not city.ends_with(".tmp") and not city.ends_with(".bak")


func _free_name(base: String) -> String:
	var candidate := base
	var number := 2
	while DirAccess.dir_exists_absolute(Session.saves_root.path_join(candidate)):
		candidate = "%s %d" % [base, number]
		number += 1
	return candidate
