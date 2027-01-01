extends "res://tools/tool.gd"
## Plants trees one by one or with a brush, and removes them with the right
## button, the forest's own trees as well as planted ones.

signal options_changed

const Overlay := preload("res://tools/overlay.gd")
enum Mode { SINGLE, BRUSH }
## Names in the renderer's species order.
const SPECIES := ["Sitka spruce", "Western hemlock", "Douglas-fir", "Red alder", "Young conifer", "Dead snag"]
const MIN_RADIUS := 4.0
const MAX_RADIUS := 150.0
const MIN_DENSITY := 0.05
const PLANTING := Color(0.45, 0.85, 0.55)
const FELLING := Color(0.95, 0.35, 0.3)
## A stroke is applied in steps, so its chunks are rebuilt a few times a second.
const STEP_SECONDS := 0.1

var mode := Mode.BRUSH
var radius := 30.0
## Share of a dense forest's trees.
var density := 0.5
## Species planted in single mode.
var species := 0
## Share of each species in the brush; 0 leaves it out.
var weights := PackedFloat32Array([1.0, 0.0, 0.0, 0.0, 0.0, 0.0])

var _mark: MeshInstance3D
var _point: Variant = null
## Where the stroke was last applied; INF starts a new line.
var _last := Vector2.INF
var _stroking := false
var _felling := false
var _elapsed := 0.0
## Kept on show until the pointer moves on.
var _said_at := Vector3.INF


func _ready() -> void:
	_mark = Overlay.instance(self, Color(FELLING, 0.85), 1)
	set_process(false)


func activate() -> void:
	set_process(true)


func deactivate() -> void:
	set_process(false)
	_finish()
	_mark.mesh = null
	manager.aids.clear()


func set_option(option: String, value: Variant) -> void:
	set(option, value)
	radius = clampf(radius, MIN_RADIUS, MAX_RADIUS)
	density = clampf(density, MIN_DENSITY, 1.0)
	manager.refresh()
	options_changed.emit()


## The last species left in the mix stays in it.
func set_weight(index: int, weight: float) -> void:
	var next := weights.duplicate()
	next[index] = clampf(weight, 0.0, 1.0)
	if Array(next).any(func(w: float) -> bool: return w > 0.0):
		weights = next
	options_changed.emit()


func hint() -> String:
	if mode == Mode.SINGLE:
		return "Click to plant a tree  |  Right-click a tree to remove it"
	return "Hold and drag to plant  |  Hold the right button to remove every tree in the circle"


func takes_right() -> bool:
	return true


func hover(point: Variant) -> void:
	_point = point
	_mark.mesh = null
	if point == null:
		_last = Vector2.INF
		manager.aids.show_brush(0.0)
		manager.show_readout("")
		return
	manager.aids.move_cursor(point)
	manager.aids.show_brush(radius if mode == Mode.BRUSH else 1.5, FELLING if _stroking and _felling else PLANTING)
	if mode == Mode.SINGLE:
		var tree := _tree_at(point)
		if not tree.is_empty():
			var foot: Vector3 = tree["at"]
			_mark.mesh = Overlay.ring(bridge, Vector2(foot.x, foot.z), 2.5, maxf(0.4, manager.metres_per_pixel() * 2.0))
	if _said_at != point:
		manager.show_readout("")


func press(point: Vector3, _event: InputEventMouseButton) -> void:
	if mode == Mode.BRUSH:
		_begin(false)
		return
	var problem := ""
	if not _render().find_tree(point.x, point.z, 1.5).is_empty():
		problem = "Too close to another tree"
	else:
		var only := PackedFloat32Array()
		only.resize(SPECIES.size())
		only[species] = 1.0
		bridge.begin_tree_stroke()
		problem = bridge.plant_tree(Vector2(point.x, point.z), only)
		_keep_undo("plant tree")
	if problem != "":
		_say(problem)


func release() -> void:
	_finish()


func press_right(point: Vector3) -> void:
	if mode == Mode.BRUSH:
		_begin(true)
		return
	var tree := _tree_at(point)
	if tree.is_empty():
		_say("No tree here")
		return
	bridge.begin_tree_stroke()
	bridge.fell_tree(tree)
	_keep_undo("remove tree")
	_mark.mesh = null
	manager.refresh()


func release_right() -> void:
	_finish()


func cancel() -> bool:
	if not _stroking:
		return false
	_stroking = false
	bridge.undo_tree_stroke(bridge.finish_tree_stroke())
	manager.refresh()
	return true


func _begin(felling: bool) -> void:
	_finish()
	_felling = felling
	_stroking = true
	_last = Vector2.INF
	bridge.begin_tree_stroke()
	_apply()
	manager.refresh()


func _finish() -> void:
	if not _stroking:
		return
	_apply()
	_stroking = false
	if not _keep_undo("remove trees" if _felling else "plant trees") and _point != null:
		_say("No trees here" if _felling else "No room for more trees here")
	manager.refresh()


func _process(delta: float) -> void:
	if not _stroking:
		return
	_elapsed += delta
	if _elapsed >= STEP_SECONDS:
		_apply()


## Brings the stroke up to the pointer. Resting in one place adds nothing.
func _apply() -> void:
	_elapsed = 0.0
	if _point == null:
		return
	var at := Vector2(_point.x, _point.z)
	if at == _last:
		return
	var from := at if _last == Vector2.INF else _last
	_last = at
	if _felling:
		bridge.fell_trees(from, at, radius)
	else:
		bridge.plant_trees(from, at, radius, density, weights)


## Ends the open stroke. False when it changed nothing.
func _keep_undo(label: String) -> bool:
	var token: int = bridge.finish_tree_stroke()
	if token < 0:
		return false
	manager.push_undo(label, bridge.undo_tree_stroke.bind(token), bridge.redo_tree_stroke.bind(token))
	return true


## The tree seen under the pointer, else the one standing closest to it.
func _tree_at(point: Vector3) -> Dictionary:
	var seen: Dictionary = _render().pick_tree(camera.global_position, point)
	if not seen.is_empty():
		return seen
	return _render().find_tree(point.x, point.z, clampf(manager.metres_per_pixel() * 14.0, 3.0, 30.0))


func _render() -> RefCounted:
	return bridge.get_world_render()


func _say(text: String) -> void:
	_said_at = _point if _point != null else Vector3.INF
	manager.show_readout(text, true)
