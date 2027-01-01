extends CanvasLayer
## Covers the game while a city opens. Each step is drawn before its work starts.

const Kit := preload("res://ui/ui_kit.gd")
const Backdrop := preload("res://ui/backdrop.gd")

var _root := Control.new()
var _bar := ProgressBar.new()
var _step_label: Label
var _panel: VBoxContainer
var _shown := 0.0
var _target := 0.0


func _ready() -> void:
	layer = 100
	_root.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(_root)
	_root.add_child(Backdrop.new())
	_panel = VBoxContainer.new()
	_panel.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM)
	_panel.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_panel.grow_vertical = Control.GROW_DIRECTION_BEGIN
	_panel.offset_bottom = -90
	_panel.custom_minimum_size.x = 620
	_root.add_child(_panel)
	_step_label = Kit.label("", "Value")
	_step_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_panel.add_child(_step_label)
	_bar.custom_minimum_size.y = 8
	_bar.show_percentage = false
	_bar.max_value = 1.0
	_bar.step = 0.0
	_panel.add_child(_bar)


func _process(delta: float) -> void:
	_shown = lerpf(_shown, _target, 1.0 - exp(-10.0 * delta))
	_bar.value = _shown


func show_progress(text: String, fraction: float) -> void:
	_step_label.text = text
	_target = maxf(_target, fraction)


func step(text: String, fraction: float) -> void:
	show_progress(text, fraction)
	for frame in 2:
		await get_tree().process_frame


func finish() -> void:
	var fade := create_tween()
	fade.tween_property(_root, "modulate:a", 0.0, 0.35)
	await fade.finished
	queue_free()


func fail(text: String, leave: Callable) -> void:
	_bar.visible = false
	_step_label.text = text
	_panel.add_child(Kit.button("Back to menu", leave, "PrimaryButton"))
