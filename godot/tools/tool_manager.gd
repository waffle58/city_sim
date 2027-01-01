extends Node3D
## Holds the one active tool, picks the ground for it and keeps the undo list.

signal tool_changed(tool_name: String)
signal hint_changed(text: String)
signal notice(text: String)
## Short text shown beside the cursor; empty hides it.
signal readout_changed(text: String, warning: bool)
signal undo_changed(label: String)
## Escape was pressed with nothing left to cancel.
signal escape_unused

const TOOLS := {
	"select": preload("res://tools/select_tool.gd"),
	"road": preload("res://tools/road_tool.gd"),
	"terrain": preload("res://tools/terrain_tool.gd"),
	"bulldoze": preload("res://tools/bulldoze_tool.gd"),
	"lake": preload("res://tools/lake_tool.gd"),
	"river": preload("res://tools/river_tool.gd"),
	"trees": preload("res://tools/tree_tool.gd"),
}
const SHORTCUTS := {KEY_V: "select", KEY_R: "road", KEY_T: "terrain", KEY_B: "bulldoze"}
const GroundOverlay := preload("res://world/overlays/ground_overlay.gd")
const CLICK_SLOP := 6.0
const UNDO_LIMIT := 64

var bridge: Node
var camera: Camera3D
var tools := {}
var active_name := ""
var active: Node3D
## Last mouse position in interface units.
var pointer := Vector2(-1, -1)
## Ground painting shared by the tools: grid, brush, contours and slope.
var aids: MeshInstance3D

var _undo: Array[Dictionary] = []
var _redo: Array[Dictionary] = []
## Road graph revision after the last undo or redo; another edit voids redo.
var _history_revision := -1
var _right_press := Vector2.INF
var _last_pick_key := []
var _hint := ""
var _dragging := false
var _right_dragging := false


func setup(city_bridge: Node, main_camera: Camera3D) -> void:
	bridge = city_bridge
	camera = main_camera
	aids = GroundOverlay.new()
	add_child(aids)
	for tool_name: String in TOOLS:
		var tool: Node3D = TOOLS[tool_name].new()
		tool.name = tool_name.to_pascal_case()
		tool.manager = self
		tool.bridge = bridge
		tool.camera = camera
		tools[tool_name] = tool
		add_child(tool)
	use("select")


func use(tool_name: String) -> void:
	if tool_name == active_name:
		return
	if active != null:
		while active.cancel():
			pass
		active.deactivate()
	readout_changed.emit("", false)
	active_name = tool_name
	active = tools[tool_name]
	active.activate()
	camera.tilt_keys = not active.takes_page_keys()
	_last_pick_key = []
	tool_changed.emit(tool_name)


## Drop every unfinished step, for example before saving.
func cancel_all() -> void:
	if active != null:
		while active.cancel():
			pass


## `redo` is needed only for edits outside the road graph; road edits are redone
## from a snapshot taken when they are undone.
func push_undo(label: String, action: Callable, redo_action := Callable()) -> void:
	_forget_redo()
	_undo.append({"label": label, "undo": action, "redo": redo_action})
	if _undo.size() > UNDO_LIMIT:
		_undo.pop_front()
	undo_changed.emit(label)


func undo() -> void:
	cancel_all()
	if _undo.is_empty():
		notice.emit("Nothing to undo")
		return
	var entry: Dictionary = _undo.pop_back()
	_step(entry, "undo", "redo", _redo, "Undid: ", "Could not undo: ")


func redo() -> void:
	cancel_all()
	if not _redo.is_empty() and _redo.back()["token"] >= 0 and bridge.get_roads_revision() != _history_revision:
		_forget_redo()
	if _redo.is_empty():
		notice.emit("Nothing to redo")
		undo_changed.emit(undo_label())
		return
	var entry: Dictionary = _redo.pop_back()
	_step(entry, "redo", "undo", _undo, "Redid: ", "Could not redo: ")


func undo_label() -> String:
	return _undo.back()["label"] if not _undo.is_empty() else ""


func redo_label() -> String:
	return _redo.back()["label"] if not _redo.is_empty() else ""


## Run one side of `entry` and put its reverse on `onto`.
func _step(entry: Dictionary, now: String, back: String, onto: Array[Dictionary], done: String, failed: String) -> void:
	var reverse: Callable = entry[back]
	var token := -1
	var revision: int = bridge.get_roads_revision()
	if not reverse.is_valid():
		token = bridge.snapshot_roads()
	var ok: bool = entry[now].call()
	var kept: bool = ok and (reverse.is_valid() or bridge.get_roads_revision() != revision)
	if token >= 0:
		if kept:
			reverse = bridge.restore_roads.bind(token)
		else:
			bridge.drop_road_snapshot(token)
	if kept:
		var next := {"label": entry["label"], "token": token}
		next[now] = entry[now] if token < 0 else Callable()
		next[back] = reverse
		onto.append(next)
	elif now == "undo":
		_forget_redo()
	_history_revision = bridge.get_roads_revision()
	notice.emit((done if ok else failed) + entry["label"])
	undo_changed.emit(undo_label())
	_last_pick_key = []


func _forget_redo() -> void:
	for entry: Dictionary in _redo:
		if entry["token"] >= 0:
			bridge.drop_road_snapshot(entry["token"])
	_redo.clear()


func show_readout(text: String, warning := false) -> void:
	readout_changed.emit(text, warning)


## Screen sizes turned into metres at the focus, so snapping feels the same at any zoom.
func metres_per_pixel() -> float:
	return 2.0 * camera.distance * tan(deg_to_rad(camera.fov * 0.5)) / get_viewport().get_visible_rect().size.y


func _process(_delta: float) -> void:
	if active == null:
		return
	if active.hint() != _hint:
		_hint = active.hint()
		hint_changed.emit(_hint)
	var covered := not (_dragging or _right_dragging) and get_viewport().gui_get_hovered_control() != null
	var key := [pointer, camera.global_transform, bridge.get_roads_revision(), bridge.get_terrain_revision(), covered]
	if key == _last_pick_key:
		return
	_last_pick_key = key
	active.hover(null if covered else camera.pick_ground(pointer))


## Tools call this when an option changed the preview without the pointer moving.
func refresh() -> void:
	_last_pick_key = []


func _input(event: InputEvent) -> void:
	if event is InputEventMouse:
		pointer = event.position
	if _dragging and event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and not event.pressed:
		_dragging = false
		active.release()
	if _right_dragging and event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_RIGHT and not event.pressed:
		_right_dragging = false
		active.release_right()


func _unhandled_input(event: InputEvent) -> void:
	if active == null:
		return
	if event is InputEventMouseButton:
		if event.button_index == MOUSE_BUTTON_LEFT and event.pressed:
			get_viewport().gui_release_focus()
			var point: Variant = camera.pick_ground(event.position)
			if point != null:
				_dragging = true
				active.hover(point)
				active.press(point, event)
		elif event.button_index == MOUSE_BUTTON_RIGHT:
			if event.pressed and active.takes_right():
				# Handled here, so the camera does not turn.
				get_viewport().set_input_as_handled()
				get_viewport().gui_release_focus()
				var point: Variant = camera.pick_ground(event.position)
				if point != null and not _dragging:
					_right_dragging = true
					active.hover(point)
					active.press_right(point)
			elif active.takes_right():
				pass
			elif event.pressed:
				_right_press = event.position
			elif event.position.distance_to(_right_press) < CLICK_SLOP:
				active.cancel()
				refresh()
	elif event is InputEventKey and event.pressed and not event.echo:
		if _key(event):
			refresh()
			get_viewport().set_input_as_handled()


func _key(event: InputEventKey) -> bool:
	if event.keycode == KEY_ESCAPE:
		if active.cancel():
			return true
		if active_name != "select":
			use("select")
		else:
			escape_unused.emit()
		return true
	if event.ctrl_pressed:
		if event.keycode == KEY_Y or (event.keycode == KEY_Z and event.shift_pressed):
			redo()
			return true
		if event.keycode == KEY_Z:
			undo()
			return true
		return false
	if active.key(event):
		return true
	if SHORTCUTS.has(event.physical_keycode):
		use(SHORTCUTS[event.physical_keycode])
		return true
	return false
