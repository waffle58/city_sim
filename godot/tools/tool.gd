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


## True when the tool uses Page Up and Page Down, which else tilt the camera.
func takes_page_keys() -> bool:
	return false


## True while the right button belongs to the tool instead of turning the camera.
func takes_right() -> bool:
	return false


func press_right(_point: Vector3) -> void:
	pass


func release_right() -> void:
	pass


## Undo the last unfinished step. False when there was nothing to cancel.
func cancel() -> bool:
	return false


## True when the key was used.
func key(_event: InputEventKey) -> bool:
	return false


func hint() -> String:
	return ""


## Empties one of the player's lakes, found at a spot over it.
func remove_lake(at: Vector2) -> bool:
	var level: float = bridge.get_lake_surface(at.x, at.y)
	if not bridge.remove_lake(bridge.get_lake_at(at.x, at.y)):
		return false
	manager.push_undo("remove lake", func() -> bool: return bridge.create_lake(at.x, at.y, level) >= 0,
		func() -> bool: return bridge.remove_lake(bridge.get_lake_at(at.x, at.y)))
	return true


## Fills in one of the player's rivers.
func remove_river(id: int) -> bool:
	var river: Dictionary = bridge.get_river(id)
	if river.is_empty() or not bridge.remove_river(id):
		return false
	manager.push_undo("remove river",
		func() -> bool: return bridge.create_river(river["path"], river["width"], river["depth"], id) >= 0,
		func() -> bool: return bridge.remove_river(id))
	return true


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
