extends SceneTree
## Simplifies scanned glTF props into two-level meshes for the undergrowth material.
## Run: tools/dev.sh godot --headless --script res://dev/bake/bake_scans.gd -- <poly haven dir> <res dir>

const PROPS := [
	# name, asset, mesh index, texture layer, triangles for each level, scale, share of the height sunk into the ground
	["driftwood", "dead_tree_trunk_02", 0, 3, [1100, 220], 2.0, 0.3],
	["log", "dead_tree_trunk", 0, 4, [600, 120], 3.0, 0.12],
	["boulder_a", "rock_moss_set_02", 3, 5, [700, 120], 1.0, 0.2],
	["boulder_b", "rock_moss_set_02", 5, 5, [700, 120], 1.0, 0.2],
	["boulder_c", "rock_moss_set_02", 2, 5, [500, 90], 1.0, 0.15],
	["stump", "tree_stump_01", 0, 6, [900, 180], 1.0, 0.05],
]


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	for prop in PROPS:
		var state := GLTFState.new()
		GLTFDocument.new().append_from_file(args[0].path_join("%s/%s_1k.gltf" % [prop[1], prop[1]]), state)
		var source: ImporterMesh = state.meshes[prop[2]].mesh
		var clean := ImporterMesh.new()
		clean.add_surface(Mesh.PRIMITIVE_TRIANGLES, source.get_surface_arrays(0))
		clean.generate_lods(50.0, 25.0, [])
		var arrays := clean.get_surface_arrays(0)
		for lod in 2:
			var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
			for i in clean.get_surface_lod_count(0):
				if indices.size() / 3 <= prop[4][lod] * 1.3:
					break
				indices = clean.get_surface_lod_indices(0, i)
			var target := args[1].path_join("%s_lod%d.res" % [prop[0], lod])
			save_level(arrays, indices, prop[3], prop[5], prop[6], target)
	quit()


func save_level(arrays: Array, indices: PackedInt32Array, layer: int, scale: float, sink: float, target: String) -> void:
	var box := AABB(arrays[Mesh.ARRAY_VERTEX][0], Vector3.ZERO)
	for p: Vector3 in arrays[Mesh.ARRAY_VERTEX]:
		box = box.expand(p)
	var base := Vector3(box.get_center().x, box.position.y + box.size.y * sink, box.get_center().z)
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in indices:
		var p: Vector3 = (arrays[Mesh.ARRAY_VERTEX][i] - base) * scale
		tool.set_normal(arrays[Mesh.ARRAY_NORMAL][i])
		tool.set_uv(arrays[Mesh.ARRAY_TEX_UV][i])
		tool.set_uv2(Vector2(layer, 0))
		tool.set_color(Color(clampf(0.35 + p.y / (box.size.y * scale) * 1.6, 0, 1), 0, 0, 1))
		tool.add_vertex(p)
	tool.generate_tangents()
	tool.index()
	var mesh := tool.commit()
	ResourceSaver.save(mesh, target, ResourceSaver.FLAG_COMPRESS)
	print("%s: %d triangles, size %s" % [target.get_file(), indices.size() / 3, mesh.get_aabb().size])
