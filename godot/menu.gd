extends Control

## Pre-game screen: load a save, or create a world (flat or from a heightmap).

const Session := preload("res://session.gd")
const GAME_SCENE := "res://main.tscn"
const SAVES_DIR := "res://../saves"
const DEFAULT_SOURCE_WIDTH_KM := 80.0

var importer := MapImporter.new()
var source: Dictionary = {}
var center := Vector2(0.5, 0.5)

var save_list: ItemList
var name_input: LineEdit
var type_input: OptionButton
var playable_input: SpinBox
var heightmap_options: VBoxContainer
var source_label: Label
var width_input: SpinBox
var sea_input: SpinBox
var sea_slider: HSlider
var flood_input: CheckBox
var peak_input: SpinBox
var peak_row: HBoxContainer
var relief_input: SpinBox
var height_label: Label
var redraw_timer: Timer
var preview: TextureRect
var status: Label
var file_dialog: FileDialog
var create_button: Button
var load_button: Button
var dragging := false

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_build_ui()
	_refresh_saves()
	_update_type()

func _build_ui() -> void:
	var background := ColorRect.new()
	background.color = Color(0.11, 0.13, 0.16)
	background.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(background)

	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 40)
	add_child(margin)
	var columns := HBoxContainer.new()
	columns.add_theme_constant_override("separation", 40)
	margin.add_child(columns)

	var saves := VBoxContainer.new()
	saves.custom_minimum_size.x = 340
	columns.add_child(saves)
	saves.add_child(_heading("Load city"))
	save_list = ItemList.new()
	save_list.size_flags_vertical = SIZE_EXPAND_FILL
	save_list.item_activated.connect(func(_index: int) -> void: _load_selected())
	save_list.item_selected.connect(func(_index: int) -> void: load_button.disabled = false)
	saves.add_child(save_list)
	load_button = _button("Load", _load_selected)
	load_button.disabled = true
	saves.add_child(load_button)

	var form := VBoxContainer.new()
	form.custom_minimum_size.x = 420
	form.add_theme_constant_override("separation", 10)
	columns.add_child(form)
	form.add_child(_heading("New city"))
	name_input = LineEdit.new()
	name_input.placeholder_text = "City name"
	name_input.max_length = 48
	form.add_child(_row("Name", name_input))
	type_input = OptionButton.new()
	type_input.add_item("Heightmap")
	type_input.add_item("Flat")
	type_input.item_selected.connect(func(_index: int) -> void: _update_type())
	form.add_child(_row("Terrain", type_input))
	playable_input = _spin(1.0, 40.0, 1.0, 20.0, " km")
	playable_input.value_changed.connect(func(_value: float) -> void: _move_square(center))
	form.add_child(_row("Playable area", playable_input))

	heightmap_options = VBoxContainer.new()
	heightmap_options.add_theme_constant_override("separation", 10)
	form.add_child(heightmap_options)
	heightmap_options.add_child(_button("Choose heightmap…", func() -> void: file_dialog.popup_centered_ratio(0.6)))
	source_label = Label.new()
	source_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	source_label.text = "No file chosen. Supported: " + ", ".join(importer.supported_extensions())
	heightmap_options.add_child(source_label)
	width_input = _spin(1.0, 4000.0, 0.1, DEFAULT_SOURCE_WIDTH_KM, " km")
	width_input.value_changed.connect(func(_value: float) -> void: _move_square(center))
	heightmap_options.add_child(_row("Image width covers", width_input))
	redraw_timer = Timer.new()
	redraw_timer.one_shot = true
	redraw_timer.wait_time = 0.15
	redraw_timer.timeout.connect(_redraw_preview)
	add_child(redraw_timer)
	sea_slider = HSlider.new()
	sea_slider.size_flags_vertical = SIZE_SHRINK_CENTER
	sea_slider.size_flags_horizontal = SIZE_EXPAND_FILL
	sea_input = _spin(0.0, 255.0, 0.5, 0.0, "")
	sea_slider.share(sea_input)
	sea_input.value_changed.connect(func(_value: float) -> void:
		_update_height_label()
		redraw_timer.start())
	var sea_row := HBoxContainer.new()
	sea_row.add_child(sea_slider)
	sea_row.add_child(sea_input)
	heightmap_options.add_child(_row("Sea level", sea_row))
	flood_input = CheckBox.new()
	flood_input.text = "Flood the open sea found at the image edges"
	flood_input.toggled.connect(func(_on: bool) -> void: redraw_timer.start())
	heightmap_options.add_child(flood_input)
	peak_input = _spin(10.0, 2700.0, 10.0, 600.0, " m")
	peak_input.value_changed.connect(func(_value: float) -> void: _update_height_label())
	peak_row = _row("Tallest peak", peak_input)
	heightmap_options.add_child(peak_row)
	relief_input = _spin(0.25, 4.0, 0.05, 1.0, " ×")
	relief_input.value_changed.connect(func(_value: float) -> void: _update_height_label())
	heightmap_options.add_child(_row("Relief exaggeration", relief_input))
	height_label = Label.new()
	height_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	heightmap_options.add_child(height_label)

	create_button = _button("Create city", _create)
	form.add_child(create_button)
	status = Label.new()
	status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	form.add_child(status)

	var map_column := VBoxContainer.new()
	map_column.size_flags_horizontal = SIZE_EXPAND_FILL
	columns.add_child(map_column)
	var hint := Label.new()
	hint.text = "Drag the square to choose the playable area. The thin outlines show the close surroundings and the 80 km map edge. Blue areas become water: raise or lower the sea level until the coast looks right."
	hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	map_column.add_child(hint)
	preview = TextureRect.new()
	preview.size_flags_vertical = SIZE_EXPAND_FILL
	preview.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	preview.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	preview.clip_contents = true
	preview.draw.connect(_draw_selection)
	preview.gui_input.connect(_preview_input)
	map_column.add_child(preview)

	file_dialog = FileDialog.new()
	file_dialog.access = FileDialog.ACCESS_FILESYSTEM
	file_dialog.file_mode = FileDialog.FILE_MODE_OPEN_FILE
	file_dialog.use_native_dialog = true
	var patterns := PackedStringArray()
	for extension in importer.supported_extensions():
		patterns.append("*." + extension)
	file_dialog.filters = PackedStringArray([", ".join(patterns) + " ; Heightmaps"])
	file_dialog.file_selected.connect(_load_heightmap)
	add_child(file_dialog)

func _heading(text: String) -> Label:
	var label := Label.new()
	label.text = text
	label.add_theme_font_size_override("font_size", 28)
	return label

func _button(text: String, action: Callable) -> Button:
	var button := Button.new()
	button.text = text
	button.custom_minimum_size.y = 36
	button.pressed.connect(action)
	return button

func _spin(low: float, high: float, step: float, value: float, suffix: String) -> SpinBox:
	var spin := SpinBox.new()
	spin.min_value = low
	spin.max_value = high
	spin.step = step
	spin.value = value
	spin.suffix = suffix
	spin.editable = true
	return spin

func _row(text: String, control: Control) -> HBoxContainer:
	var row := HBoxContainer.new()
	var label := Label.new()
	label.text = text
	label.custom_minimum_size.x = 170
	row.add_child(label)
	control.size_flags_horizontal = SIZE_EXPAND_FILL
	row.add_child(control)
	return row

func _saves_root() -> String:
	return ProjectSettings.globalize_path(SAVES_DIR).simplify_path()

func _refresh_saves() -> void:
	save_list.clear()
	var root := _saves_root()
	if not DirAccess.dir_exists_absolute(root):
		return
	for folder in DirAccess.get_directories_at(root):
		if folder.ends_with(".tmp") or folder.ends_with(".bak"):
			continue
		if FileAccess.file_exists(root.path_join(folder).path_join("meta.json")):
			save_list.add_item(folder)

func _load_selected() -> void:
	var selected := save_list.get_selected_items()
	if selected.is_empty():
		return
	_start(_saves_root().path_join(save_list.get_item_text(selected[0])))

func _start(path: String) -> void:
	Session.save_path = path
	get_tree().change_scene_to_file(GAME_SCENE)

func _uses_heightmap() -> bool:
	return type_input.selected == 0

func _update_type() -> void:
	heightmap_options.visible = _uses_heightmap()
	preview.visible = _uses_heightmap()

func _load_heightmap(path: String) -> void:
	status.text = "Reading heightmap…"
	await _draw_frame()
	var info: Dictionary = importer.load_source(path)
	if info.get("error", "") != "":
		source = {}
		preview.texture = null
		source_label.text = path.get_file()
		status.text = info["error"]
		preview.queue_redraw()
		return
	source = info
	status.text = ""
	var image := Image.create_from_data(info["preview_width"], info["preview_height"], false,
		Image.FORMAT_RGB8, info["preview"])
	preview.texture = ImageTexture.create_from_image(image)
	var units := "metres %.0f to %.0f" % [info["low"], info["high"]] if info["metres"] else "shades (no elevation data)"
	source_label.text = "%s — %d × %d px, %s" % [path.get_file(), info["width"], info["height"], units]
	var known_width: float = info["source_width_m"]
	width_input.value = known_width / 1000.0 if known_width > 0.0 else DEFAULT_SOURCE_WIDTH_KM
	source_label.text += ", %d lakes, %d rivers" % [info["lakes"], info["rivers"]]
	var scale := _sea_scale()
	sea_slider.min_value = floorf(info["low"] * scale)
	sea_slider.max_value = ceilf(info["high"] * scale)
	sea_input.min_value = sea_slider.min_value
	sea_input.max_value = sea_slider.max_value
	sea_input.suffix = " m" if info["metres"] else " / 255"
	sea_input.value = info["sea_level"] * scale
	flood_input.visible = info["has_ocean"]
	flood_input.set_pressed_no_signal(info["has_ocean"])
	peak_row.visible = not info["metres"]
	_update_height_label()
	_redraw_preview()
	_move_square(Vector2(0.5, 0.5))

## Shades are shown as 0–255, metres as they are.
func _sea_scale() -> float:
	return 1.0 if source.get("metres", false) else 255.0

func _update_height_label() -> void:
	if source.is_empty():
		return
	var top: float = peak_input.value
	if source["metres"]:
		top = source["high"] - sea_input.value
	height_label.text = "Highest point will stand %.0f m above the sea." % (top * relief_input.value)

func _redraw_preview() -> void:
	if source.is_empty():
		return
	var pixels: PackedByteArray = importer.preview(sea_input.value / _sea_scale(), flood_input.button_pressed)
	var image := Image.create_from_data(source["preview_width"], source["preview_height"], false,
		Image.FORMAT_RGB8, pixels)
	preview.texture = ImageTexture.create_from_image(image)
	preview.queue_redraw()

## The preview image's rectangle inside the TextureRect.
func _image_rect() -> Rect2:
	if preview.texture == null:
		return Rect2()
	var image_size := preview.texture.get_size()
	var scale_factor := minf(preview.size.x / image_size.x, preview.size.y / image_size.y)
	var shown := image_size * scale_factor
	return Rect2((preview.size - shown) * 0.5, shown)

## Playable side as a fraction of the image width and height.
func _square_fraction() -> Vector2:
	if source.is_empty():
		return Vector2.ZERO
	var across: float = playable_input.value / width_input.value
	return Vector2(across, across * float(source["width"]) / float(source["height"]))

func _move_square(to: Vector2) -> void:
	var half := _square_fraction() * 0.5
	center.x = clampf(to.x, half.x, 1.0 - half.x) if half.x < 0.5 else 0.5
	center.y = clampf(to.y, half.y, 1.0 - half.y) if half.y < 0.5 else 0.5
	if preview != null:
		preview.queue_redraw()

func _preview_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		dragging = event.pressed
	if not dragging or not (event is InputEventMouseButton or event is InputEventMouseMotion):
		return
	var rect := _image_rect()
	if rect.has_area():
		_move_square((event.position - rect.position) / rect.size)

func _draw_selection() -> void:
	var rect := _image_rect()
	if not rect.has_area() or source.is_empty():
		return
	var side := _square_fraction() * rect.size
	var middle := rect.position + center * rect.size
	var square := Rect2(middle - side * 0.5, side)
	var margin := side * (3.0 / playable_input.value)
	preview.draw_rect(square.grow_individual(margin.x, margin.y, margin.x, margin.y), Color(1, 1, 1, 0.55), false, 1.0)
	var edge := side * ((80.0 / playable_input.value - 1.0) * 0.5)
	preview.draw_rect(square.grow_individual(edge.x, edge.y, edge.x, edge.y), Color(1, 1, 1, 0.3), false, 1.0)
	preview.draw_rect(square, Color(1.0, 0.75, 0.1, 0.18), true)
	preview.draw_rect(square, Color(1.0, 0.75, 0.1), false, 2.0)

func _draw_frame() -> void:
	await get_tree().process_frame
	await get_tree().process_frame

func _create() -> void:
	var city := name_input.text.strip_edges()
	if city.is_empty() or not city.is_valid_filename() or city.ends_with(".tmp") or city.ends_with(".bak"):
		status.text = "Enter a name that can be used as a folder name."
		return
	if _uses_heightmap() and source.is_empty():
		status.text = "Choose a heightmap first."
		return
	create_button.disabled = true
	status.text = "Building world…"
	await _draw_frame()
	DirAccess.make_dir_recursive_absolute(_saves_root())
	var path := _saves_root().path_join(city)
	var playable_m := playable_input.value * 1000.0
	var result: Dictionary
	if _uses_heightmap():
		result = importer.create_world(path, width_input.value * 1000.0, center, playable_m, {
			"sea_level": sea_input.value / _sea_scale(),
			"peak_m": 0.0 if source["metres"] else peak_input.value,
			"relief": relief_input.value,
			"flood_ocean": flood_input.button_pressed,
		})
	else:
		result = importer.create_flat_world(path, playable_m)
	create_button.disabled = false
	if result.get("error", "") != "":
		status.text = result["error"]
		return
	if str(result.get("notes", "")) != "":
		print("world import: ", result["notes"])
	_start(path)
