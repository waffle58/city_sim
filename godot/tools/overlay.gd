extends RefCounted
## Ground-hugging guide shapes for tool previews. They ignore depth so a forest
## cannot hide what is being built.

const LIFT := 0.35


static func material(color: Color, priority := 0) -> StandardMaterial3D:
	var out := StandardMaterial3D.new()
	out.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	out.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	out.albedo_color = color
	out.no_depth_test = true
	out.disable_fog = true
	out.cull_mode = BaseMaterial3D.CULL_DISABLED
	out.render_priority = 10 + priority
	return out


static func instance(parent: Node3D, color: Color, priority := 0) -> MeshInstance3D:
	var out := MeshInstance3D.new()
	out.material_override = material(color, priority)
	out.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	parent.add_child(out)
	return out


static func tint(target: MeshInstance3D, color: Color) -> void:
	(target.material_override as StandardMaterial3D).albedo_color = color


## Flat strip of `width` metres along `points`, following the ground.
static func ribbon(bridge: Node, points: PackedVector2Array, width: float) -> ArrayMesh:
	if points.size() < 2:
		return null
	var vertices := PackedVector3Array()
	var indices := PackedInt32Array()
	for index in points.size():
		var ahead := points[mini(index + 1, points.size() - 1)]
		var behind := points[maxi(index - 1, 0)]
		var side := (ahead - behind).normalized().orthogonal() * width * 0.5
		var height: float = bridge.get_terrain_height(points[index].x, points[index].y) + LIFT
		vertices.append(Vector3(points[index].x - side.x, height, points[index].y - side.y))
		vertices.append(Vector3(points[index].x + side.x, height, points[index].y + side.y))
		if index > 0:
			var base := index * 2
			indices.append_array([base - 2, base - 1, base, base - 1, base + 1, base])
	return _mesh(vertices, indices)


static func ring(bridge: Node, center: Vector2, radius: float, width: float) -> ArrayMesh:
	var points := PackedVector2Array()
	var count := clampi(int(radius * 0.8), 32, 160)
	for index in count + 1:
		points.append(center + Vector2.from_angle(TAU * index / count) * radius)
	return ribbon(bridge, points, width)


static func disc(bridge: Node, center: Vector2, radius: float) -> ArrayMesh:
	const SPOKES := 48
	const RINGS := 8
	var vertices := PackedVector3Array()
	var indices := PackedInt32Array()
	for step in RINGS + 1:
		for spoke in SPOKES:
			var at := center + Vector2.from_angle(TAU * spoke / SPOKES) * radius * step / RINGS
			vertices.append(Vector3(at.x, bridge.get_terrain_height(at.x, at.y) + LIFT, at.y))
			if step > 0:
				var inner := (step - 1) * SPOKES
				var outer := step * SPOKES
				var next := (spoke + 1) % SPOKES
				indices.append_array([inner + spoke, inner + next, outer + spoke, inner + next, outer + next, outer + spoke])
	return _mesh(vertices, indices)


## Dashed line as separate short strips in one mesh.
static func dashes(bridge: Node, from: Vector2, to: Vector2, width: float, dash: float) -> ArrayMesh:
	var vertices := PackedVector3Array()
	var indices := PackedInt32Array()
	var length := from.distance_to(to)
	if length < 0.1:
		return null
	var direction := (to - from) / length
	var side := direction.orthogonal() * width * 0.5
	dash = maxf(dash, length / 160.0)
	var at := 0.0
	while at < length:
		var base := vertices.size()
		for along: float in [at, minf(at + dash * 0.6, length)]:
			var point := from + direction * along
			var height: float = bridge.get_terrain_height(point.x, point.y) + LIFT
			vertices.append(Vector3(point.x - side.x, height, point.y - side.y))
			vertices.append(Vector3(point.x + side.x, height, point.y + side.y))
		indices.append_array([base, base + 1, base + 2, base + 1, base + 3, base + 2])
		at += dash
	return _mesh(vertices, indices)


## Highlight of one road segment from the bridge.
static func segment(bridge: Node, segment_id: int) -> ArrayMesh:
	var data: Dictionary = bridge.get_segment_highlight_mesh(segment_id)
	return null if data.is_empty() else _mesh(data["positions"], data["indices"])


static func merge(target: ArrayMesh, extra: ArrayMesh) -> ArrayMesh:
	if target == null:
		return extra
	if extra != null:
		target.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, extra.surface_get_arrays(0))
	return target


static func _mesh(vertices: PackedVector3Array, indices: PackedInt32Array) -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_INDEX] = indices
	var out := ArrayMesh.new()
	out.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return out
