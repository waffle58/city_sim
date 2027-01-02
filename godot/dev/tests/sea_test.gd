extends Node
## Digs below sea level near the coast of a copy of the benchmark world: the sea
## comes only where a way leads. Pictures: captures/tests/sea_*.png.

const Main := preload("res://app/main.tscn")
const Session := preload("res://app/session.gd")
const TestWorlds := preload("res://dev/test_worlds.gd")
const SEA := 500.0
## Distance from the shore to the pit.
const INLAND := 330.0

var main: Node3D
var bridge: Node
var failures := 0


func _ready() -> void:
	Quality.persistent = false
	get_window().size = Vector2i(1920, 1080)
	var path := Session.absolute("res://../target/test_worlds").path_join("sea_test")
	TestWorlds.remove(path)
	DirAccess.make_dir_recursive_absolute(path.get_base_dir())
	var made: Dictionary = MapImporter.new().create_preset_world(path, Session.absolute(Session.PRESET_MAP), 40000.0)
	_check(made.get("error", "") == "", "world created")
	Session.save_path = path
	main = Main.instantiate()
	main.benchmark = true
	add_child(main)
	var began := Time.get_ticks_msec()
	await main.world_ready
	print("sea_test: loaded in %.1f s, %d pending" % [(Time.get_ticks_msec() - began) / 1000.0, main.pending_work()])
	bridge = main.bridge

	var found := _coast_spot()
	if found.is_empty():
		_check(false, "found a coast to dig at")
		return _finish()
	var shore: Vector2 = found["shore"]
	var inland: Vector2 = found["inland"]
	var side := inland.orthogonal()
	var pit := shore + inland * INLAND
	print("sea_test: shore %s, inland %s" % [shore, inland])
	await _shoot("sea_0_before", pit, inland, 1.0)

	# While the brush is down the pit must not fill for a moment either.
	_begin(1)
	_dig(1, pit - side * 40.0, pit + side * 40.0, 45.0, 490.0)
	await _shoot("sea_1_digging", pit, inland, 1.0)
	bridge.finish_terrain_stroke(1)
	var was_wet := false
	for frame in 60:
		await get_tree().process_frame
		was_wet = was_wet or _is_wet(pit)
	_check(bridge.get_terrain_height(pit.x, pit.y) < SEA - 5.0, "the pit is below sea level")
	_check(not was_wet, "an inland pit stays dry")
	_check(bridge.get_water_flow(pit.x, pit.y).is_empty(), "no water to ask about in the pit")
	_check(main.camera.surface_height(pit.x, pit.y) < SEA - 5.0, "the camera goes down into the pit")
	await _shoot("sea_2_pit", pit, inland, 1.0)
	await _shoot("sea_2_pit_far", pit, inland, 6.0)
	_look(Vector3(pit.x, 493.0, pit.y) - _flat(side) * 30.0, Vector3(pit.x, 496.0, pit.y) + _flat(side) * 40.0)
	await _settle()
	_check(not main.renderers["water"]._underwater.visible, "no underwater view in a dry pit")
	_save("sea_2_pit_inside")

	# Trees can stand in it.
	bridge.plant_trees(pit, pit, 25.0, 1.0, PackedFloat32Array([1, 1, 1, 0, 0]))
	await _settle()
	var tree: Dictionary = main.render.find_tree(pit.x, pit.y, 30.0)
	_check(not tree.is_empty() and tree["at"].y < SEA, "trees stand in the dry pit")
	await _shoot("sea_3_trees", pit, inland, 1.0)

	# A way from the sea floods it.
	_begin(2)
	_dig(2, shore - inland * 120.0, pit, 14.0, 492.0)
	bridge.finish_terrain_stroke(2)
	var highest := Vector2.ZERO
	for along in range(-120, int(INLAND)):
		var height: float = bridge.get_terrain_height(shore.x + inland.x * along, shore.y + inland.y * along)
		if height > highest.y:
			highest = Vector2(along, height)
	print("sea_test: highest bed of the trench %.1f at %d m" % [highest.y, highest.x])
	await _shoot("sea_4_trench", pit, inland, 1.0)
	_check(_is_wet(pit), "the trench floods the pit")
	_check(bridge.get_water_flow(pit.x, pit.y).get("kind", "") == "sea", "the sea is in the pit")
	_check(main.render.find_tree(pit.x, pit.y, 30.0).is_empty(), "no trees are left in the water")
	await _shoot("sea_4_trench_far", pit, inland, 6.0)
	_look(Vector3(pit.x, 495.0, pit.y), Vector3(pit.x, 494.0, pit.y) + _flat(side) * 40.0)
	await _settle()
	_check(main.renderers["water"]._underwater.visible, "underwater view in the flooded pit")

	# Filling the trench dries it again.
	_begin(3)
	var middle := shore + inland * INLAND * 0.5
	_dig(3, middle - side * 30.0, middle + side * 30.0, 30.0, 505.0)
	bridge.finish_terrain_stroke(3)
	await _shoot("sea_5_filled", pit, inland, 1.0)
	_check(not _is_wet(pit), "filling the trench dries the pit")
	_check(_is_wet(shore - inland * 100.0), "the sea itself stays")
	bridge.undo_terrain_stroke(3)
	await _settle()
	_check(_is_wet(pit), "undoing the filling floods it again")
	bridge.undo_terrain_stroke(2)
	await _settle()

	# A road across the trench dams it, and the game can say so.
	_check(not bridge.road_holds_ground(middle.x, middle.y, 20.0), "no road in the way yet")
	var left := middle - side * 90.0
	var right := middle + side * 90.0
	var across: Dictionary = bridge.add_road_segment(bridge.add_road_node(left.x, left.y), bridge.add_road_node(right.x, right.y), true, 1)
	_check(across.get("count", 0) > 0 and bridge.road_holds_ground(middle.x, middle.y, 20.0), "a road across holds the ground")
	_begin(5)
	_dig(5, shore - inland * 120.0, pit, 14.0, 492.0)
	bridge.finish_terrain_stroke(5)
	await _shoot("sea_5_road_dam", pit, inland, 1.0)
	print("sea_test: road over the trench at %.1f m" % bridge.get_terrain_height(middle.x, middle.y))
	_check(not _is_wet(middle), "no water over the road")
	_check(not _is_wet(pit), "the road keeps the sea out of the pit")
	bridge.undo_terrain_stroke(5)
	bridge.undo_terrain_stroke(1)
	await _settle()

	# A road in a cut below sea level.
	var from := pit - side * 170.0
	var to := pit + side * 170.0
	_begin(4)
	_dig(4, from, to, 22.0, 495.0)
	bridge.finish_terrain_stroke(4)
	await _settle()
	var road: Dictionary = bridge.add_road_segment(bridge.add_road_node(from.x, from.y), bridge.add_road_node(to.x, to.y), true, 1)
	_check(road.get("count", 0) > 0, "a road in the cut")
	await _shoot("sea_6_road", pit, inland, 1.0)
	_check(bridge.get_terrain_height(pit.x, pit.y) < SEA - 2.0 and not _is_wet(pit), "no water in the road's cut")
	_finish()


func _is_wet(at: Vector2) -> bool:
	return not is_nan(bridge.get_sea_surface(at.x, at.y))


func _begin(stroke: int) -> void:
	_check(bridge.begin_terrain_stroke(stroke), "stroke %d" % stroke)


func _dig(stroke: int, from: Vector2, to: Vector2, radius: float, level: float) -> void:
	for i in 2:
		bridge.apply_terrain_brush_sweep(stroke, from.x, from.y, to.x, to.y, radius, 1.0, 4, level)


## A shore with low, gentle ground behind it and no other water there.
func _coast_spot() -> Dictionary:
	var best := {}
	var best_cost := 60.0
	for z in range(-16000, 17000, 250):
		for x in range(-14000, 16000, 250):
			if not _is_wet(Vector2(x, z)):
				continue
			for direction: Vector2 in [Vector2.RIGHT, Vector2.DOWN, Vector2.UP]:
				var far := Vector2(x, z) + direction * 250.0
				if _is_wet(far) or bridge.get_terrain_height(far.x, far.y) < SEA:
					continue
				var shore := Vector2(x, z)
				while _is_wet(shore):
					shore += direction * 5.0
				var highest := 0.0
				var lowest := INF
				for along in range(40, int(INLAND) + 160, 30):
					for across in [-170.0, -60.0, 0.0, 60.0, 170.0]:
						var at: Vector2 = shore + direction * along + direction.orthogonal() * across
						var height: float = bridge.get_terrain_height(at.x, at.y)
						highest = maxf(highest, height)
						lowest = minf(lowest, height)
						if not bridge.get_water_flow(at.x, at.y).is_empty():
							lowest = -INF
				# A road would dam the trench.
				for along in range(-120, int(INLAND) + 60, 20):
					var at := shore + direction * along
					if bridge.road_holds_ground(at.x, at.y, 60.0):
						lowest = -INF
				if lowest > SEA + 1.0 and highest - SEA < best_cost:
					best_cost = highest - SEA
					best = {"shore": shore, "inland": direction}
	print("sea_test: highest ground there %.1f m" % best_cost)
	return best


func _flat(at: Vector2) -> Vector3:
	return Vector3(at.x, 0.0, at.y)


func _look(eye: Vector3, target: Vector3) -> void:
	var camera: Camera3D = main.camera
	camera.look_at_from_position(eye, target)
	camera.near = 0.5
	camera.far = 120000.0


func _shoot(title: String, pit: Vector2, inland: Vector2, far: float) -> void:
	var back := inland * 210.0 + inland.orthogonal() * 150.0
	_look(_flat(pit + back * far) + Vector3.UP * (SEA + 150.0 * far), _flat(pit - inland * 60.0) + Vector3.UP * SEA)
	await _settle()
	_save(title)
	if far == 1.0:
		# From nearly overhead, where trees do not hide the trench.
		_look(_flat(pit - inland * 130.0) + Vector3.UP * (SEA + 420.0), _flat(pit - inland * 170.0) + Vector3.UP * SEA)
		await _settle()
		_save(title + "_above")


func _settle() -> void:
	var calm := 0
	while calm < 20:
		await get_tree().process_frame
		calm = calm + 1 if main.pending_work() == 0 else 0
	await get_tree().create_timer(0.4).timeout


func _save(title: String) -> void:
	var folder := Session.absolute("res://../captures/tests")
	DirAccess.make_dir_recursive_absolute(folder)
	get_viewport().get_texture().get_image().save_png(folder.path_join(title + ".png"))


func _check(passed: bool, what: String) -> void:
	print("sea_test: %s  %s" % ["ok  " if passed else "FAIL", what])
	failures += 0 if passed else 1


func _finish() -> void:
	print("sea_test: %d failures" % failures)
	get_tree().quit(1 if failures > 0 else 0)
