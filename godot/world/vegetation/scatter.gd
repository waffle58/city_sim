extends Node3D
## Ground cover: ferns, shrubs, boulders, logs, stumps and driftwood, placed
## deterministically in square cells around the camera. Small plants use 16 m cells,
## big things 32 m ones.

const Library := preload("res://assets/vegetation/library.gd")
const SHADER := preload("res://world/vegetation/ground_cover.gdshader")
const SHADE_SHADER := preload("res://world/vegetation/ground_cover_shade.gdshader")
const Rings := preload("res://world/vegetation/vegetation_renderer.gd")
const STRIDE := 16
## Main-thread time for placing new cells, per frame.
const BUDGET_USEC := 3000
const REFILL_M := 6.0
## Kinds drawn no further than this are small.
const SMALL_M := 110.0
## Kinds that thin out and shrink towards the end of their range; the share of it where that begins,
## as SHRINK_FROM in tree_mesh.gdshaderinc. The others dissolve.
const SHRINKING := ["sword_fern", "salal", "needles"]
const SHRINK_FROM := 0.35
## Share of a kind's range drawn with the full mesh.
const NEAR_SHARE := 0.22

## Kinds: the library's undergrowth, then needle litter made here.
const NEEDLES := {"name": "needles", "meshes": ["needles"], "height_m": 0.06, "radius_m": 0.4, "draw_distance_m": 32.0}
## Instances per hectare on the four forest floors the terrain draws (bare soil, needles, moss,
## turf), in the open (logged land), in fields and on the shore; `group` is the share of field cells
## that hold a group of them; clumping (0 even .. 1 patchy), scale range, lying on the slope.
const RULES := {
	"sword_fern": {"floor": [1200, 1500, 2600, 300], "open": 60, "field": 8, "shore": 0, "clump": 0.7, "scale": [0.6, 1.4], "lie": false},
	"salal": {"floor": [0, 120, 500, 100], "open": 100, "field": 12, "shore": 60, "clump": 0.85, "scale": [0.5, 1.0], "lie": false},
	"driftwood": {"floor": [0, 0, 0, 0], "open": 0, "field": 0, "shore": 45, "clump": 0.4, "scale": [0.5, 1.2], "lie": true},
	"fallen_log": {"floor": [30, 25, 25, 8], "open": 4, "field": 0.05, "shore": 0, "clump": 0.4, "scale": [0.6, 1.3], "lie": true},
	"mossy_boulder": {"floor": [10, 10, 30, 8], "open": 8, "field": 0, "group": 0.03, "shore": 40, "clump": 0.8, "scale": [0.3, 2.0], "lie": true},
	"stump": {"floor": [25, 30, 20, 10], "open": 12, "field": 0.05, "shore": 0, "clump": 0.3, "scale": [0.7, 1.6], "lie": false},
	"needles": {"floor": [2500, 14000, 3000, 600], "open": 0, "field": 0, "shore": 0, "clump": 0.35, "scale": [0.6, 1.5], "lie": true},
}
## Must match the noise of terrain_renderer.gd, which the terrain shader picks its ground with.
const NOISE_SIDE := 512
## Greenness of the map picture, by cover_green(): logged land below the first, fields above the second.
const LOGGED_GREEN := Vector2(0.38, 0.50)

var _bridge: Node
var _camera: Camera3D
var _sea := NAN
var _mask := PackedByteArray()
var _mask_origin := Vector2.ZERO
var _mask_spacing := 1.0
var _mask_side := 0
var _mask_channels := 1
var _picture := PackedByteArray()
var _picture_origin := Vector2.ZERO
var _picture_spacing := 1.0
var _picture_side := 0
## {cell, reach, types: PackedInt32Array, cells: {Vector2i: Array per mesh},
## cleared: {Vector2i: bytes, only where trees were felled}}
var _layers: Array[Dictionary] = []
## One per mesh: {type, near, far}
var _meshes: Array[Dictionary] = []
var _kinds: Array = []
var _noise := PackedByteArray()
var _queue: Array = []
var _fill_at := Vector3.INF
var _fill_toward := Vector3.ZERO
var _dirty := false


func setup(bridge: Node, render: RefCounted, camera: Camera3D) -> void:
	_bridge = bridge
	_camera = camera
	_sea = render.get_sea_level()
	var mask: Dictionary = render.get_raster("MASK")
	if not mask.is_empty():
		_mask = mask["data"]
		_mask_origin = mask["origin"]
		_mask_spacing = mask["spacing"]
		_mask_side = mask["side"]
		_mask_channels = _mask.size() / (_mask_side * _mask_side)
	var picture_map: Dictionary = render.get_raster("COLR")
	if not picture_map.is_empty():
		_picture = picture_map["data"]
		_picture_origin = picture_map["origin"]
		_picture_spacing = picture_map["spacing"]
		_picture_side = picture_map["side"]
	var source: ShaderMaterial = load(Library.UNDERGROWTH_MATERIAL)
	_layers = [
		{"cell": 16.0, "reach": 0.0, "types": PackedInt32Array(), "cells": {}, "cleared": {}},
		{"cell": 32.0, "reach": 0.0, "types": PackedInt32Array(), "cells": {}, "cleared": {}},
	]
	var noise := FastNoiseLite.new()
	noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
	noise.frequency = 0.012
	noise.fractal_octaves = 5
	var picture := noise.get_seamless_image(NOISE_SIDE, NOISE_SIDE)
	picture.convert(Image.FORMAT_L8)
	_noise = picture.get_data()
	_kinds = Library.UNDERGROWTH + [NEEDLES]
	for type in _kinds.size():
		var info: Dictionary = _kinds[type]
		var layer := _layer(info)
		layer["types"].append(type)
		layer["reach"] = maxf(layer["reach"], info["draw_distance_m"])
		for mesh_name: String in info["meshes"]:
			var pair := {"type": type, "shade": null}
			for lod in 2:
				var material: ShaderMaterial = source.duplicate()
				material.shader = SHADER
				var node := MultiMeshInstance3D.new()
				node.multimesh = MultiMesh.new()
				node.multimesh.transform_format = MultiMesh.TRANSFORM_3D
				node.multimesh.use_custom_data = true
				if mesh_name == "needles":
					_needle_textures(material)
					node.multimesh.mesh = _needle_mesh()
				else:
					node.multimesh.mesh = load(Library.undergrowth_path(mesh_name, lod))
				node.material_override = material
				node.visible = false
				add_child(node)
				pair["near" if lod == 0 else "far"] = node
			# Without a reduced mesh the near node serves the whole range.
			pair["single"] = mesh_name == "needles" or info["name"] == "stump"
			if info["height_m"] >= 0.5 and info["radius_m"] >= 0.8:
				# The reduced mesh casts the shadows; the full one costs several times more.
				var shade := MultiMeshInstance3D.new()
				shade.multimesh = MultiMesh.new()
				shade.multimesh.transform_format = MultiMesh.TRANSFORM_3D
				shade.multimesh.use_custom_data = true
				shade.multimesh.mesh = pair["far"].multimesh.mesh
				var caster: ShaderMaterial = pair["near"].material_override.duplicate()
				caster.shader = SHADE_SHADER
				shade.material_override = caster
				shade.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY
				shade.visible = false
				add_child(shade)
				pair["shade"] = shade
			_meshes.append(pair)


func apply_quality() -> void:
	for pair in _meshes:
		var info: Dictionary = _kinds[pair["type"]]
		var end: float = info["draw_distance_m"] * Quality.tree_distance
		var turn := end * NEAR_SHARE
		var shrinks: bool = info["name"] in SHRINKING
		var gone := 1.0e9 if shrinks else end
		for lod: String in ["near", "far"]:
			pair[lod].material_override.set_shader_parameter("shrink_end", end if shrinks else 0.0)
		if pair["single"]:
			_fade(pair["near"], -2.0, -1.0, gone * 0.8, gone)
		else:
			_fade(pair["near"], -2.0, -1.0, turn - 4.0, turn + 4.0)
		_fade(pair["far"], turn - 4.0, turn + 4.0, gone * 0.8, gone)
		if pair["shade"] != null:
			_fade(pair["shade"], -2.0, -1.0, turn - 4.0, turn + 4.0)
		pair["near"].cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		pair["far"].cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_fill_at = Vector3.INF


func _fade(node: MultiMeshInstance3D, in_start: float, in_end: float, out_start: float, out_end: float) -> void:
	var material: ShaderMaterial = node.material_override
	material.set_shader_parameter("fade_in_start", in_start)
	material.set_shader_parameter("fade_in_end", in_end)
	material.set_shader_parameter("fade_out_start", out_start)
	material.set_shader_parameter("fade_out_end", out_end)


func pending_work() -> int:
	return _queue.size()


func invalidate(region: Rect2) -> void:
	for layer in _layers:
		for cell: Vector2i in layer["cells"].keys():
			if region.intersects(Rect2(Vector2(cell) * layer["cell"], Vector2.ONE * layer["cell"])):
				layer["cells"].erase(cell)
				_fill_at = Vector3.INF


## Trees were planted or felled: only cells whose floor was cleared or grew over change.
func trees_changed(region: Rect2) -> void:
	for layer in _layers:
		var size := int(layer["cell"])
		for cell: Vector2i in layer["cells"].keys():
			if region.grow(8.0).intersects(Rect2(Vector2(cell) * size, Vector2.ONE * size)) \
					and _bridge.get_cleared_ground(cell.x * size, cell.y * size, size) != layer["cleared"].get(cell, PackedByteArray()):
				layer["cells"].erase(cell)
				_fill_at = Vector3.INF


func _process(_delta: float) -> void:
	var at := _camera.global_position
	if at.distance_to(_fill_at) > REFILL_M:
		_plan(at)
		_dirty = true
	elif _fill_toward.dot(-_camera.global_basis.z) < Rings.REFILL_TURN:
		_dirty = true
	var began := Time.get_ticks_usec()
	var placed := false
	while not _queue.is_empty() and Time.get_ticks_usec() - began < BUDGET_USEC:
		var job: Array = _queue.pop_back()
		var layer: Dictionary = job[0]
		layer["cells"][job[1]] = _place(job[1], layer)
		placed = true
	# Refill once the queue drains, or every so often while it is long.
	_dirty = _dirty or placed
	if _dirty and (_queue.is_empty() or Engine.get_process_frames() % 20 == 0):
		_fill(at)


func _plan(at: Vector3) -> void:
	_fill_at = at
	_queue.clear()
	var above: float = maxf(at.y - _bridge.get_terrain_height(at.x, at.z), 0.0)
	var here := Vector2(at.x, at.z)
	for layer in _layers:
		var size: float = layer["cell"]
		var far: float = layer["reach"] * Quality.tree_distance
		var reach := sqrt(maxf(far * far - above * above, 0.0))
		var cells: Dictionary = layer["cells"]
		for cell: Vector2i in cells.keys():
			if ((Vector2(cell) + Vector2(0.5, 0.5)) * size).distance_to(here) > reach + size * 2.0:
				cells.erase(cell)
		if reach <= 0.0:
			continue
		var centre := Vector2i((here / size).floor())
		var span := ceili(reach / size)
		for z in range(-span, span + 1):
			for x in range(-span, span + 1):
				var cell := centre + Vector2i(x, z)
				if not cells.has(cell) and ((Vector2(cell) + Vector2(0.5, 0.5)) * size).distance_to(here) < reach + size * 0.7:
					_queue.append([layer, cell])
	# The nearest last, as jobs are taken from the back.
	_queue.sort_custom(func(a: Array, b: Array) -> bool:
		return ((Vector2(a[1]) + Vector2(0.5, 0.5)) * a[0]["cell"]).distance_squared_to(here) \
			> ((Vector2(b[1]) + Vector2(0.5, 0.5)) * b[0]["cell"]).distance_squared_to(here))


func _forest(x: float, z: float) -> float:
	if _mask_side == 0:
		return 1.0
	var i := clampi(roundi((x - _mask_origin.x) / _mask_spacing), 0, _mask_side - 1)
	var j := clampi(roundi((z - _mask_origin.y) / _mask_spacing), 0, _mask_side - 1)
	return _mask[(j * _mask_side + i) * _mask_channels] / 255.0


## Share of logged land rather than field on open ground. Wider than SLASH in terrain_cover.gdshaderinc,
## which takes only the bare cuts.
func _logged(at: Vector2, above_sea: float, rough_edge: float) -> float:
	if _picture_side == 0 or smoothstep(25.0, 60.0, above_sea + rough_edge * 20.0) <= 0.5:
		return 0.0
	var i := clampi(roundi((at.x - _picture_origin.x) / _picture_spacing), 0, _picture_side - 1)
	var j := clampi(roundi((at.y - _picture_origin.y) / _picture_spacing), 0, _picture_side - 1)
	var byte := (j * _picture_side + i) * 3
	var colour := Color8(_picture[byte], _picture[byte + 1], _picture[byte + 2]).srgb_to_linear()
	var green := colour.g / maxf(0.5 * (colour.r + colour.b), 0.002) - 1.0
	return 1.0 - smoothstep(LOGGED_GREEN.x, LOGGED_GREEN.y, green + rough_edge * 0.1)


## x: share of beach, as cover_sand() in terrain_cover.gdshaderinc draws it, without its rough edge.
## y: 1 on a flat low shore that is no mapped beach: a marsh or a river bank.
func _sand(at: Vector2, above_sea: float) -> Vector2:
	var beach := 0.0
	if _mask_side > 0 and _mask_channels > 3:
		var i := clampi(roundi((at.x - _mask_origin.x) / _mask_spacing), 0, _mask_side - 1)
		var j := clampi(roundi((at.y - _mask_origin.y) / _mask_spacing), 0, _mask_side - 1)
		beach = smoothstep(0.2, 0.6, _mask[(j * _mask_side + i) * _mask_channels + 3] / 255.0)
	if beach >= 1.0:
		return Vector2(1.0, 0.0)
	# Length of the ground normal's xz.
	var slope := Vector2(
		_bridge.get_terrain_height(at.x + 4.0, at.y) - _bridge.get_terrain_height(at.x - 4.0, at.y),
		_bridge.get_terrain_height(at.x, at.y + 4.0) - _bridge.get_terrain_height(at.x, at.y - 4.0)).length() / 8.0
	var steep := smoothstep(0.04, 0.10, slope / sqrt(1.0 + slope * slope))
	var top := lerpf(1.2, 3.2, steep)
	return Vector2(maxf(beach, 1.0 - smoothstep(top * 0.35, top, above_sea)), (1.0 - beach) * (1.0 - steep))


## One buffer per mesh for a cell.
func _place(cell: Vector2i, layer: Dictionary) -> Array[PackedFloat32Array]:
	var out: Array[PackedFloat32Array] = []
	out.resize(_meshes.size())
	var size: float = layer["cell"]
	var low := Vector2(cell) * size
	var cleared: PackedByteArray = _bridge.get_cleared_ground(cell.x * int(size), cell.y * int(size), int(size))
	if cleared.is_empty():
		layer["cleared"].erase(cell)
	else:
		layer["cleared"][cell] = cleared
	var cleared_side := int(size) / 8 + 1
	var random := RandomNumberGenerator.new()
	var first := 0
	for type in _kinds.size():
		var info: Dictionary = _kinds[type]
		var variants: int = info["meshes"].size()
		var slot := first
		first += variants
		if not layer["types"].has(type):
			continue
		var rule: Dictionary = RULES[info["name"]]
		random.seed = hash(Vector3i(cell.x, cell.y, type))
		var most: int = maxi(rule["floor"].max(), maxi(rule["open"], rule["shore"]))
		var tries := int(most * size * size / 10000.0 + random.randf())
		var clump: float = rule["clump"]
		# In a field boulders lie in a few groups: a chosen cell keeps all its tries there.
		var field: float = rule["field"]
		if rule.has("group") and (hash(Vector3i(cell.x, cell.y, type + 100)) & 0xffff) < rule["group"] * 0x10000:
			field = most
		var centre := Vector2.ZERO
		for n in tries:
			# Clumped kinds gather round a centre shared by a handful of tries.
			if n % 6 == 0:
				centre = low + Vector2(random.randf(), random.randf()) * size
			var point := low + Vector2(random.randf(), random.randf()) * size
			if random.randf() < clump:
				point = centre + Vector2.from_angle(random.randf() * TAU) * random.randf() * info["radius_m"] * 4.0
			var keep := random.randf() * most
			var variant := random.randi() % variants
			var yaw := random.randf() * TAU
			var scale := lerpf(rule["scale"][0], rule["scale"][1], pow(random.randf(), 1.7))
			var tint := random.randf()
			var ground: float = _bridge.get_terrain_height(point.x, point.y)
			var over := INF if is_nan(_sea) else ground - _sea
			if over < 0.3:
				continue
			var sand := _sand(point, over) if over < 3.0 else Vector2.ZERO
			var density := 0.0
			if sand.x < 1.0:
				var kind := _floor(point)
				density = lerpf(rule["open"], rule["floor"][clampi(roundi(kind.y), 0, 3)], kind.x)
				var felled := 0.0
				if not cleared.is_empty():
					var texel := Vector2i(((point - low) / 8.0).round()).clamp(Vector2i.ZERO, Vector2i.ONE * (cleared_side - 1))
					felled = cleared[texel.y * cleared_side + texel.x] / 255.0
					density = minf(density, lerpf(density, rule["open"], felled))
				if kind.x < 1.0:
					density += (field - rule["open"]) * (1.0 - kind.x) * (1.0 - felled) * (1.0 - _logged(point, over, kind.z))
			density = lerpf(density, lerpf(rule["shore"], field, sand.y), sand.x)
			if keep >= density:
				continue
			var up := Vector3.UP
			if rule["lie"]:
				up = Vector3(
					_bridge.get_terrain_height(point.x - 1.5, point.y) - _bridge.get_terrain_height(point.x + 1.5, point.y),
					3.0,
					_bridge.get_terrain_height(point.x, point.y - 1.5) - _bridge.get_terrain_height(point.x, point.y + 1.5)).normalized()
			var basis := Basis(Quaternion(Vector3.UP, up)) * Basis(Vector3.UP, yaw)
			basis = basis.scaled_local(Vector3.ONE * scale)
			out[slot + variant].append_array(PackedFloat32Array([
				basis.x.x, basis.y.x, basis.z.x, point.x,
				basis.x.y, basis.y.y, basis.z.y, ground,
				basis.x.z, basis.y.z, basis.z.z, point.y,
				tint, random.randf(), info["height_m"] * scale, info["radius_m"] * scale]))
		if info["name"] in SHRINKING:
			for at in range(slot, first):
				out[at] = _by_phase(out[at])
	return out


## The instances in the order in which they go with distance, last to go first.
func _by_phase(buffer: PackedFloat32Array) -> PackedFloat32Array:
	var order: Array[Vector2] = []
	for i in buffer.size() / STRIDE:
		order.append(Vector2(buffer[i * STRIDE + 13], i))
	order.sort()
	var sorted := PackedFloat32Array()
	for entry in order:
		sorted.append_array(buffer.slice(int(entry.y) * STRIDE, int(entry.y) * STRIDE + STRIDE))
	return sorted


## The part of a cell's sorted instances that may be seen from `away` metres.
func _remaining(buffer: PackedFloat32Array, away: float, end: float) -> PackedFloat32Array:
	var latest := (1.0 - away / end) / (1.0 - SHRINK_FROM)
	if latest >= 1.0:
		return buffer
	var low := 0
	var high := buffer.size() / STRIDE
	while low < high:
		var middle := (low + high) / 2
		if buffer[middle * STRIDE + 13] <= latest:
			low = middle + 1
		else:
			high = middle
	return buffer.slice(0, low * STRIDE)


func _fill(at: Vector3) -> void:
	_dirty = false
	_fill_toward = -_camera.global_basis.z
	var here := Vector2(at.x, at.z)
	var planes := _camera.get_frustum()
	# Cells in view, worked out once per layer.
	var seen: Array[Dictionary] = []
	for layer in _layers:
		var size: float = layer["cell"]
		var found := {}
		for cell: Vector2i in layer["cells"]:
			var middle := (Vector2(cell) + Vector2(0.5, 0.5)) * size
			var away := middle.distance_to(here)
			var ground: float = _bridge.get_terrain_height(middle.x, middle.y)
			if Rings.in_view(planes, Vector3(middle.x, ground, middle.y), size * 0.9 + REFILL_M, away):
				found[cell] = away
		seen.append(found)
	for slot in _meshes.size():
		var pair: Dictionary = _meshes[slot]
		var info: Dictionary = _kinds[pair["type"]]
		var layer := _layer(info)
		var size: float = layer["cell"]
		var half := size * 0.71 + REFILL_M
		var end: float = info["draw_distance_m"] * Quality.tree_distance
		var turn := end * NEAR_SHARE + 4.0
		var shrinks: bool = info["name"] in SHRINKING
		var near := PackedFloat32Array()
		var shade := PackedFloat32Array()
		var far := PackedFloat32Array()
		var cells: Dictionary = seen[_layers.find(layer)]
		for cell: Vector2i in cells:
			var away: float = cells[cell]
			var buffer: PackedFloat32Array = layer["cells"][cell][slot]
			if shrinks:
				buffer = _remaining(buffer, away - half, end)
			if away - half < turn:
				shade.append_array(buffer)
			if away - half < (end if pair["single"] else turn):
				near.append_array(buffer)
			if not pair["single"] and away + half > turn - 8.0 and away - half < end:
				far.append_array(buffer)
		if pair["shade"] != null:
			_upload(pair["shade"], shade)
			pair["shade"].visible = pair["shade"].visible and Quality.shadow_quality > 0
		_upload(pair["near"], near)
		_upload(pair["far"], far)


## Pads `buffer` in place, so pass each buffer once.
func _upload(node: MultiMeshInstance3D, buffer: PackedFloat32Array) -> void:
	var count := buffer.size() / STRIDE
	node.visible = count > 0
	if count == 0:
		return
	var multimesh := node.multimesh
	if count > multimesh.instance_count or count * 3 < multimesh.instance_count:
		multimesh.instance_count = count + 64
	buffer.resize(multimesh.instance_count * STRIDE)
	multimesh.buffer = buffer
	multimesh.visible_instance_count = count


func _layer(info: Dictionary) -> Dictionary:
	var end: float = info["draw_distance_m"]
	return _layers[0 if end <= SMALL_M else 1]


## The terrain's noise map at a texture coordinate, sampled as the shader does.
func _sample(u: float, v: float) -> float:
	var x := u * NOISE_SIDE - 0.5
	var y := v * NOISE_SIDE - 0.5
	var i := floori(x)
	var j := floori(y)
	var a := posmod(i, NOISE_SIDE)
	var b := posmod(i + 1, NOISE_SIDE)
	var c := posmod(j, NOISE_SIDE) * NOISE_SIDE
	var d := posmod(j + 1, NOISE_SIDE) * NOISE_SIDE
	return lerpf(lerpf(_noise[c + a], _noise[c + b], x - i), lerpf(_noise[d + a], _noise[d + b], x - i), y - j) / 255.0


## x: share of forest floor, y: 0 bare soil, 1 needles, 2 moss, 3 grass, z: rough edge; by terrain_cover.gdshaderinc.
func _floor(at: Vector2) -> Vector3:
	var medium := _sample((0.454 * at.x - 0.891 * at.y) / 311.0, (0.891 * at.x + 0.454 * at.y) / 311.0)
	var small := _sample(at.x / 83.0, at.y / 83.0)
	var cover := _forest(at.x, at.y)
	var trees := smoothstep(0.25, 0.65, cover + (medium + small - 1.0) * 0.35)
	var litter := clampf((medium * 0.45 + small * 0.55 - 0.5) * 2.6 + 0.5 + (0.5 - cover) * 0.3, 0.0, 1.0)
	return Vector3(trees, smoothstep(0.16, 0.28, litter) + smoothstep(0.52, 0.66, litter) + smoothstep(0.78, 0.9, litter), medium + small - 1.0)


## Deep forest with no moss or grass within a few metres.
func is_bare(at: Vector2) -> bool:
	for corner: Vector2 in [Vector2.ZERO, Vector2(-5, -5), Vector2(5, -5), Vector2(-5, 5), Vector2(5, 5)]:
		var kind := _floor(at + corner)
		if kind.x < 0.99 or kind.y > 1.4:
			return false
	return true


## A small mat of fallen needles and twigs in the colour of the terrain's conifer floor.
func _needle_textures(material: ShaderMaterial) -> void:
	var side := 256
	var albedo := Image.create_empty(side, side, false, Image.FORMAT_RGBA8)
	var base: Color = Color(0.0470, 0.0302, 0.0172).linear_to_srgb()
	albedo.fill(Color(base, 0.0))
	var random := RandomNumberGenerator.new()
	random.seed = 7
	for n in 420:
		var from := Vector2.from_angle(random.randf() * TAU) * sqrt(random.randf()) * side * 0.42 + Vector2(side, side) * 0.5
		var step := Vector2.from_angle(random.randf() * TAU)
		var shade := random.randf_range(0.65, 1.7)
		var twig := n % 40 == 0
		var colour := Color(base.r * shade, base.g * shade, base.b * shade, 1.0)
		for k in (90 if twig else random.randi_range(14, 30)):
			var p := Vector2i(from + step * k)
			if p.x >= 0 and p.y >= 0 and p.x < side - 2 and p.y < side - 2:
				albedo.fill_rect(Rect2i(p, Vector2i.ONE * (3 if twig else 2)), colour)
	albedo.generate_mipmaps()
	var normal := Image.create_empty(4, 4, false, Image.FORMAT_RGBA8)
	normal.fill(Color(0.5, 0.5, 1.0))
	for pair: Array in [["foliage_albedo", albedo], ["foliage_normal", normal]]:
		var texture := Texture2DArray.new()
		texture.create_from_images([pair[1]] as Array[Image])
		material.set_shader_parameter(pair[0], texture)


## Three crossed, nearly flat cards, 0.8 m across.
func _needle_mesh() -> ArrayMesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for card in 3:
		var turn := Basis(Vector3.UP, card * 2.1) * Basis(Vector3.RIGHT, 0.08)
		var shift := Vector3(0.18, 0.015 + card * 0.008, 0.0).rotated(Vector3.UP, card * 2.1)
		for corner: int in [0, 1, 2, 0, 2, 3]:
			var uv := Vector2(1.0 if corner == 1 or corner == 2 else 0.0, 1.0 if corner >= 2 else 0.0)
			tool.set_color(Color(1.0, 0.0, 0.0, 1.0))
			tool.set_uv(uv)
			tool.set_uv2(Vector2.ZERO)
			tool.set_normal(Vector3.UP)
			tool.set_tangent(Plane(turn.x, 1.0))
			tool.add_vertex(shift + turn * Vector3(uv.x - 0.5, 0.0, uv.y - 0.5) * 0.8)
	return tool.commit()
