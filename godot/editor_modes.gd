extends Node

## Global editor mode manager.
## Owns which tool is active: Road / Select / Destruction / Terrain.
## Broad modes use single-letter keys (V/B/T); Road uses Alt+R because it will become a Build sub-tool. Sub-tools (snap, angle, etc.)
## are handled by their owning editors via Alt+letter — see road_editor.gd.

enum Mode { Home = -1, Road = 0, Select = 1, Destruction = 2, Terrain = 3 }

@export var bridge_path: NodePath = "../CityBridge"
@export var road_editor_path: NodePath = "../RoadEditor"
@export var select_editor_path: NodePath = "../SelectEditor"
@export var destruction_editor_path: NodePath = "../DestructionEditor"
@export var terrain_editor_path: NodePath = "../Terrain"

signal mode_changed(new_mode: int)

var current_mode: int = Mode.Home

@onready var bridge: Node = get_node_or_null(bridge_path)
@onready var road_editor: Node = get_node_or_null(road_editor_path)
@onready var select_editor: Node = get_node_or_null(select_editor_path)
@onready var destruction_editor: Node = get_node_or_null(destruction_editor_path)
@onready var terrain_editor: Node = get_node_or_null(terrain_editor_path)

func _ready() -> void:
	set_mode(Mode.Home)

func set_mode(mode: int) -> void:
	if mode == current_mode: return
	if mode < Mode.Home or mode > Mode.Terrain: return
	current_mode = mode
	emit_signal("mode_changed", mode)
	if road_editor and road_editor.has_method("set_active"):
		road_editor.set_active(mode == Mode.Road)
	if select_editor and select_editor.has_method("set_active"):
		select_editor.set_active(mode == Mode.Select)
	if destruction_editor and destruction_editor.has_method("set_active"):
		destruction_editor.set_active(mode == Mode.Destruction)
	if terrain_editor and terrain_editor.has_method("set_active"):
		terrain_editor.set_active(mode == Mode.Terrain)
	print("editor mode: ", _mode_name(mode))

func _mode_name(mode: int) -> String:
	match mode:
		Mode.Home: return "home"
		Mode.Road: return "road"
		Mode.Select: return "select"
		Mode.Destruction: return "destruction"
		Mode.Terrain: return "terrain"
	return "unknown"

func _unhandled_key_input(event: InputEvent) -> void:
	if not (event is InputEventKey and event.pressed and not event.echo):
		return
	# Text entry owns keyboard input. In particular, typing V/R/B/T or WASD
	# into profile fields must never activate editor or camera shortcuts.
	var focus_owner := get_viewport().gui_get_focus_owner()
	if focus_owner is LineEdit or focus_owner is TextEdit:
		return
	if event.keycode == KEY_ESCAPE and not event.alt_pressed and not event.ctrl_pressed and not event.meta_pressed:
		if current_mode == Mode.Select and select_editor != null and not select_editor.selection.is_empty():
			return # SelectEditor consumes Escape to clear the current selection.
		if current_mode == Mode.Road and road_editor != null and road_editor.has_in_progress_action():
			return # RoadEditor consumes Escape to cancel the current chain/curve.
		set_mode(Mode.Home)
		get_viewport().set_input_as_handled()
		return
	if (event.ctrl_pressed or event.meta_pressed) and event.keycode == KEY_S:
		if bridge:
			var ok: bool = bridge.save_world()
			print("ctrl+s saved: ", ok)
		get_viewport().set_input_as_handled()
		return
	if event.alt_pressed and event.keycode == KEY_R:
		set_mode(Mode.Home if current_mode == Mode.Road else Mode.Road)
		get_viewport().set_input_as_handled()
		return
	match event.keycode:
		KEY_V:
			set_mode(Mode.Home if current_mode == Mode.Select else Mode.Select)
			get_viewport().set_input_as_handled()
		KEY_B:
			set_mode(Mode.Home if current_mode == Mode.Destruction else Mode.Destruction)
			get_viewport().set_input_as_handled()
		KEY_T:
			set_mode(Mode.Home if current_mode == Mode.Terrain else Mode.Terrain)
			get_viewport().set_input_as_handled()
