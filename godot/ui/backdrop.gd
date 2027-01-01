extends ColorRect
## Full-screen painted background used by the menu and the loading screen.


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	material = ShaderMaterial.new()
	material.shader = preload("res://ui/backdrop.gdshader")
	resized.connect(_update_aspect)
	_update_aspect()


func _update_aspect() -> void:
	material.set_shader_parameter("aspect", size.x / maxf(size.y, 1.0))
