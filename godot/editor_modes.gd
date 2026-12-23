extends Node

## Global editor mode manager.
## Owns which tool is active: Road / Select / Destruction / Terrain.
## Broad modes use single-letter keys (V/B/T); Road uses Alt+R because it will become a Build sub-tool. Sub-tools (snap, angle, etc.)
## are handled by their owning editors via Alt+letter — see road_editor.gd.

enum Mode { Road, Select, Destruction, Terrain }

@export var bridge_path: NodePath = "../CityBridge"
@export var road_editor_path: NodePath = "../RoadEditor"
@export var select_editor_path: NodePath = "../SelectEditor"
@export var destruction_editor_path: NodePath = "../DestructionEditor"

signal mode_changed(new_mode: int)

var current_mode: int = Mode.Select

@onready var bridge: Node = get_node_or_null(bridge_path)
@onready var road_editor: Node = get_node_or_null(road_editor_path)
@onready var select_editor: Node = get_node_or_null(select_editor_path)
@onready var destruction_editor: Node = get_node_or_null(destruction_editor_path)

func _ready() -> void:
	set_mode(Mode.Select)

func set_mode(mode: int) -> void:
	if mode == current_mode: return
	current_mode = mode
	emit_signal("mode_changed", mode)
	if road_editor and road_editor.has_method("set_active"):
		road_editor.set_active(mode == Mode.Road)
	if select_editor and select_editor.has_method("set_active"):
		select_editor.set_active(mode == Mode.Select)
	if destruction_editor and destruction_editor.has_method("set_active"):
		destruction_editor.set_active(mode == Mode.Destruction)
	print("editor mode: ", _mode_name(mode))

func _mode_name(mode: int) -> String:
	match mode:
		Mode.Road: return "road"
		Mode.Select: return "select"
		Mode.Destruction: return "destruction"
		Mode.Terrain: return "terrain"
	return "unknown"

func _input(event: InputEvent) -> void:
	if not (event is InputEventKey and event.pressed and not event.echo):
		return
	if (event.ctrl_pressed or event.meta_pressed) and event.keycode == KEY_S:
		if bridge:
			var ok: bool = bridge.save_world()
			print("ctrl+s saved: ", ok)
		get_viewport().set_input_as_handled()
		return
	if event.alt_pressed and event.keycode == KEY_R:
		set_mode(Mode.Road)
		get_viewport().set_input_as_handled()
		return
	match event.keycode:
		KEY_V:
			set_mode(Mode.Select)
			get_viewport().set_input_as_handled()
		KEY_B:
			set_mode(Mode.Destruction)
			get_viewport().set_input_as_handled()
		KEY_T:
			print("terrain mode: not yet implemented")
			get_viewport().set_input_as_handled()
