extends Node3D
## Base of every editing tool. The manager feeds it one shared ground pick, so
## tools never read the mouse themselves.

var manager: Node3D
var bridge: Node
var camera: Camera3D


func activate() -> void:
	pass


func deactivate() -> void:
	pass


## The pointer or the scene moved. `point` is a Vector3, or null off the ground.
func hover(_point: Variant) -> void:
	pass


func press(_point: Vector3, _event: InputEventMouseButton) -> void:
	pass


func release() -> void:
	pass


## Undo the last unfinished step. False when there was nothing to cancel.
func cancel() -> bool:
	return false


## True when the key was used.
func key(_event: InputEventKey) -> bool:
	return false


func hint() -> String:
	return ""


## Run an edit of the road graph; it joins the undo list if it changed anything.
func edit_roads(label: String, edit: Callable) -> void:
	var token: int = bridge.snapshot_roads()
	var revision: int = bridge.get_roads_revision()
	edit.call()
	keep_road_undo(label, token, revision)


func keep_road_undo(label: String, token: int, revision: int) -> void:
	if bridge.get_roads_revision() == revision:
		bridge.drop_road_snapshot(token)
	else:
		manager.push_undo(label, bridge.restore_roads.bind(token))
