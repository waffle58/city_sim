extends Node3D
## Grass and flowers: patches of tufts in two densities around the camera. The shader decides what
## grows where; this only lists the patches in view.

const Library := preload("res://assets/vegetation/library.gd")
const Scatter := preload("res://world/vegetation/scatter.gd")
const Ground := preload("res://world/terrain/terrain_renderer.gd")
const Rings := preload("res://world/vegetation/vegetation_renderer.gd")
const SHADER := preload("res://world/vegetation/meadow.gdshader")
const REFILL_M := 4.0
## Patch side, tufts per patch, cards per tuft, and the distances over which tufts thin out.
## The first lies over the second.
const FIELDS: Array[Dictionary] = [
	{"size": 4.0, "tufts": 150, "cards": 3, "thin": Vector2(7.0, 32.0)},
	{"size": 8.0, "tufts": 210, "cards": 2, "thin": Vector2(24.0, 115.0)},
]
const SHARED := ["layers", "color_near", "color_near_area", "cover_mask", "cover_mask_area", "noise_map", "sea_level"]

var _bridge: Node
var _camera: Camera3D
var _scatter: Scatter
## Patch centre -> whether nothing grows there: most of a dense forest.
var _bare := {}
var _nodes: Array[MultiMeshInstance3D] = []
var _fill_at := Vector3.INF
var _fill_toward := Vector3.ZERO


func setup(bridge: Node, camera: Camera3D, scatter: Scatter) -> void:
	_bridge = bridge
	_camera = camera
	_scatter = scatter
	if Ground.shared == null:
		set_process(false)
		return
	for field in FIELDS:
		var material := ShaderMaterial.new()
		material.shader = SHADER
		material.set_shader_parameter("cards", load(Library.MEADOW_ALBEDO))
		material.set_shader_parameter("patch_size", field["size"])
		for key: String in SHARED:
			var value: Variant = Ground.shared.get_shader_parameter(key)
			if value != null:
				material.set_shader_parameter(key, value)
		var node := MultiMeshInstance3D.new()
		node.multimesh = MultiMesh.new()
		node.multimesh.transform_format = MultiMesh.TRANSFORM_3D
		node.multimesh.mesh = _patch(field)
		node.material_override = material
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(node)
		_nodes.append(node)
	apply_quality()


func apply_quality() -> void:
	for i in _nodes.size():
		_nodes[i].material_override.set_shader_parameter("thin", FIELDS[i]["thin"] * Quality.tree_distance)
	_fill_at = Vector3.INF


func _process(_delta: float) -> void:
	var at := _camera.global_position
	var toward := -_camera.global_basis.z
	if at.distance_to(_fill_at) > REFILL_M or toward.dot(_fill_toward) < Rings.REFILL_TURN:
		_fill(at, toward)


func _fill(at: Vector3, toward: Vector3) -> void:
	_fill_at = at
	_fill_toward = toward
	var above: float = maxf(at.y - _bridge.get_terrain_height(at.x, at.z), 0.0)
	var planes := _camera.get_frustum()
	var here := Vector2(at.x, at.z)
	for i in _nodes.size():
		var size: float = FIELDS[i]["size"]
		var far: float = FIELDS[i]["thin"].y * Quality.tree_distance
		var reach := sqrt(maxf(far * far - above * above, 0.0))
		var buffer := PackedFloat32Array()
		var centre := Vector2i((here / size).floor())
		var span := ceili((reach + REFILL_M) / size) if reach > 0.0 else -1
		for z in range(-span, span + 1):
			for x in range(-span, span + 1):
				var corner := Vector2(centre + Vector2i(x, z)) * size
				var middle := corner + Vector2(size, size) * 0.5
				var away := middle.distance_to(here)
				if away > reach + size * 0.71 + REFILL_M:
					continue
				var ground: float = _bridge.get_terrain_height(middle.x, middle.y)
				if Rings.in_view(planes, Vector3(middle.x, ground, middle.y), size * 0.9 + REFILL_M, away) and not _is_bare(middle):
					buffer.append_array(PackedFloat32Array([1, 0, 0, corner.x, 0, 1, 0, ground, 0, 0, 1, corner.y]))
		var count := buffer.size() / 12
		var node := _nodes[i]
		node.visible = count > 0
		if count == 0:
			continue
		if count > node.multimesh.instance_count:
			node.multimesh.instance_count = count + 64
		buffer.resize(node.multimesh.instance_count * 12)
		node.multimesh.buffer = buffer
		node.multimesh.visible_instance_count = count
		node.custom_aabb = AABB(at - Vector3.ONE * (far + 50.0), Vector3.ONE * (far + 50.0) * 2.0)


func _is_bare(middle: Vector2) -> bool:
	if not _bare.has(middle):
		if _bare.size() > 8000:
			_bare.clear()
		_bare[middle] = _scatter.is_bare(middle)
	return _bare[middle]


## Tufts spread evenly but not in rows; each is a few leaning cards.
func _patch(field: Dictionary) -> ArrayMesh:
	var random := RandomNumberGenerator.new()
	random.seed = 11
	var tufts: int = field["tufts"]
	var cards: int = field["cards"]
	var vertices := PackedVector3Array()
	var uv := PackedVector2Array()
	var uv2 := PackedVector2Array()
	var indices := PackedInt32Array()
	for n in tufts:
		# A low-discrepancy sequence, loosened a little.
		var place := Vector2(fposmod(n * 0.7548777 + random.randf() * 0.03, 1.0), fposmod(n * 0.5698403 + random.randf() * 0.03, 1.0))
		for card in cards:
			var turn := PI * card / cards + random.randf_range(-0.2, 0.2)
			var along := Vector3(cos(turn), 0, sin(turn)) * 0.5
			var lean := Vector3(-sin(turn), 0, cos(turn)) * random.randf_range(0.1, 0.4) * (1.0 if card % 2 == 0 else -1.0)
			var first := vertices.size()
			vertices.append_array([-along, along, along + lean + Vector3.UP, -along + lean + Vector3.UP])
			# Half the cards are mirrored.
			var left := 0.01 if random.randf() < 0.5 else 0.99
			uv.append_array([Vector2(left, 0.995), Vector2(1.0 - left, 0.995), Vector2(1.0 - left, 0.01), Vector2(left, 0.01)])
			uv2.append_array([place, place, place, place])
			indices.append_array([first, first + 2, first + 1, first, first + 3, first + 2])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_TEX_UV] = uv
	arrays[Mesh.ARRAY_TEX_UV2] = uv2
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh
