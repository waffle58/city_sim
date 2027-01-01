extends Node3D
## Forest and ground scatter. See "Vegetation tiers" in docs/ARCHITECTURE.md and docs/FOLIAGE.md.
## Impostors: one MultiMesh per 256 m chunk. Meshes: one MultiMesh per variant and level,
## refilled from 16 m cells as the camera moves.

const Library := preload("res://assets/vegetation/library.gd")
const Scatter := preload("res://world/vegetation/scatter.gd")
const Meadow := preload("res://world/vegetation/meadow.gd")
const Canopy := preload("res://world/vegetation/canopy.gd")
const WoodMap := preload("res://world/vegetation/wood_map.gd")
const NEAR_SHADER := preload("res://world/vegetation/tree_near.gdshader")
const FAR_SHADER := preload("res://world/vegetation/tree_far.gdshader")
const NEAR_SHADE_SHADER := preload("res://world/vegetation/tree_near_shade.gdshader")
const FAR_SHADE_SHADER := preload("res://world/vegetation/tree_far_shade.gdshader")
const CONTACT_SHADER := preload("res://world/vegetation/tree_contact.gdshader")

const CHUNK_M := 256.0
const CELL_M := 16.0
const STRIDE := 16
## Tier limits in metres at tree_distance 1.
const NEAR_M := 32.0
const MID_M := 100.0
## Up to here shadows come from the reduced mesh, beyond from cards.
const SHADE_M := 24.0
const FAR_M := 2600.0
## Beyond this a chunk draws every second tree.
const THIN_M := 1400.0
## Chunks nearer than this use cards cut to the tree's outline: fewer empty pixels for more corners.
## Farther off most trees are hidden or small, and corners cost more than they save.
const OUTLINE_M := 60.0
const IMPOSTOR_SHADOW_M := 500.0
## Trees darken the ground round their feet up to here.
const CONTACT_M := 90.0
const MAX_REQUESTS := 8
## Camera travel and turn (cosine) before the mesh rings are refilled.
const REFILL_M := 6.0
const REFILL_TURN := 0.96

var _bridge: Node
var _render: RefCounted
var _camera: Camera3D
var _scatter: Node3D
var _meadow: Node3D
var _canopy: MultiMeshInstance3D
var _wood := WoodMap.new()
## Chunk -> {node, species, cells, count}; cells stays empty until the chunk comes near.
var _chunks := {}
var _wanted: Array[Vector2i] = []
var _requested := {}
var _variants: Array = [] # per species: variant infos
var _first_variant := PackedInt32Array()
var _variant_total := 0
var _near: Array[MultiMeshInstance3D] = []
var _mid: Array[MultiMeshInstance3D] = []
## Near trees cast their shadows through the reduced mesh, at a fifth of the cost.
var _shade: Array[MultiMeshInstance3D] = []
var _contact: MultiMeshInstance3D
var _near_materials: Array[ShaderMaterial] = []
var _far_material: ShaderMaterial
## Impostor cards stand in as shadow casters from where the meshes' own shadows end.
var _far_shade: ShaderMaterial
var _card: ArrayMesh
var _outline_card: ArrayMesh
var _plan_at := Vector3.INF
var _fill_at := Vector3.INF
var _fill_toward := Vector3.ZERO
var _dirty := false


func setup(bridge: Node, render: RefCounted, camera: Camera3D) -> void:
	_bridge = bridge
	_render = render
	_camera = camera
	process_priority = 101
	var source: ShaderMaterial = load(Library.TREE_MATERIAL)
	for lod in 3:
		var material: ShaderMaterial = source.duplicate()
		material.shader = NEAR_SHADE_SHADER if lod == 2 else NEAR_SHADER
		_near_materials.append(material)
	_far_material = (load(Library.IMPOSTOR_MATERIAL) as ShaderMaterial).duplicate()
	_far_material.shader = FAR_SHADER
	_far_shade = _far_material.duplicate()
	_far_shade.shader = FAR_SHADE_SHADER
	var half_widths := PackedFloat32Array()
	half_widths.resize(17)
	for species in Library.SPECIES.size():
		var variants: Array = Library.SPECIES[species]["variants"]
		_variants.append(variants)
		_first_variant.append(_variant_total)
		for variant in variants.size():
			half_widths[variants[variant]["impostor_layer"]] = Library.impostor_half_width(variants[variant])
			_near.append(_ring(Library.tree_mesh(species, variant, 0), _near_materials[0]))
			_mid.append(_ring(Library.tree_mesh(species, variant, 1), _near_materials[1]))
			var shade := _ring(Library.tree_mesh(species, variant, 1), _near_materials[2])
			shade.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY
			_shade.append(shade)
		_variant_total += variants.size()
	_far_material.set_shader_parameter("half_widths", half_widths)
	_far_shade.set_shader_parameter("half_widths", half_widths)
	var hulls: Texture2DArray = load(Library.IMPOSTOR_HULLS)
	_far_material.set_shader_parameter("impostor_hulls", hulls)
	_far_shade.set_shader_parameter("impostor_hulls", hulls)
	_card = Library.impostor_hull_mesh(true)
	_outline_card = Library.impostor_hull_mesh()
	# The card's own box only fits one variant; take the widest.
	_card.custom_aabb = AABB(Vector3(-0.45, 0, -0.45), Vector3(0.9, 1, 0.9))
	_outline_card.custom_aabb = _card.custom_aabb
	var contact := ShaderMaterial.new()
	contact.shader = CONTACT_SHADER
	contact.set_shader_parameter("reach", Vector2(CONTACT_M - 30.0, CONTACT_M))
	_contact = _ring(_disc(), contact)
	_contact.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_scatter = Scatter.new()
	add_child(_scatter)
	_scatter.setup(bridge, render, camera)
	_meadow = Meadow.new()
	add_child(_meadow)
	_meadow.setup(bridge, camera, _scatter)
	_canopy = Canopy.new()
	add_child(_canopy)
	_canopy.setup(bridge, render, camera)
	Quality.changed.connect(_apply_quality)
	_apply_quality()


func _exit_tree() -> void:
	_wood.clear()


## How much crown stands over a spot near the camera, as the light sees it: crown area over ground area.
func wood_at(at: Vector2) -> float:
	return _wood.cover_at(at)


func pending_work() -> int:
	return _wanted.size() + _requested.size() + _scatter.pending_work()


func _apply_quality() -> void:
	var near := NEAR_M * Quality.tree_distance
	var mid := MID_M * Quality.tree_distance
	var far := FAR_M * Quality.tree_distance
	_fade(_near_materials[0], -2.0, -1.0, near - 8.0, near + 4.0)
	_fade(_near_materials[1], near - 8.0, near + 4.0, mid - 20.0, mid)
	var shade := SHADE_M * Quality.tree_distance
	_fade(_near_materials[2], -2.0, -1.0, shade - 8.0, shade + 4.0)
	_fade(_far_material, mid - 20.0, mid, far - 200.0, far)
	# Chunks drop their shadows and their spare trees whole; all in them has gone by then.
	var shade_end := minf(IMPOSTOR_SHADOW_M, maxf(Quality.shadow_distance, 200.0)) - CHUNK_M * 0.25
	_fade(_far_shade, shade - 8.0, shade + 4.0, shade_end - 120.0, shade_end)
	var thin := THIN_M * Quality.tree_distance - CHUNK_M * 0.25
	_far_material.set_shader_parameter("thin_out", Vector2(thin - 300.0, thin))
	var shadows := Quality.shadow_quality > 0
	for ring in _near:
		ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	for ring in _shade:
		ring.visible = shadows and ring.multimesh.visible_instance_count > 0
	for ring in _mid:
		ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_scatter.apply_quality()
	_meadow.apply_quality()
	_canopy.set_start(far)
	_plan_at = Vector3.INF
	_dirty = true


func _fade(material: ShaderMaterial, in_start: float, in_end: float, out_start: float, out_end: float) -> void:
	material.set_shader_parameter("fade_in_start", in_start)
	material.set_shader_parameter("fade_in_end", in_end)
	material.set_shader_parameter("fade_out_start", out_start)
	material.set_shader_parameter("fade_out_end", out_end)


func _ring(mesh: Mesh, material: Material) -> MultiMeshInstance3D:
	var node := MultiMeshInstance3D.new()
	node.multimesh = MultiMesh.new()
	node.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	node.multimesh.use_custom_data = true
	node.multimesh.mesh = mesh
	node.material_override = material
	node.visible = false
	add_child(node)
	return node


func _process(_delta: float) -> void:
	var at := _camera.global_position
	_take_edits()
	if at.distance_to(_plan_at) > CHUNK_M * 0.25:
		_plan(at)
	while _requested.size() < MAX_REQUESTS and not _wanted.is_empty():
		var chunk: Vector2i = _wanted.pop_front()
		_requested[chunk] = true
		_render.request_trees(chunk, CHUNK_M)
	# One chunk a frame.
	var got: Dictionary = _render.poll_trees()
	if not got.is_empty():
		_receive(got["chunk"], got["species"], got["wood"])
	_wood.follow(at, _chunks)
	_wood.upload()
	var toward := -_camera.global_basis.z
	if _dirty or at.distance_to(_fill_at) > REFILL_M or toward.dot(_fill_toward) < REFILL_TURN:
		_fill_rings(at, toward)


func _chunk_distance(chunk: Vector2i, at: Vector3) -> float:
	var low := Vector2(chunk) * CHUNK_M
	var nearest := Vector2(at.x, at.z).clamp(low, low + Vector2(CHUNK_M, CHUNK_M))
	return nearest.distance_to(Vector2(at.x, at.z))


## Which chunks should exist around the camera, nearest first.
func _plan(at: Vector3) -> void:
	_plan_at = at
	var far := FAR_M * Quality.tree_distance
	var above := maxf(at.y - _bridge.get_terrain_height(at.x, at.z), 0.0)
	var reach := sqrt(maxf(far * far - above * above, 0.0))
	for chunk: Vector2i in _chunks.keys():
		var away := _chunk_distance(chunk, at)
		if away > reach + CHUNK_M:
			_drop(chunk)
		else:
			_tune(chunk, away)
	_wanted.clear()
	if reach <= 0.0:
		return
	var centre := Vector2i((Vector2(at.x, at.z) / CHUNK_M).floor())
	var span := ceili(reach / CHUNK_M)
	for z in range(-span, span + 1):
		for x in range(-span, span + 1):
			var chunk := centre + Vector2i(x, z)
			if not _chunks.has(chunk) and not _requested.has(chunk) and _chunk_distance(chunk, at) < reach:
				_wanted.append(chunk)
	_wanted.sort_custom(func(a: Vector2i, b: Vector2i) -> bool:
		return _chunk_distance(a, at) < _chunk_distance(b, at))


func _drop(chunk: Vector2i) -> void:
	var node: Node = _chunks[chunk]["node"]
	if node != null:
		node.queue_free()
	_chunks.erase(chunk)


func _tune(chunk: Vector2i, away: float) -> void:
	var data: Dictionary = _chunks[chunk]
	var node: MultiMeshInstance3D = data["node"]
	if node == null:
		return
	var card := _outline_card if away < OUTLINE_M else _card
	if node.multimesh.mesh != card:
		node.multimesh.mesh = card
	node.multimesh.visible_instance_count = data["count"] / 2 if away > THIN_M * Quality.tree_distance else -1
	node.get_child(0).visible = away < minf(IMPOSTOR_SHADOW_M, Quality.shadow_distance)


func _take_edits() -> void:
	for region: Rect2 in _render.take_dirty_regions():
		_scatter.invalidate(region)
		_rebuild(region)
	for region: Rect2 in _render.take_dirty_trees():
		_scatter.trees_changed(region)
		_rebuild(region)


func _rebuild(region: Rect2) -> void:
	var low := Vector2i((region.position / CHUNK_M).floor())
	var high := Vector2i((region.end / CHUNK_M).floor())
	for chunk: Vector2i in _chunks.keys() + _requested.keys():
		if chunk.x >= low.x and chunk.y >= low.y and chunk.x <= high.x and chunk.y <= high.y:
			# The old trees stay until the new ones arrive.
			_requested[chunk] = true
			_render.request_trees(chunk, CHUNK_M)


func _variant(species: int, phase: float, height: float) -> int:
	var count: int = _variants[species].size()
	# The third conifer is the short, deep-crowned form.
	if species < 3:
		return 2 if height < _variants[species][2]["height_m"] else int(phase * 2.0)
	return mini(int(phase * count), count - 1)


func _receive(chunk: Vector2i, species: Array, wood: PackedByteArray) -> void:
	_requested.erase(chunk)
	if _chunks.has(chunk):
		_drop(chunk)
	# Two halves, so drawing only the first thins the chunk evenly.
	var first := PackedFloat32Array()
	var second := PackedFloat32Array()
	for kind in species.size():
		var source: PackedFloat32Array = species[kind]
		for i in source.size() / STRIDE:
			var from := i * STRIDE
			var tree := source.slice(from, from + STRIDE)
			tree[13] = _variants[kind][_variant(kind, tree[13], tree[14])]["impostor_layer"]
			if i % 2 == 0:
				first.append_array(tree)
			else:
				tree[15] = -1.0
				second.append_array(tree)
	first.append_array(second)
	var count := first.size() / STRIDE
	var node: MultiMeshInstance3D = null
	if count > 0:
		node = _ring(_card, _far_material)
		node.multimesh.instance_count = count
		node.multimesh.buffer = first
		node.visible = true
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var shade := MultiMeshInstance3D.new()
		shade.multimesh = node.multimesh
		shade.material_override = _far_shade
		shade.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY
		node.add_child(shade)
	_chunks[chunk] = {"node": node, "species": species, "cells": {}, "count": count, "wood": wood}
	_wood.put(chunk, wood)
	var away := _chunk_distance(chunk, _camera.global_position)
	_tune(chunk, away)
	if away < MID_M * Quality.tree_distance:
		_dirty = true


## A flat disc of radius 1, with a ring half-way out so that it bends with the ground.
static func _disc() -> ArrayMesh:
	const SIDES := 10
	var points := PackedVector3Array([Vector3.ZERO])
	var indices := PackedInt32Array()
	for i in SIDES:
		var out := Vector3(cos(TAU * i / SIDES), 0.0, sin(TAU * i / SIDES))
		points.append_array([out * 0.5, out])
		var a := 1 + i * 2
		var b := 1 + (i + 1) % SIDES * 2
		indices.append_array([0, a, b, a, a + 1, b + 1, a, b + 1, b])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	# Scaled by the tree like every ring; room for slopes.
	mesh.custom_aabb = AABB(Vector3(-1, -1, -1), Vector3(2, 2, 2))
	return mesh


## Mesh cell -> {height, trees: variant slot -> buffer}.
func _cells(data: Dictionary) -> Dictionary:
	var cells: Dictionary = data["cells"]
	if not cells.is_empty():
		return cells
	var species: Array = data["species"]
	for kind in species.size():
		var source: PackedFloat32Array = species[kind]
		for i in source.size() / STRIDE:
			var from := i * STRIDE
			var cell := Vector2i(floori(source[from + 3] / CELL_M), floori(source[from + 11] / CELL_M))
			if not cells.has(cell):
				cells[cell] = {"trees": {}, "height": source[from + 7]}
			var slot := _first_variant[kind] + _variant(kind, source[from + 13], source[from + 14])
			var trees: Dictionary = cells[cell]["trees"]
			if not trees.has(slot):
				trees[slot] = PackedFloat32Array()
			# Packed arrays held in a container are appended in place.
			trees[slot].append_array(source.slice(from, from + STRIDE))
	return cells


## Whether a sphere may come into view before the next refill. Planes as from Camera3D.get_frustum().
static func in_view(planes: Array[Plane], centre: Vector3, radius: float, away: float) -> bool:
	# Room for the turn that triggers a refill.
	var limit := radius + away * 0.3
	for side in range(2, 6):
		if planes[side].distance_to(centre) > limit:
			return false
	return true


func _fill_rings(at: Vector3, toward: Vector3) -> void:
	_fill_at = at
	_fill_toward = toward
	_dirty = false
	var near := NEAR_M * Quality.tree_distance
	var mid := MID_M * Quality.tree_distance
	var shade := SHADE_M * Quality.tree_distance
	var half := CELL_M * 0.71 + REFILL_M
	var planes := _camera.get_frustum()
	var near_buffers: Array[PackedFloat32Array] = []
	var shade_buffers: Array[PackedFloat32Array] = []
	var mid_buffers: Array[PackedFloat32Array] = []
	var contacts := PackedFloat32Array()
	near_buffers.resize(_variant_total)
	shade_buffers.resize(_variant_total)
	mid_buffers.resize(_variant_total)
	for chunk: Vector2i in _chunks:
		if _chunk_distance(chunk, at) > mid:
			continue
		var cells := _cells(_chunks[chunk])
		for cell: Vector2i in cells:
			var offset := (Vector2(cell) + Vector2(0.5, 0.5)) * CELL_M - Vector2(at.x, at.z)
			var away := Vector3(offset.x, cells[cell]["height"] - at.y, offset.y).length()
			if away - half > mid:
				continue
			var is_near := away - half < near + 4.0
			# Trees stand up to 60 m tall.
			var seen := in_view(planes, Vector3(at.x + offset.x, cells[cell]["height"] + 28.0, at.z + offset.y), half + 30.0, away)
			if not seen and not is_near:
				continue
			var trees: Dictionary = cells[cell]["trees"]
			for slot: int in trees:
				# Trees out of view still cast shadows into it.
				if away - half < shade + 4.0:
					shade_buffers[slot].append_array(trees[slot])
				if is_near and seen:
					near_buffers[slot].append_array(trees[slot])
				if seen and away - half < CONTACT_M:
					contacts.append_array(trees[slot])
				if seen and away + half > near - 8.0:
					mid_buffers[slot].append_array(trees[slot])
	_set_ring(_contact, contacts)
	for slot in _variant_total:
		_set_ring(_shade[slot], shade_buffers[slot])
		_set_ring(_near[slot], near_buffers[slot])
		_shade[slot].visible = _shade[slot].visible and Quality.shadow_quality > 0
		_set_ring(_mid[slot], mid_buffers[slot])


## Pads `buffer` in place, so pass each buffer once.
func _set_ring(ring: MultiMeshInstance3D, buffer: PackedFloat32Array) -> void:
	var count := buffer.size() / STRIDE
	ring.visible = count > 0
	if count == 0:
		return
	var multimesh := ring.multimesh
	if count > multimesh.instance_count or count * 3 < multimesh.instance_count:
		multimesh.instance_count = count + 64
	buffer.resize(multimesh.instance_count * STRIDE)
	multimesh.buffer = buffer
	multimesh.visible_instance_count = count
