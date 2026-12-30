extends CanvasLayer

@export var bridge_path: NodePath = "../CityBridge"
@export var sprinkle_count: int = 1

@onready var bridge: Node = get_node_or_null(bridge_path)

var inspect_panel: PanelContainer
var inspect_label: Label
var world_tools_panel: PanelContainer

func _ready() -> void:
	world_tools_panel = PanelContainer.new()
	world_tools_panel.set_anchors_preset(Control.PRESET_BOTTOM_LEFT)
	world_tools_panel.offset_left = 12.0
	world_tools_panel.offset_right = 252.0
	world_tools_panel.offset_top = -202.0
	world_tools_panel.offset_bottom = -12.0
	add_child(world_tools_panel)
	var world_tools := VBoxContainer.new()
	world_tools.add_theme_constant_override("separation", 3)
	world_tools_panel.add_child(world_tools)
	var button := Button.new()
	button.text = "Sprinkle civ (%d)" % sprinkle_count
	button.custom_minimum_size.y = 36.0
	button.pressed.connect(_on_sprinkle)
	world_tools.add_child(button)

	var batch := Button.new()
	batch.text = "Sprinkle 10"
	batch.custom_minimum_size.y = 36.0
	batch.pressed.connect(func(): _on_sprinkle_n(10))
	world_tools.add_child(batch)

	var at_road := Button.new()
	at_road.text = "Sprinkle 10 at road"
	at_road.custom_minimum_size.y = 36.0
	at_road.pressed.connect(_on_sprinkle_at_road)
	world_tools.add_child(at_road)

	var save_btn := Button.new()
	save_btn.text = "Save (Ctrl+S)"
	save_btn.custom_minimum_size.y = 36.0
	save_btn.pressed.connect(_on_save)
	world_tools.add_child(save_btn)

	inspect_panel = PanelContainer.new()
	inspect_panel.set_anchors_preset(Control.PRESET_BOTTOM_LEFT)
	inspect_panel.offset_left = 12.0
	inspect_panel.offset_right = 312.0
	inspect_panel.offset_top = -386.0
	inspect_panel.offset_bottom = -222.0
	inspect_panel.visible = false
	add_child(inspect_panel)

	inspect_label = Label.new()
	inspect_label.text = ""
	inspect_panel.add_child(inspect_label)
	get_viewport().size_changed.connect(_position_hud_panels)
	call_deferred("_position_hud_panels")

func _position_hud_panels() -> void:
	var viewport_height := get_viewport().get_visible_rect().size.y
	if world_tools_panel != null:
		world_tools_panel.offset_top = -minf(202.0, viewport_height - 24.0)
	if inspect_panel != null:
		inspect_panel.offset_top = -minf(386.0, viewport_height - 24.0)
		inspect_panel.offset_bottom = -minf(222.0, viewport_height - 12.0)

func _on_sprinkle() -> void:
	_on_sprinkle_n(sprinkle_count)

func _on_sprinkle_n(n: int) -> void:
	if bridge == null: return
	var added: int = bridge.spawn_civs(n)
	print("sprinkled %d civ (total %d)" % [added, bridge.get_civ_count()])

func _on_sprinkle_at_road() -> void:
	if bridge == null: return
	var added: int = bridge.spawn_civs_at_road(10)
	print("sprinkled %d at road (total %d)" % [added, bridge.get_civ_count()])

func _on_save() -> void:
	if bridge == null: return
	var ok: bool = bridge.save_world()
	print("saved: ", ok)

func show_inspect(info: Dictionary) -> void:
	if info.is_empty():
		inspect_panel.visible = false
		return
	inspect_panel.visible = true
	var id: int = info.get("id", 0)
	var gn: String = info.get("given_name", "?")
	var sn: String = info.get("surname", "?")
	var fe: bool = info.get("female", false)
	var nb: bool = info.get("native_born", false)
	var eq: float = info.get("eq", 0.0)
	var apt: float = info.get("aptitude", 0.0)
	var text := ""
	text += "ID %09d\n" % id
	text += "%s %s  (%s, %s)\n" % [gn, sn, "F" if fe else "M", "native" if nb else "immigrant"]
	text += "EQ %.2f   Apt %.2f\n" % [eq, apt]
	if info.has("death_tick"):
		text += "died at tick %d\n" % info.get("death_tick")
	inspect_label.text = text

func hide_inspect() -> void:
	inspect_panel.visible = false
