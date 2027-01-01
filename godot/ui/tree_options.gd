extends PanelContainer
## Tree tool options: one tree or a brush, its size and density, and the species
## to plant, each with its share of the mix.

const Kit := preload("res://ui/ui_kit.gd")
const CARD := Vector2(74, 78)

var _tool: Node3D
var _single: Button
var _brush: Button
var _sliders: VBoxContainer
var _radius: HSlider
var _density: HSlider
var _title: Label
var _cards: Array[Button] = []
var _shares: Array[HSlider] = []


func setup(tool: Node3D) -> void:
	_tool = tool
	var columns := HBoxContainer.new()
	columns.add_theme_constant_override("separation", 10)
	add_child(columns)
	var left := VBoxContainer.new()
	left.custom_minimum_size.x = 250
	left.add_theme_constant_override("separation", 4)
	columns.add_child(left)
	left.add_child(Kit.label("PLANT", "SectionLabel"))
	var modes := HBoxContainer.new()
	modes.add_theme_constant_override("separation", 4)
	left.add_child(modes)
	_single = Kit.button("One tree", func() -> void: _tool.set_option("mode", _tool.Mode.SINGLE))
	_brush = Kit.button("Brush", func() -> void: _tool.set_option("mode", _tool.Mode.BRUSH))
	for button: Button in [_single, _brush]:
		button.toggle_mode = true
		button.focus_mode = FOCUS_NONE
		modes.add_child(button)
	_sliders = VBoxContainer.new()
	left.add_child(_sliders)
	# Logarithmic, so that small brushes stay easy to set.
	var size_row := Kit.slider_row("Size", log(_tool.MIN_RADIUS), log(_tool.MAX_RADIUS), 0.01, log(_tool.radius),
		func(value: float) -> String: return "%d m" % roundi(exp(value) * 2.0),
		func(value: float) -> void:
			if not is_equal_approx(value, log(_tool.radius)):
				_tool.set_option("radius", exp(value)), 56)
	_radius = size_row.get_meta("slider")
	_sliders.add_child(size_row)
	var density_row := Kit.slider_row("Density", _tool.MIN_DENSITY, 1.0, 0.05, _tool.density,
		func(value: float) -> String: return "%d %%" % roundi(value * 100.0),
		func(value: float) -> void: _tool.set_option("density", value), 56)
	_density = density_row.get_meta("slider")
	_sliders.add_child(density_row)
	columns.add_child(VSeparator.new())
	var right := VBoxContainer.new()
	right.add_theme_constant_override("separation", 3)
	columns.add_child(right)
	_title = Kit.label("", "SectionLabel")
	right.add_child(_title)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 4)
	right.add_child(row)
	for index in _tool.SPECIES.size():
		row.add_child(_species(index))
	_tool.options_changed.connect(_show)
	_show()


func _species(index: int) -> Control:
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 2)
	var card := Button.new()
	card.toggle_mode = true
	card.theme_type_variation = "SaveRow"
	card.focus_mode = FOCUS_NONE
	card.custom_minimum_size = CARD
	card.tooltip_text = _tool.SPECIES[index]
	card.pressed.connect(func() -> void:
		if _tool.mode == _tool.Mode.SINGLE:
			_tool.set_option("species", index)
		else:
			_tool.set_weight(index, 0.0 if _tool.weights[index] > 0.0 else 1.0))
	var body := VBoxContainer.new()
	body.add_theme_constant_override("separation", 0)
	body.mouse_filter = MOUSE_FILTER_IGNORE
	var picture := TextureRect.new()
	picture.texture = load("res://ui/images/trees/%d.png" % index)
	picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	picture.size_flags_vertical = SIZE_EXPAND_FILL
	picture.mouse_filter = MOUSE_FILTER_IGNORE
	body.add_child(picture)
	var title := Kit.label(_tool.SPECIES[index].get_slice(" ", 1).capitalize() if index != 4 else _tool.SPECIES[index].get_slice(" ", 0))
	title.add_theme_font_size_override("font_size", 11)
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	body.add_child(title)
	var inset := Kit.margin(body, 3)
	inset.mouse_filter = MOUSE_FILTER_IGNORE
	inset.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	card.add_child(inset)
	column.add_child(card)
	_cards.append(card)
	var share := HSlider.new()
	share.min_value = 0.0
	share.max_value = 1.0
	share.step = 0.05
	share.focus_mode = FOCUS_NONE
	share.tooltip_text = "Share of the mix"
	share.value_changed.connect(func(value: float) -> void:
		_tool.set_weight(index, value))
	column.add_child(share)
	_shares.append(share)
	return column


func _show() -> void:
	var brushing: bool = _tool.mode == _tool.Mode.BRUSH
	_single.set_pressed_no_signal(not brushing)
	_brush.set_pressed_no_signal(brushing)
	# Dimmed, not hidden: the panel keeps its size.
	_sliders.modulate.a = 1.0 if brushing else 0.35
	for slider: HSlider in [_radius, _density] + _shares:
		slider.editable = brushing
	_radius.value = log(_tool.radius)
	_density.value = _tool.density
	_title.text = "SPECIES AND THEIR SHARE" if brushing else "SPECIES"
	var total := 0.0
	for weight: float in _tool.weights:
		total += weight
	for index in _cards.size():
		var weight: float = _tool.weights[index]
		_cards[index].set_pressed_no_signal(weight > 0.0 if brushing else index == _tool.species)
		_cards[index].tooltip_text = _tool.SPECIES[index] + (": %d %% of the mix" % roundi(weight / total * 100.0) if brushing and weight > 0.0 else "")
		_shares[index].set_value_no_signal(weight)
		_shares[index].modulate.a = 1.0 if brushing else 0.0
