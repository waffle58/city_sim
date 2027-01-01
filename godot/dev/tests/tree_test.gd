extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/tree_test.tscn
## Plants and removes trees with the mouse in a copy of the benchmark world:
## one by one, with the brush, undo, redo and saving.
## Pictures: captures/tests/trees_*.png.

const TestWorlds := preload("res://dev/test_worlds.gd")
const GAME := preload("res://app/main.tscn")

var main: Node3D
var tool: Node3D
var spot := Vector2.INF


func run() -> void:
	Session.save_path = fresh_world("cape")
	await _open()
	spot = _wooded_spot()
	check(spot != Vector2.INF, "a level wooded place is found: %s" % spot)
	if spot == Vector2.INF:
		return
	main.camera.jump_to(spot, 420.0)
	await _settle()
	await click(center_of(main.ui._tool_buttons["trees"]))
	tool = main.tools.tools["trees"]
	check(main.tools.active_name == "trees" and main.ui._options["trees"].visible, "the rail opens the tree tool")
	var panel: Control = main.ui._options["trees"]
	await click(center_of(panel._brush))
	tool.set_option("radius", 40.0)
	tool.set_option("density", 1.0)
	var middle := _screen(spot)
	await move_mouse(middle)
	await seconds(0.3)
	await shot("trees_before")

	main.camera.jump_to(spot, 45.0)
	await _settle()
	var floor_before := _undergrowth(spot)
	await shot("trees_floor_before")
	main.camera.jump_to(spot, 420.0)
	await _settle()
	await move_mouse(middle)

	# Clear a strip of the natural forest with the right button.
	var before := _trees()
	var yaw: float = main.camera.yaw
	check(before > 60, "forest stands here: %d trees" % before)
	var reach := Vector2(90, 0)
	var times := await _stroke(middle - reach, middle + reach, MOUSE_BUTTON_RIGHT)
	await _settle()
	check(_trees() == 0, "the right button clears the circle: %d left" % _trees())
	check(is_equal_approx(main.camera.yaw, yaw), "the camera did not turn")
	check(main.has_unsaved_changes(), "felling counts as an unsaved change")
	check(main.tools.undo_label() == "remove trees" and main.tools._undo.size() == 1, "one stroke is one step")
	print("tree_test: felling, frames %s" % times)
	await shot("trees_felled")
	await _ctrl(KEY_Z)
	await _settle()
	check(_trees() == before, "Ctrl+Z brings the forest back: %d" % _trees())
	await click(center_of(main.ui._redo_button))
	await _settle()
	check(_trees() == 0, "redo clears it again")
	main.camera.jump_to(spot, 45.0)
	await _settle()
	var floor_after := _undergrowth(spot)
	check(floor_after < floor_before * 0.5, "the forest floor goes with the trees: %d of %d plants left" % [floor_after, floor_before])
	await shot("trees_floor_felled")
	main.camera.jump_to(spot, 420.0)
	await _settle()

	# Plant a mix: two parts alder, one part spruce.
	tool.set_weight(3, 1.0)
	tool.set_weight(0, 0.5)
	times = await _stroke(middle - reach, middle + reach, MOUSE_BUTTON_LEFT)
	print("tree_test: planting, frames %s" % times)
	await _settle()
	var planted: int = main.bridge.get_planted_tree_count()
	var counts := _by_species()
	check(planted > 100 and _trees() > 100, "the brush plants: %d, %s in the circle" % [planted, counts])
	check(counts[3] > counts[0] and counts[0] > 0 and counts[1] + counts[2] + counts[4] + counts[5] == 0, "the mix follows the shares")
	await move_mouse(middle)
	await shot("trees_planted")
	await _stroke(middle - reach, middle + reach, MOUSE_BUTTON_LEFT)
	check(main.bridge.get_planted_tree_count() == planted, "painting again stacks no trees")
	await click(center_of(main.ui._undo_button))
	check(main.bridge.get_planted_tree_count() == 0, "undo takes the whole stroke")

	# One at a time, on the cleared strip.
	await click(center_of(panel._single))
	await click(center_of(panel._cards[2]))
	check(tool.species == 2, "a card chooses the species")
	await click(middle)
	check(main.bridge.get_planted_tree_count() == 1, "a click plants one tree")
	await click(middle)
	check(main.bridge.get_planted_tree_count() == 1, "not on top of another")
	await _settle()
	await shot("trees_single")
	# Aim at the crown, well above the foot.
	await click(_screen(spot, 12.0), MOUSE_BUTTON_RIGHT)
	check(main.bridge.get_planted_tree_count() == 0, "a right click on the crown removes it")
	check(main.tools.undo_label() == "remove tree", "single edits undo as well")
	await click(center_of(main.ui._undo_button))
	check(main.bridge.get_planted_tree_count() == 1, "undo restores the tree")

	check(main.save_city() and not main.has_unsaved_changes(), "saved")
	main.queue_free()
	await frames(3)
	await _open()
	main.camera.jump_to(spot, 420.0)
	await _settle()
	check(main.bridge.get_planted_tree_count() == 1 and _trees() == 1, "after loading: %d planted, %d in the circle" % [main.bridge.get_planted_tree_count(), _trees()])
	# From high up the forest is a skin over the ground; the gap shows in it too.
	main.camera.jump_to(spot, 4500.0)
	await _settle()
	await shot("trees_far")
	main.queue_free()
	await frames(3)
	TestWorlds.remove(Session.save_path)


## Ferns, logs and the like in the cells around a spot.
func _undergrowth(around: Vector2) -> int:
	var count := 0
	for layer: Dictionary in main.renderers["vegetation"]._scatter._layers:
		for cell: Vector2i in layer["cells"]:
			if ((Vector2(cell) + Vector2(0.5, 0.5)) * layer["cell"]).distance_to(around) < 20.0:
				for buffer: PackedFloat32Array in layer["cells"][cell]:
					count += buffer.size() / 16
	return count


func _open() -> void:
	main = GAME.instantiate()
	add_child(main)
	await main.world_ready


func _settle() -> void:
	var calm := 0
	for i in 2000:
		await get_tree().process_frame
		calm = calm + 1 if main.pending_work() == 0 else 0
		if calm > 20:
			return
	check(false, "the forest settles")


## Level, dry, and wooded all round.
func _wooded_spot() -> Vector2:
	var render: RefCounted = main.render
	for x in range(2000, 12000, 300):
		for z in range(-2000, 9000, 300):
			var good := true
			for off: Vector2 in [Vector2.ZERO, Vector2(70, 0), Vector2(-70, 0), Vector2(0, 50), Vector2(0, -50)]:
				var at := Vector2(x, z) + off
				good = good and main.bridge.get_terrain_slope_degrees(at.x, at.y) < 8.0 \
					and main.bridge.get_water_flow(at.x, at.y).is_empty() and not render.find_tree(at.x, at.y, 9.0).is_empty()
			if good:
				return Vector2(x, z)
	return Vector2.INF


func _screen(at: Vector2, above := 0.0) -> Vector2:
	return main.camera.unproject_position(Vector3(at.x, main.bridge.get_terrain_height(at.x, at.y) + above, at.y))


## Drags without the pauses of `drag`; returns the median and slowest frame in ms.
func _stroke(from: Vector2, to: Vector2, button: MouseButton) -> String:
	await move_mouse(from)
	await mouse_button(button, true, from)
	var times: Array[float] = []
	for step in 61:
		var began := Time.get_ticks_usec()
		await move_mouse(from.lerp(to, step / 60.0), 1 << (button - 1))
		times.append((Time.get_ticks_usec() - began) / 2000.0)
	await seconds(0.15)
	await mouse_button(button, false, to)
	times.sort()
	return "median %.1f ms, slowest %.1f ms" % [times[30], times[60]]


func _by_species() -> PackedInt32Array:
	var out := PackedInt32Array([0, 0, 0, 0, 0, 0])
	for chunk: Dictionary in main.renderers["vegetation"]._chunks.values():
		for kind in 6:
			var list: PackedFloat32Array = chunk["species"][kind]
			for i in range(0, list.size(), 16):
				if Vector2(list[i + 3], list[i + 11]).distance_to(spot) < 38.0:
					out[kind] += 1
	return out


func _trees() -> int:
	var total := 0
	for count in _by_species():
		total += count
	return total


func _ctrl(code: Key) -> void:
	await key(code, true)
