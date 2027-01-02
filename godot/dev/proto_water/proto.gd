extends "res://dev/bench.gd"
## W1 throwaway prototype: settled water that is shown filling. Nothing here is used by the game.
## Visible: docs/planning/w1/watch_water.cmd. Recorded: --record=dam,flat,trench or --survey=1.
## The end state is found first (the game's own lake search); after that only shader numbers move.

const Shaders := preload("res://dev/proto_water/proto_shaders.gd")
const SEA := 500.0
## Basin sites found on a 20 m grid: centre of the wall, its direction, which side holds the water.
const SITES := {
	"dam": {"at": Vector2(13560, 6360), "deg": 135.0, "side": 1.0, "high": 18.0},
	"dam_b": {"at": Vector2(4960, 15560), "deg": 0.0, "side": 1.0, "high": 18.0},
	"dam_c": {"at": Vector2(11200, -4960), "deg": 60.0, "side": 1.0, "high": 18.0},
	"dam_d": {"at": Vector2(6120, -5680), "deg": 30.0, "side": -1.0, "high": 18.0},
	"flat": {"at": Vector2(-4640, 7920), "deg": 135.0, "side": -1.0, "high": 5.0},
	"big": {"at": Vector2(14080, 5920), "deg": 15.0, "side": 1.0, "high": 27.0},
}
const TRENCH := {"shore": Vector2(-2755.772, -9164.229), "pit": Vector2(-2480, -9440)}
const TRENCH_BED := 496.8
const PIT_BED := 490.0
const PIT_RADIUS := 78.0

var water: Node3D
var ready_scenes := {}
var active := {}
var elapsed := 0.0
var duration := 10.0
var running := false
var _busy := false
var label: Label
var interactive := false
var _stroke := 100
var _flooded := -1
var _tree_materials: Array[ShaderMaterial] = []


func _ready() -> void:
	options["record"] = ""
	options["survey"] = ""
	options["watch"] = ""
	process_priority = 100
	super()


func _run() -> void:
	interactive = options["record"] == "" and options["survey"] == ""
	var world := _prepare_world()
	if world == "":
		return
	output = Session.absolute("res://../captures/proto_water")
	DirAccess.make_dir_recursive_absolute(output)
	Quality.persistent = false
	Quality.use_preset(Quality.Preset.MEDIUM)
	Quality.weather = 1
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_ENABLED if interactive else DisplayServer.VSYNC_DISABLED)
	get_window().mode = Window.MODE_WINDOWED
	if not interactive:
		get_window().borderless = true
		get_window().size = Vector2i(1920, 1080)
	Session.save_path = world
	main = Main.instantiate()
	main.benchmark = true
	main.fixed_hour = 14.0
	add_child(main)
	camera = main.camera
	await main.world_opened
	_aim(Vector3(13560, 700, 6360), Vector3(13300, 540, 6100))
	await main.world_ready
	water = main.renderers["water"]
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	print("proto: ", RenderingServer.get_video_adapter_name())
	_patch_trees()
	if options["survey"] == "sites":
		_find_trench_sites()
		return get_tree().quit()
	if options["survey"] == "search":
		_time_searches()
		return get_tree().quit()
	if options["survey"] != "":
		for key: String in options["survey"].split(","):
			await _survey(key)
		return get_tree().quit()
	if not interactive:
		for key: String in options["record"].split(","):
			await _record(key)
		return get_tree().quit()
	_add_buttons()
	if options["watch"] == "test":
		await _check_watching()
		return
	_play("dam", 10.0)


# --- ground -----------------------------------------------------------------

func _h(at: Vector2) -> float:
	return main.bridge.get_terrain_height(at.x, at.y)


func _stroke_level(from: Vector2, to: Vector2, radius: float, y: float) -> void:
	main.bridge.apply_terrain_brush_sweep(_stroke, from.x, from.y, to.x, to.y, radius, 1.0, 4, y)


func _begin() -> void:
	_stroke += 1
	main.bridge.begin_terrain_stroke(_stroke)
	main.bridge.begin_tree_stroke()


func _end() -> void:
	main.bridge.finish_terrain_stroke(_stroke)
	main.bridge.finish_tree_stroke()


## Raises an earth wall in steps, wide at the foot, each reaching into the valley sides.
func _wall(site: Dictionary) -> Dictionary:
	var axis := Vector2.from_angle(deg_to_rad(site["deg"]))
	var up: Vector2 = Vector2(-axis.y, axis.x) * site["side"]
	var centre: Vector2 = site["at"]
	for i in range(-15, 16):
		if _h(site["at"] + axis * i * 4.0) < _h(centre):
			centre = site["at"] + axis * i * 4.0
	var bed := _h(centre)
	var top: float = bed + site["high"] + 2.0
	var before := Time.get_ticks_usec()
	_begin()
	var steps := 6
	for i in steps:
		var part := (i + 1.0) / steps
		var y := lerpf(bed, top, part)
		var ends: Array[Vector2] = []
		for sense: float in [-1.0, 1.0]:
			var along := 0.0
			while along < 500.0 and _h(centre + axis * sense * along) < y:
				along += 4.0
			ends.append(centre + axis * sense * along)
		var radius: float = 9.0 + (top - y) * 2.0
		if i == 0:
			main.bridge.fell_trees(ends[0] - axis * 30.0, ends[1] + axis * 30.0, radius + 25.0)
		_stroke_level(ends[0], ends[1], radius, y)
		if i == steps - 1:
			main.bridge.fell_trees(ends[0], ends[1], 30.0)
	_end()
	var took := (Time.get_ticks_usec() - before) / 1000.0
	var foot: Vector2 = centre + up * (float(site["high"]) * 2.0 + 30.0)
	return {"axis": axis, "up": up, "centre": centre, "bed": bed, "top": top, "foot": foot, "stroke_ms": took}


# --- lakes --------------------------------------------------------------------

func _build_lake(key: String) -> Dictionary:
	var site: Dictionary = SITES[key]
	var out := _wall(site)
	# The trees of the whole basin must be there before the lake is made: see _hold_trees.
	_go(key, out)
	await _stream_all()
	var foot: Vector2 = out["foot"]
	var t := Time.get_ticks_usec()
	var probe: Dictionary = main.bridge.probe_lake(foot.x, foot.y)
	out["probe_ms"] = (Time.get_ticks_usec() - t) / 1000.0
	out["probe"] = probe
	if not probe["ok"]:
		return out
	var level: float = minf(probe["max_y"] - 0.2, out["bed"] + site["high"])
	t = Time.get_ticks_usec()
	var id: int = main.bridge.create_lake(foot.x, foot.y, level)
	out["create_ms"] = (Time.get_ticks_usec() - t) / 1000.0
	out["held"] = _hold_trees()
	t = Time.get_ticks_usec()
	var data: Dictionary
	for lake: Dictionary in main.render.get_player_lakes():
		if lake["id"] == id:
			data = lake
	out["sheet_ms"] = (Time.get_ticks_usec() - t) / 1000.0
	if data.is_empty():
		out["probe"] = {"ok": false, "reason": "not created"}
		return out
	out["id"] = id
	out["low"] = probe["ground_y"]
	out["level"] = level
	var material := _patched(Shaders.lake(), water._lake_with_ports(data["ports"]))
	material.render_priority = -1
	var instance: MeshInstance3D = water._add_surface({"data": data, "material": material, "distance": 0.0})
	instance.extra_cull_margin = 40.0
	instance.visible = false
	out["sheet"] = instance
	out["material"] = material
	t = Time.get_ticks_usec()
	var box: AABB = instance.mesh.get_aabb()
	box.position += instance.position
	_reach_map(out, box, foot)
	out["reach_ms"] = (Time.get_ticks_usec() - t) / 1000.0
	return out


## Same look as the source material, with a changed shader.
func _patched(shader: Shader, source: ShaderMaterial) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = shader
	for uniform: Dictionary in source.shader.get_shader_uniform_list():
		var value: Variant = source.get_shader_parameter(uniform["name"])
		if value != null:
			material.set_shader_parameter(uniform["name"], value)
	return material


## For every cell: how far water must stand above the ground before it gets there (0 on open slopes,
## more in hollows behind a rise), and how much water each level takes.
func _reach_map(out: Dictionary, box: AABB, seed_at: Vector2) -> void:
	var cell := 4.0 if box.size.x * box.size.z < 1.2e6 else 8.0
	var cols := int(box.size.x / cell) + 3
	var rows := int(box.size.z / cell) + 3
	var corner := Vector2(box.position.x - cell, box.position.z - cell)
	var level: float = out["level"]
	var low: float = out["low"] - 1.0
	var ground := PackedFloat32Array()
	ground.resize(cols * rows)
	for r in rows:
		for c in cols:
			ground[r * cols + c] = main.bridge.get_terrain_height(corner.x + c * cell, corner.y + r * cell)
	# Lowest first, in steps of 5 cm.
	var step := 0.05
	var buckets: Array[PackedInt32Array] = []
	buckets.resize(int((level - low) / step) + 2)
	var reach := PackedFloat32Array()
	reach.resize(cols * rows)
	reach.fill(INF)
	var first := int((seed_at.y - corner.y) / cell) * cols + int((seed_at.x - corner.x) / cell)
	reach[first] = ground[first]
	buckets[clampi(int((ground[first] - low) / step), 0, buckets.size() - 1)].append(first)
	var counts := PackedFloat32Array()
	var sums := PackedFloat32Array()
	var count := 0.0
	var total := 0.0
	for b in buckets.size():
		var i := 0
		while i < buckets[b].size():
			var at := buckets[b][i]
			i += 1
			count += 1.0
			total += ground[at] - low
			var c := at % cols
			if c == 0 or c == cols - 1 or at < cols or at >= cols * (rows - 1):
				continue
			for next: int in [at - 1, at + 1, at - cols, at + cols]:
				if reach[next] == INF:
					reach[next] = maxf(reach[at], ground[next])
					if reach[next] < level:
						buckets[clampi(int((reach[next] - low) / step), b, buckets.size() - 1)].append(next)
		counts.append(count)
		sums.append(total)
	var volumes := PackedFloat32Array()
	for b in counts.size():
		volumes.append(maxf(counts[b] * b * step - sums[b], 0.0))
	out["volumes"] = volumes
	out["volume_low"] = low
	out["volume_step"] = step
	out["volume_m3"] = volumes[-1] * cell * cell
	for i in reach.size():
		if reach[i] == INF:
			reach[i] = 50.0 if ground[i] < level else 0.0
		else:
			reach[i] -= ground[i]
	var image := Image.create_from_data(cols, rows, false, Image.FORMAT_RF, reach.to_byte_array())
	image.convert(Image.FORMAT_RH)
	out["reach"] = ImageTexture.create_from_image(image)
	out["reach_box"] = Vector4(corner.x - cell * 0.5, corner.y - cell * 0.5, 1.0 / (cols * cell), 1.0 / (rows * cell))
	out["material"].set_shader_parameter("reach_map", out["reach"])
	out["material"].set_shader_parameter("reach_box", out["reach_box"])


# --- trees in the basin -----------------------------------------------------------

func _patch_trees() -> void:
	var woods: Node3D = main.renderers["vegetation"]
	for i in 3:
		woods._near_materials[i].shader = Shaders.tree("tree_near_shade" if i == 2 else "tree_near")
	woods._far_material.shader = Shaders.tree("tree_far")
	woods._far_shade.shader = Shaders.tree("tree_far_shade")
	woods._contact.material_override.shader = Shaders.tree("tree_contact")
	_tree_materials.assign(woods._near_materials + [woods._far_material, woods._far_shade, woods._contact.material_override])


## Keeps the vegetation from hearing of the new lake, so the trees on its ground stay. Call in the frame that made it.
func _hold_trees() -> Array:
	return main.render.take_dirty_regions() + main.render.take_dirty_trees()


## The woods as the game draws them once the lake is there.
func _release_trees(scene: Dictionary) -> void:
	for region: Rect2 in scene["held"]:
		main.renderers["vegetation"]._scatter.invalidate(region)
		main.renderers["vegetation"]._rebuild(region)


## Coming back to a place: its chunks were loaded again without the trees, so the lake is made anew.
func _replant(scene: Dictionary) -> void:
	main.bridge.remove_lake(scene["id"])
	await _stream_all()
	scene["id"] = main.bridge.create_lake(scene["foot"].x, scene["foot"].y, scene["level"])
	scene["held"] = _hold_trees()


## _settle gives up after 12 s, and with vsync on that can be too soon: trees loaded after the lake is made stay away.
func _stream_all() -> void:
	var started := Time.get_ticks_msec()
	var calm := 0
	while calm < 20 and Time.get_ticks_msec() - started < 120000:
		await get_tree().process_frame
		calm = calm + 1 if main.pending_work() == 0 else 0
	await get_tree().create_timer(0.4).timeout
	print("proto: streamed in %.1f s, %d pending" % [(Time.get_ticks_msec() - started) / 1000.0, main.pending_work()])


func _flood_trees(scene: Dictionary, level: float) -> void:
	for material in _tree_materials:
		if scene.has("reach"):
			if _flooded != scene["id"]:
				material.set_shader_parameter("flood_map", scene["reach"])
				material.set_shader_parameter("flood_box", scene["reach_box"])
			material.set_shader_parameter("flood", Vector3(level, scene["level"], scene.get("from", -1.0e6)))
		else:
			material.set_shader_parameter("flood_box", Vector4.ZERO)
	_flooded = scene.get("id", -1)


## The level after a part of the time: half way between an even inflow and an even rise.
func _level_at(scene: Dictionary, part: float) -> float:
	if scene.has("from"):
		return lerpf(scene["from"], scene["level"], part)
	var volumes: PackedFloat32Array = scene["volumes"]
	var wanted := part * volumes[-1]
	var b := volumes.bsearch(wanted)
	var by_volume: float = scene["volume_low"] + b * scene["volume_step"]
	return minf(lerpf(lerpf(scene["low"], scene["level"], part), by_volume, 0.6), scene["level"])


# --- trench ---------------------------------------------------------------------

func _build_trench() -> Dictionary:
	var pit: Vector2 = TRENCH["pit"]
	var inland: Vector2 = (pit - TRENCH["shore"]).normalized()
	# Out from the pit to where the sea is deep enough, noting the last dry ground.
	var shore := pit
	var deep := pit
	var along := 0.0
	while along < 900.0:
		var at := pit - inland * along
		if _h(at) > SEA:
			shore = at
		deep = at
		if _h(at) < TRENCH_BED and at.distance_to(shore) > 30.0:
			break
		along += 2.0
	var out := {"inland": inland, "pit": pit, "shore": shore, "deep": deep}
	var t := Time.get_ticks_usec()
	_begin()
	for tier: Array in [[SEA + 1.5, PIT_RADIUS + 12.0], [SEA - 2.0, PIT_RADIUS], [SEA - 6.0, PIT_RADIUS - 14.0], [PIT_BED, PIT_RADIUS - 28.0]]:
		_stroke_level(pit, pit + inland * 0.5, tier[1], tier[0])
	for tier: Array in [[SEA + 0.8, 21.0], [SEA - 1.2, 16.0], [TRENCH_BED, 12.0]]:
		_stroke_level(deep, pit - inland * (PIT_RADIUS - 14.0), tier[1], tier[0])
	main.bridge.fell_trees(shore, pit, 32.0)
	main.bridge.fell_trees(pit, pit, PIT_RADIUS + 20.0)
	_end()
	out["stroke_ms"] = (Time.get_ticks_usec() - t) / 1000.0
	var total := shore.distance_to(pit) - 20.0
	out["length"] = total
	out["lip"] = shore.distance_to(pit) - PIT_RADIUS + 6.0
	var bed := PackedFloat32Array()
	var steps := int(total / 2.0) + 1
	for i in steps:
		var y := _h(shore + inland * i * 2.0)
		bed.append(y if i == 0 else minf(y, bed[-1]))
	bed[0] = bed[1]
	out["ribbon"] = _ribbon(shore, inland, bed)
	out["disc"] = _disc(pit)
	var sea: MeshInstance3D = water._sea
	var sea_material := _patched(Shaders.sea(), sea.material_override)
	sea_material.render_priority = 0
	sea_material.set_shader_parameter("dry_line", Vector4(shore.x, shore.y, pit.x, pit.y))
	sea_material.set_shader_parameter("dry_pit", Vector3(pit.x, pit.y, PIT_RADIUS + 16.0))
	sea.material_override = sea_material
	out["sea_material"] = sea_material
	return out


func _ribbon(shore: Vector2, inland: Vector2, bed: PackedFloat32Array) -> MeshInstance3D:
	var positions := PackedVector3Array()
	var normals := PackedVector3Array()
	var tangents := PackedFloat32Array()
	var uv := PackedVector2Array()
	var uv2 := PackedVector2Array()
	var colors := PackedColorArray()
	var indices := PackedInt32Array()
	var across := 9
	var side := Vector2(-inland.y, inland.x)
	for i in bed.size():
		for k in across:
			var u := float(k) / (across - 1)
			var at := inland * i * 2.0 + side * (u - 0.5) * 40.0
			positions.append(Vector3(at.x, 0.0, at.y))
			normals.append(Vector3.UP)
			tangents.append_array([inland.x, 0.0, inland.y, 1.0])
			uv.append(Vector2(u, i * 2.0))
			uv2.append(Vector2(bed[i], bed[mini(i + 1, bed.size() - 1)]))
			colors.append(Color(1, 1, clampf(minf(u, 1.0 - u) * 4.0, 0.0, 1.0), 40.0 / 64.0))
			if i > 0 and k > 0:
				var a := i * across + k
				indices.append_array([a, a - 1, a - across, a - 1, a - across - 1, a - across])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = positions
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_TANGENT] = tangents
	arrays[Mesh.ARRAY_TEX_UV] = uv
	arrays[Mesh.ARRAY_TEX_UV2] = uv2
	arrays[Mesh.ARRAY_COLOR] = colors
	arrays[Mesh.ARRAY_INDEX] = indices
	var material := _patched(Shaders.ribbon(), water._river_material)
	material.render_priority = 2
	material.set_shader_parameter("murk", 0.9)
	var instance: MeshInstance3D = water._add_surface({
		"data": {"arrays": arrays, "origin": Vector3(shore.x, 0.0, shore.y)}, "material": material, "distance": 0.0})
	instance.custom_aabb = AABB(Vector3(-600, 480, -600), Vector3(1200, 40, 1200))
	instance.visible = false
	return instance


func _disc(pit: Vector2) -> MeshInstance3D:
	var mesh := CylinderMesh.new()
	mesh.top_radius = PIT_RADIUS + 14.0
	mesh.bottom_radius = PIT_RADIUS + 14.0
	mesh.height = 0.001
	mesh.radial_segments = 48
	mesh.cap_bottom = false
	var instance := MeshInstance3D.new()
	instance.mesh = mesh
	var material := _patched(Shaders.lake(), water._sea.material_override)
	material.set_shader_parameter("wind", 0.5)
	material.set_shader_parameter("surf", 0.0)
	material.set_shader_parameter("reach_box", Vector4.ZERO)
	material.render_priority = 1
	instance.material_override = material
	instance.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	instance.position = Vector3(pit.x, 0.0, pit.y)
	instance.custom_aabb = AABB(Vector3(-100, 480, -100), Vector3(200, 40, 200))
	instance.visible = false
	water.add_child(instance)
	return instance


# --- moving ---------------------------------------------------------------------

func _pose(scene: Dictionary, seconds: float, length: float) -> void:
	var part := clampf(seconds / length, 0.0, 1.0)
	# Water settles for a few seconds after the level has stopped.
	var stirred := smoothstep(0.0, 0.5, seconds) * (1.0 - smoothstep(length, length + 4.0, seconds))
	if scene.has("sheet"):
		var sheet: MeshInstance3D = scene["sheet"]
		sheet.visible = seconds > 0.0 or scene.has("from")
		var material: ShaderMaterial = scene["material"]
		var level := _level_at(scene, part)
		material.set_shader_parameter("level_now", level)
		_flood_trees(scene, level if sheet.visible else -1.0e6)
		material.set_shader_parameter("stirred", stirred)
		return
	var ribbon: MeshInstance3D = scene["ribbon"]
	var disc: MeshInstance3D = scene["disc"]
	var run := 0.4
	var front: float = scene["length"] * minf(part / run, 1.5)
	var filled := clampf((part - run) / (1.0 - run), 0.0, 1.0)
	var basin := lerpf(PIT_BED - 0.3, SEA, 1.0 - pow(1.0 - filled, 1.4))
	# The sea itself takes over at the end.
	var handed := smoothstep(length + 1.0, length + 3.0, seconds)
	ribbon.visible = seconds > 0.0 and handed < 1.0
	disc.visible = filled > 0.0 and handed < 1.0
	var flowing: ShaderMaterial = ribbon.material_override
	flowing.set_shader_parameter("front", front)
	flowing.set_shader_parameter("lip", scene["lip"])
	flowing.set_shader_parameter("basin", basin)
	flowing.set_shader_parameter("sea", SEA)
	flowing.set_shader_parameter("shown", 1.0 - handed)
	flowing.set_shader_parameter("run_speed", clampf(scene["length"] / (length * run), 3.0, 9.0))
	var still: ShaderMaterial = disc.material_override
	still.set_shader_parameter("level_now", basin)
	still.set_shader_parameter("stirred", stirred)
	still.set_shader_parameter("shown", 1.0 - handed)
	var inland: Vector2 = scene["inland"]
	var slope_run := clampf((SEA - basin) * 2.6, 4.0, 26.0)
	var hit: Vector2 = scene["pit"] - inland * (PIT_RADIUS - 46.0 + slope_run)
	still.set_shader_parameter("plunge", Vector3(hit.x, hit.y, 1.0 - smoothstep(0.55, 1.0, filled)))
	scene["sea_material"].set_shader_parameter("dry", 1.0 - handed)


func _process(delta: float) -> void:
	if water == null:
		return
	# The game's own sheets show the end state; the prototype draws its own.
	for instance: MeshInstance3D in water._player_lakes:
		instance.visible = false
	if not running or active.is_empty():
		return
	elapsed += delta
	_pose(active, elapsed, duration)
	if label != null:
		label.text = "%s  %.1f of %.0f s" % [active["title"], clampf(elapsed, 0.0, duration), duration]
	if elapsed > duration + 5.0:
		running = false


func _prepare(key: String) -> Dictionary:
	if not ready_scenes.has(key):
		var made: Dictionary
		if key == "trench":
			made = _build_trench()
		else:
			made = await _build_lake(key)
			if key == "flat":
				made["from"] = made.get("level", 0.0) - 2.0
		made["title"] = {"dam": "Dam", "flat": "Lake rises 2 m", "trench": "Trench from the sea"}.get(key, key)
		ready_scenes[key] = made
	return ready_scenes[key]


func _look(key: String, scene: Dictionary, close := false) -> Array[Vector3]:
	if key == "trench":
		var inland: Vector2 = scene["inland"]
		var side := Vector2(-inland.y, inland.x)
		var from: Vector2 = scene["pit"] + inland * 120.0 + side * 130.0
		var to: Vector2 = scene["pit"] - inland * 95.0
		if close:
			from = scene["pit"] + inland * 30.0 + side * 84.0
			to = scene["pit"] - inland * 60.0
		return [Vector3(from.x, SEA + (16.0 if close else 105.0), from.y), Vector3(to.x, SEA - (3.0 if close else 0.0), to.y)]
	var up: Vector2 = scene["up"]
	var axis: Vector2 = scene["axis"]
	var centre: Vector2 = scene["centre"]
	var back := 170.0 if key != "flat" else 60.0
	var eye := centre - up * back + axis * 60.0
	var target := centre + up * (230.0 if key != "flat" else 430.0)
	var above := 95.0 if key != "flat" else 330.0
	if close:
		eye = centre + axis * 20.0
		target = centre + up * 200.0
		above = 9.0
	return [Vector3(eye.x, scene["top"] + above, eye.y), Vector3(target.x, scene["bed"] + 3.0, target.y)]


func _go(key: String, scene: Dictionary) -> void:
	var view := _look(key, scene)
	if not interactive:
		return _aim(view[0], view[1])
	var focus := Vector2(view[1].x, view[1].z)
	var away := Vector2(view[0].x, view[0].z) - focus
	camera.controlled = true
	camera.jump_to(focus, view[0].distance_to(view[1]), atan2(away.x, away.y))
	camera.pitch_offset = rad_to_deg(asin((view[0].y - view[1].y) / view[0].distance_to(view[1]))) - camera.resting_pitch(view[0].distance_to(view[1]))
	camera._target_pitch_offset = camera.pitch_offset
	camera.far = 120000.0


# --- recording --------------------------------------------------------------------

func _frames(count: int) -> void:
	for i in count:
		await get_tree().process_frame


func _shoot(title: String) -> void:
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	image.resize(960, 540, Image.INTERPOLATE_LANCZOS)
	image.save_jpg(output.path_join(title + ".jpg"), 0.9)


func _tell(key: String, made: Dictionary) -> void:
	var line := "proto: %s" % key
	for name: String in made:
		if made[name] is float or made[name] is Vector2 or made[name] is Dictionary:
			line += "  %s=%s" % [name, made[name]]
	print(line)


func _survey(key: String) -> void:
	var made := await _prepare(key)
	_tell(key, made)
	var view := _look(key, made)
	_aim(view[0], view[1])
	await _settle()
	_pose(made, 0.0, 10.0)
	await _frames(20)
	await _shoot("survey_%s_0" % key)
	if key != "trench" and not made.has("sheet"):
		return
	_pose(made, 5.0, 10.0)
	await _frames(2)
	await _shoot("survey_%s_1" % key)
	_pose(made, 20.0, 10.0)
	await _frames(2)
	await _shoot("survey_%s_2" % key)


func _record(key: String) -> void:
	var made := await _prepare(key)
	_tell(key, made)
	if key != "trench" and not made.has("sheet"):
		return
	var lengths := {"dam": [3.0, 10.0, 30.0], "flat": [3.0, 10.0, 30.0], "trench": [3.0, 10.0, 30.0], "big": [10.0]}
	var view := _look(key, made)
	_aim(view[0], view[1])
	await _settle()
	_pose(made, 0.0, 10.0)
	await _measure("%s still, before" % key, 3.0, Callable())
	_pose(made, 1000.0, 10.0)
	await _measure("%s still, after" % key, 3.0, Callable())
	for length: float in lengths[key]:
		await _measure("%s over %d s" % [key, length], length, func(at: float) -> void: _pose(made, at, length))
	# Pictures in a second pass, so that saving them does not spoil the times.
	for close: bool in [false, true]:
		view = _look(key, made, close)
		_aim(view[0], view[1])
		await _settle()
		var length := 10.0
		for i in 9:
			var at: float = [0.0, 0.04, 0.12, 0.22, 0.34, 0.5, 0.7, 0.95, 1.6][i] * length
			_pose(made, at, length)
			await _frames(3)
			await _shoot("%s_%s_%d" % [key, "close" if close else "wide", i])
	if not made.has("held"):
		return
	_go(key, made)
	_release_trees(made)
	await _settle()
	await _measure("%s still, woods redone" % key, 3.0, Callable())
	await _shoot("%s_redone" % key)


func _measure(title: String, seconds: float, each: Callable) -> void:
	var frames := PackedFloat32Array()
	var gpu := PackedFloat32Array()
	var cpu := PackedFloat32Array()
	await _sample(0.5, PackedFloat32Array(), PackedFloat32Array(), PackedFloat32Array(), each)
	await _sample(seconds, frames, gpu, cpu, each)
	var f := _spread(frames)
	var over := 0
	for ms in frames:
		over += 1 if ms > 16.7 else 0
	print("proto: %-22s frame mean %.2f p99 %.2f max %.2f ms, %d of %d over 16.7  gpu %.2f  cpu %.2f" % [
		title, f["mean"], f["p99"], f["max"], over, frames.size(), _spread(gpu)["mean"], _spread(cpu)["mean"]])


# --- watching ----------------------------------------------------------------------

func _play(key: String, seconds: float) -> void:
	if _busy:
		return
	_busy = true
	await _start(key, seconds)
	_busy = false


func _start(key: String, seconds: float) -> void:
	running = false
	label.text = "Preparing"
	await _frames(2)
	var is_new := not ready_scenes.has(key)
	var made := await _prepare(key)
	if key != "trench" and not made.has("sheet"):
		label.text = "This site holds no water"
		return
	_pose(made, 0.0, seconds)
	if active != made:
		_go(key, made)
		if not is_new and made.has("id"):
			await _replant(made)
	active = made
	duration = seconds
	elapsed = 0.0
	if is_new:
		await _settle()
	await get_tree().create_timer(1.0).timeout
	elapsed = 0.0
	running = true


## Presses the buttons in turn and takes a picture half way through each.
func _check_watching() -> void:
	for step: Array in [["dam", 3.0], ["trench", 10.0], ["flat", 30.0], ["dam", 10.0]]:
		await _play(step[0], step[1])
		await _shoot("watch_%s_%d_start" % step)
		await get_tree().create_timer(step[1] * 0.5).timeout
		print("proto: watching %s, %s" % [step, label.text])
		await _shoot("watch_%s_%d" % step)
	get_tree().quit()


func _add_buttons() -> void:
	var layer := CanvasLayer.new()
	add_child(layer)
	var panel := PanelContainer.new()
	panel.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_LEFT)
	panel.grow_vertical = Control.GROW_DIRECTION_BEGIN
	panel.position += Vector2(16, -16)
	layer.add_child(panel)
	var row := HBoxContainer.new()
	panel.add_child(row)
	for item: Array in [["Dam", "dam", [3.0, 10.0, 30.0]], ["Trench", "trench", [10.0, 30.0, 60.0]], ["Lake up 2 m", "flat", [30.0]]]:
		var title := Label.new()
		title.text = "  %s" % item[0]
		row.add_child(title)
		for seconds: float in item[2]:
			var button := Button.new()
			button.text = "%d s" % seconds
			button.focus_mode = Control.FOCUS_NONE
			button.pressed.connect(_play.bind(item[1], seconds))
			row.add_child(button)
	label = Label.new()
	label.custom_minimum_size.x = 320
	row.add_child(label)


# --- search times ---

## The largest lake the game allows is 3 km2. No valley here holds one, so a round wall is raised on even ground.
func _time_searches() -> void:
	var paved := _paved_cells()
	for radius: float in [560.0, 800.0, 960.0]:
		var best := INF
		var centre := Vector2.ZERO
		var top := 0.0
		for z in range(-16000, 16001, 400):
			for x in range(-16000, 16001, 400):
				var at := Vector2(x, z)
				var low := _h(at)
				var high := low
				for i in 40:
					var spot := at + Vector2.from_angle(TAU * i / 20.0) * (radius if i < 20 else radius * 0.5)
					var y := _h(spot)
					low = minf(low, y)
					high = maxf(high, y)
				if low < SEA + 1.0 or high - low > best:
					continue
				var crossed := false
				for i in 60:
					var spot := at + Vector2.from_angle(TAU * i / 60.0) * radius
					crossed = crossed or _near_road(paved, spot, spot, 1)
				if not crossed:
					best = high - low
					centre = at
					top = high + 4.0
		if best == INF:
			print("proto: no place for a ring of %d m" % radius)
			continue
		_begin()
		for i in 60:
			_stroke_level(centre + Vector2.from_angle(TAU * i / 60.0) * radius, centre + Vector2.from_angle(TAU * (i + 1) / 60.0) * radius, 30.0, top)
		_end()
		var times := PackedFloat32Array()
		var probe: Dictionary
		for i in 5:
			var t := Time.get_ticks_usec()
			probe = main.bridge.probe_lake(centre.x, centre.y)
			times.append((Time.get_ticks_usec() - t) / 1000.0)
		print("proto: ring %d m at %s, relief %.1f m: %.2f km2, search %s ms %s" % [radius, centre, best, probe.get("area_m2", 0.0) / 1.0e6, times, probe["reason"]])
		if probe["ok"]:
			var t := Time.get_ticks_usec()
			var id: int = main.bridge.create_lake(centre.x, centre.y, probe["max_y"] - 0.1)
			var made := Time.get_ticks_usec()
			main.render.get_player_lakes()
			print("proto: create %.0f ms (lake %d), arrays %.1f ms" % [(made - t) / 1000.0, id, (Time.get_ticks_usec() - made) / 1000.0])
			main.bridge.remove_lake(id)


# --- looking for a place ---------------------------------------------------------------

## Low, even ground without roads, 260 to 420 m from a shore that falls away quickly.
func _find_trench_sites() -> void:
	var paved := _paved_cells()
	print("proto: %d cells of 60 m with roads" % paved.size())
	var found: Array = []
	for z in range(-17000, 17001, 120):
		for x in range(-17000, 17001, 120):
			var pit := Vector2(x, z)
			var y := _h(pit)
			if y < SEA + 1.5 or y > SEA + 9.0:
				continue
			var high := y
			for i in 12:
				high = maxf(high, _h(pit + Vector2.from_angle(TAU * i / 12.0) * 90.0))
			if high > SEA + 14.0 or _near_road(paved, pit, pit, 3):
				continue
			for i in 24:
				var way := Vector2.from_angle(TAU * i / 24.0)
				var shore := 0.0
				var deep := 0.0
				for along in range(0, 700, 10):
					var h := _h(pit + way * along)
					if h > SEA:
						shore = along
						high = maxf(high, h)
					elif h < TRENCH_BED - 0.5:
						deep = along
						break
				if shore < 200.0 or shore > 420.0 or deep < shore or deep - shore > 90.0 or _near_road(paved, pit, pit + way * deep, 2):
					continue
				found.append([high - SEA + (deep - shore) * 0.05, pit, pit + way * shore, high - SEA, deep - shore])
	found.sort_custom(func(a: Array, b: Array) -> bool: return a[0] < b[0])
	print("proto: %d places" % found.size())
	var told: Array[Vector2] = []
	for place: Array in found:
		if told.any(func(at: Vector2) -> bool: return at.distance_to(place[1]) < 800.0):
			continue
		told.append(place[1])
		print("proto: pit %s shore %s  highest %.1f m  shelf %d m" % [place[1], place[2], place[3], place[4]])
		if told.size() == 10:
			break


func _paved_cells() -> Dictionary:
	var paved := {}
	for chunk: Dictionary in main.render.get_map_road_chunks():
		var origin: Vector3 = chunk["origin"]
		if chunk["arrays"].is_empty():
			continue
		for at: Vector3 in chunk["arrays"][Mesh.ARRAY_VERTEX]:
			paved[Vector2i(((Vector2(at.x + origin.x, at.z + origin.z)) / 60.0).floor())] = true
	return paved


func _near_road(paved: Dictionary, from: Vector2, to: Vector2, cells: int) -> bool:
	for i in 9:
		var at := Vector2i((from.lerp(to, i / 8.0) / 60.0).floor())
		for dz in range(-cells, cells + 1):
			for dx in range(-cells, cells + 1):
				if paved.has(at + Vector2i(dx, dz)):
					return true
	return false
