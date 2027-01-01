extends RefCounted
## Small constructors shared by every panel, so spacing and styles stay consistent.


const Glass := preload("res://ui/glass.gdshader")


## Frosts a panel: blurred screen, dark tint and a soft lit edge. Use on the
## outermost panel only; glass is never stacked.
static func glass(panel: Control, radius := 14.0) -> void:
	var material := ShaderMaterial.new()
	material.shader = Glass
	material.set_shader_parameter("radius", radius)
	material.set_shader_parameter("size", panel.size)
	panel.material = material
	panel.resized.connect(func() -> void: material.set_shader_parameter("size", panel.size))


static func label(text: String, variation := "") -> Label:
	var out := Label.new()
	out.text = text
	out.theme_type_variation = variation
	return out


static func wrapped(text: String, variation := "Caption") -> Label:
	var out := label(text, variation)
	out.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return out


static func button(text: String, action: Callable, variation := "") -> Button:
	var out := Button.new()
	out.text = text
	out.theme_type_variation = variation
	out.custom_minimum_size.y = 28
	out.pressed.connect(action)
	return out


static func icon(name: String) -> Texture2D:
	return load("res://ui/icons/%s.svg" % name)


static func icon_button(icon_name: String, tooltip: String, size := 40.0) -> Button:
	var out := Button.new()
	out.icon = icon(icon_name)
	out.tooltip_text = tooltip
	out.theme_type_variation = "ToolButton"
	out.custom_minimum_size = Vector2(size, size)
	out.expand_icon = true
	out.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
	# Space and Enter belong to the game, not to the last button clicked.
	out.focus_mode = Control.FOCUS_NONE
	return out


## Writes a short label under a toolbar icon.
static func caption_button(out: Button, text: String) -> void:
	out.text = text
	out.vertical_icon_alignment = VERTICAL_ALIGNMENT_TOP
	out.custom_minimum_size = Vector2(44, 40)
	out.add_theme_font_size_override("font_size", 9)


static func icon_image(icon_name: String, size := 20.0) -> TextureRect:
	var out := TextureRect.new()
	out.texture = icon(icon_name)
	out.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	out.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	out.custom_minimum_size = Vector2(size, size)
	out.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	out.modulate = Color(0.92, 0.96, 1.0)
	return out


static func row(text: String, control: Control, label_width := 150.0) -> HBoxContainer:
	var out := HBoxContainer.new()
	var caption := label(text)
	caption.custom_minimum_size.x = label_width
	out.add_child(caption)
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	control.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	out.add_child(control)
	return out


static func spin(low: float, high: float, step: float, value: float, suffix := "") -> SpinBox:
	var out := SpinBox.new()
	out.min_value = low
	out.max_value = high
	out.step = step
	out.value = value
	out.suffix = suffix
	return out


## Slider with its value written beside it. `format` turns the value into text.
static func slider_row(text: String, low: float, high: float, step: float, value: float,
		format: Callable, on_change: Callable, label_width := 150.0) -> HBoxContainer:
	var slider := HSlider.new()
	slider.min_value = low
	slider.max_value = high
	slider.step = step
	slider.value = value
	slider.focus_mode = Control.FOCUS_NONE
	var out := row(text, slider, label_width)
	var readout := label(format.call(value))
	readout.custom_minimum_size.x = 64
	readout.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	out.add_child(readout)
	slider.value_changed.connect(func(changed: float) -> void:
		readout.text = format.call(changed)
		on_change.call(changed))
	out.set_meta("slider", slider)
	return out


static func options(items: Array, selected: int, on_change: Callable) -> OptionButton:
	var out := OptionButton.new()
	for item: String in items:
		out.add_item(item)
	out.selected = selected
	out.focus_mode = Control.FOCUS_NONE
	out.item_selected.connect(on_change)
	return out


## Content for a ScrollContainer, kept clear of its scroll bar.
static func beside_bar(content: Control) -> MarginContainer:
	var out := MarginContainer.new()
	out.add_theme_constant_override("margin_right", 14)
	out.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	out.add_child(content)
	return out


static func margin(content: Control, amount: int) -> MarginContainer:
	var out := MarginContainer.new()
	for side in ["left", "top", "right", "bottom"]:
		out.add_theme_constant_override("margin_" + side, amount)
	out.add_child(content)
	return out
