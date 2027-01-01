extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/tool_cost_test.tscn
## Main-thread cost of the previews and edits on the real terrain.

const TestWorlds := preload("res://dev/test_worlds.gd")
const PREVIEW_LIMIT_MS := 4.0
const EDIT_LIMIT_MS := 25.0

var main: Node3D


func run() -> void:
	Session.save_path = fresh_world("cape")
	main = preload("res://app/main.tscn").instantiate()
	add_child(main)
	await main.world_ready
	var tools: Node3D = main.tools
	var spot: Vector2 = main._level_spot()
	main.camera.jump_to(spot, 900.0)
	await seconds(0.5)
	tools.use("road")
	var road: Node3D = tools.tools["road"]
	var event := InputEventMouseButton.new()
	_hover(road, spot + Vector2(-300, 0))
	var before: int = main.bridge.get_road_segment_count()
	road.press(_point(spot + Vector2(-300, 0)), event)
	_time("600 m road preview", PREVIEW_LIMIT_MS, func(step: int) -> void: _hover(road, spot + Vector2(300, step * 7.0)))
	_hover(road, spot + Vector2(300, 0))
	_time("building a 600 m road", EDIT_LIMIT_MS, func(_step: int) -> void: road.press(_point(spot + Vector2(300, 0)), event), 1)
	road.cancel()
	check(main.bridge.get_road_segment_count() > before, "road is built on real terrain")
	tools.use("lake")
	var lake: Node3D = tools.tools["lake"]
	_time("lake hover on dry ground", PREVIEW_LIMIT_MS, func(step: int) -> void: _hover(lake, spot + Vector2(step * 7.0, 250)))
	tools.use("select")
	var select: Node3D = tools.tools["select"]
	select.selection = [{"kind": "node", "id": int(main.bridge.pick_road_node(spot.x + 300, spot.y, 40.0)["id"])}] as Array[Dictionary]
	_time("moving a road end", EDIT_LIMIT_MS, func(_step: int) -> void: select._move_nodes(Vector2(0, 2)))
	tools.use("terrain")
	var terrain: Node3D = tools.tools["terrain"]
	terrain.set_option("radius", 100.0)
	terrain.press(_point(spot + Vector2(0, 250)), event)
	_time("200 m wide brush", EDIT_LIMIT_MS, func(step: int) -> void:
		terrain._point = _point(spot + Vector2(step * 3.0, 250))
		terrain._elapsed = 1.0
		terrain._process(0.05))
	_time("finishing the stroke", EDIT_LIMIT_MS, func(_step: int) -> void: terrain.release(), 1)
	_time("undoing the stroke", EDIT_LIMIT_MS, func(_step: int) -> void: tools.undo(), 1)
	_lake_round_trip(tools, spot + Vector2(0, -300), event)
	TestWorlds.remove(Session.save_path)


func _lake_round_trip(tools: Node3D, at: Vector2, event: InputEventMouseButton) -> void:
	var bridge: Node = main.bridge
	bridge.begin_terrain_stroke(901)
	for i in 6:
		bridge.apply_terrain_brush_sweep(901, at.x - 60, at.y, at.x + 60, at.y, 70.0, 1.5, 1, 0.0)
	bridge.finish_terrain_stroke(901)
	tools.use("lake")
	var lake: Node3D = tools.tools["lake"]
	_time("filling a pit", EDIT_LIMIT_MS * 10.0, func(_step: int) -> void: lake.press(_point(at), event), 1)
	check(bridge.get_lake_at(at.x, at.y) >= 0, "the lake tool makes a lake")
	lake.press(_point(at), event)
	check(bridge.get_lake_at(at.x, at.y) < 0, "a second click removes it")
	tools.undo()
	check(bridge.get_lake_at(at.x, at.y) >= 0, "undo brings it back")
	tools.undo()
	check(bridge.get_lake_at(at.x, at.y) < 0, "undo takes the new lake away")


func _point(at: Vector2) -> Vector3:
	return Vector3(at.x, main.bridge.get_terrain_height(at.x, at.y), at.y)


func _hover(tool: Node3D, at: Vector2) -> void:
	tool.hover(_point(at))


func _time(what: String, limit: float, action: Callable, rounds := 20) -> void:
	var total := 0.0
	var worst := 0.0
	for step in rounds:
		var began := Time.get_ticks_usec()
		action.call(step)
		var took := (Time.get_ticks_usec() - began) / 1000.0
		total += took
		worst = maxf(worst, took)
	check(total / rounds <= limit, "%s: %.2f ms, worst %.2f ms" % [what, total / rounds, worst])
