extends HBoxContainer
## Import options for a heightmap, with a preview where the buildable square is
## dragged into place.

signal message(text: String)

const Kit := preload("res://ui/ui_kit.gd")
const DEFAULT_WIDTH_KM := 80.0
const DRAWN_WORLD_KM := 80.0

var _importer: MapImporter
var _playable: SpinBox
var _source := {}
var _center := Vector2(0.5, 0.5)
var _dragging := false

var _file_label: Label
var _options: VBoxContainer
var _width: SpinBox
var _sea: HSlider
var _sea_label: Label
var _flood: CheckBox
var _peak: SpinBox
var _peak_row: Control
var _relief: SpinBox
var _summary: Label
var _preview: TextureRect
var _dialog: FileDialog
var _redraw: Timer


func setup(importer: MapImporter, playable: SpinBox) -> void:
	_importer = importer
	_playable = playable


func _ready() -> void:
	add_theme_constant_override("separation", 20)
	var form := VBoxContainer.new()
	form.custom_minimum_size.x = 380
	add_child(form)
	form.add_child(Kit.button("Choose file...", func() -> void: _dialog.popup_centered_ratio(0.6)))
	_file_label = Kit.wrapped("Supported: " + ", ".join(_importer.supported_extensions()))
	form.add_child(_file_label)
	_options = VBoxContainer.new()
	_options.visible = false
	form.add_child(_options)
	_width = Kit.spin(1.0, 4000.0, 0.1, DEFAULT_WIDTH_KM, " km")
	_width.value_changed.connect(func(_value: float) -> void: _move_square(_center))
	_options.add_child(Kit.row("Image width", _width))
	_sea = HSlider.new()
	_sea.value_changed.connect(func(_value: float) -> void:
		_update_summary()
		_redraw.start())
	var sea_row := Kit.row("Sea level", _sea)
	_sea_label = Kit.label("")
	_sea_label.custom_minimum_size.x = 70
	_sea_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	sea_row.add_child(_sea_label)
	_options.add_child(sea_row)
	_flood = CheckBox.new()
	_flood.text = "Flood open sea at the image edges"
	_flood.toggled.connect(func(_on: bool) -> void: _redraw.start())
	_options.add_child(_flood)
	_peak = Kit.spin(10.0, 2700.0, 10.0, 600.0, " m")
	_peak.value_changed.connect(func(_value: float) -> void: _update_summary())
	_peak_row = Kit.row("Tallest peak", _peak)
	_options.add_child(_peak_row)
	_relief = Kit.spin(0.25, 4.0, 0.05, 1.0, " x")
	_relief.value_changed.connect(func(_value: float) -> void: _update_summary())
	_options.add_child(Kit.row("Relief", _relief))
	_summary = Kit.wrapped("")
	_options.add_child(_summary)

	_preview = TextureRect.new()
	_preview.size_flags_horizontal = SIZE_EXPAND_FILL
	_preview.size_flags_vertical = SIZE_EXPAND_FILL
	_preview.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_preview.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_preview.clip_contents = true
	_preview.draw.connect(_draw_square)
	_preview.gui_input.connect(_drag_square)
	_preview.tooltip_text = "Drag to place the buildable area. The outer line is the edge of the drawn world."
	add_child(_preview)

	_redraw = Timer.new()
	_redraw.one_shot = true
	_redraw.wait_time = 0.15
	_redraw.timeout.connect(_redraw_preview)
	add_child(_redraw)
	_dialog = FileDialog.new()
	_dialog.access = FileDialog.ACCESS_FILESYSTEM
	_dialog.file_mode = FileDialog.FILE_MODE_OPEN_FILE
	_dialog.use_native_dialog = true
	var patterns := PackedStringArray()
	for extension in _importer.supported_extensions():
		patterns.append("*." + extension)
	_dialog.filters = PackedStringArray([", ".join(patterns) + " ; Heightmaps"])
	_dialog.file_selected.connect(load_file)
	add_child(_dialog)
	_playable.value_changed.connect(func(_value: float) -> void: _move_square(_center))


func has_source() -> bool:
	return not _source.is_empty()


func load_file(path: String) -> void:
	message.emit("Reading heightmap...")
	for frame in 2:
		await get_tree().process_frame
	var info: Dictionary = _importer.load_source(path)
	if info.get("error", "") != "":
		_source = {}
		_options.visible = false
		_preview.texture = null
		_preview.queue_redraw()
		message.emit(info["error"])
		return
	message.emit("")
	_source = info
	_options.visible = true
	var units := "%.0f to %.0f m" % [info["low"], info["high"]] if info["metres"] else "shades of grey"
	_file_label.text = "%s, %d x %d px, %s, %d lakes, %d rivers" % [
		path.get_file(), info["width"], info["height"], units, info["lakes"], info["rivers"]]
	_width.value = info["source_width_m"] / 1000.0 if info["source_width_m"] > 0.0 else DEFAULT_WIDTH_KM
	_sea.min_value = info["low"]
	_sea.max_value = info["high"]
	_sea.step = (info["high"] - info["low"]) / 500.0
	_sea.value = info["sea_level"]
	_flood.visible = info["has_ocean"]
	_flood.set_pressed_no_signal(info["has_ocean"])
	_peak_row.visible = not info["metres"]
	_update_summary()
	_redraw_preview()
	_move_square(Vector2(0.5, 0.5))


func create_world(path: String) -> Dictionary:
	return _importer.create_world(path, _width.value * 1000.0, _center, _playable.value * 1000.0, {
		"sea_level": _sea.value,
		"peak_m": 0.0 if _source["metres"] else _peak.value,
		"relief": _relief.value,
		"flood_ocean": _flood.button_pressed,
	})


func _update_summary() -> void:
	if _source.is_empty():
		return
	_sea_label.text = "%.0f m" % _sea.value if _source["metres"] else "%.1f %%" % (_sea.value * 100.0)
	var top: float = _source["high"] - _sea.value if _source["metres"] else _peak.value
	_summary.text = "The highest point stands %.0f m above the sea." % (top * _relief.value)


func _redraw_preview() -> void:
	if _source.is_empty():
		return
	var pixels: PackedByteArray = _importer.preview(_sea.value, _flood.button_pressed)
	_preview.texture = ImageTexture.create_from_image(Image.create_from_data(
		_source["preview_width"], _source["preview_height"], false, Image.FORMAT_RGB8, pixels))
	_preview.queue_redraw()


func _image_rect() -> Rect2:
	if _preview.texture == null:
		return Rect2()
	var image := _preview.texture.get_size()
	var shown := image * minf(_preview.size.x / image.x, _preview.size.y / image.y)
	return Rect2((_preview.size - shown) * 0.5, shown)


## Buildable side as a fraction of the image width and height.
func _square_fraction() -> Vector2:
	var across: float = _playable.value / _width.value
	return Vector2(across, across * float(_source["width"]) / float(_source["height"]))


func _move_square(to: Vector2) -> void:
	if _source.is_empty():
		return
	var half := _square_fraction() * 0.5
	_center.x = clampf(to.x, half.x, 1.0 - half.x) if half.x < 0.5 else 0.5
	_center.y = clampf(to.y, half.y, 1.0 - half.y) if half.y < 0.5 else 0.5
	_preview.queue_redraw()


func _drag_square(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		_dragging = event.pressed
	if not _dragging or not event is InputEventMouse:
		return
	var rect := _image_rect()
	if rect.has_area():
		_move_square((event.position - rect.position) / rect.size)


func _draw_square() -> void:
	var rect := _image_rect()
	if not rect.has_area() or _source.is_empty():
		return
	var side := _square_fraction() * rect.size
	var square := Rect2(rect.position + _center * rect.size - side * 0.5, side)
	var world := side * ((DRAWN_WORLD_KM / _playable.value - 1.0) * 0.5)
	_preview.draw_rect(square.grow_individual(world.x, world.y, world.x, world.y), Color(1, 1, 1, 0.35), false, 1.0)
	_preview.draw_rect(square, Color(0.25, 0.65, 0.84, 0.2), true)
	_preview.draw_rect(square, Color(0.35, 0.75, 0.95), false, 2.0)
