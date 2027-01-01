extends SceneTree
## Turns the binary meshes of tools/assets/trees.py and undergrowth.py into ArrayMesh resources.
## Run: tools/dev.sh godot --headless --script res://dev/bake/bake_meshes.gd -- <cache dir> <res dir>

func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	var count := 0
	for name in DirAccess.get_files_at(args[0]):
		if name.ends_with(".bin"):
			convert_mesh(args[0].path_join(name), args[1].path_join(name.get_basename() + ".res"))
			count += 1
	print("meshes: ", count)
	quit()


func convert_mesh(source: String, target: String) -> void:
	var file := FileAccess.open(source, FileAccess.READ)
	var vertex_count := file.get_32()
	var index_count := file.get_32()
	var v := file.get_buffer(vertex_count * 72).to_float32_array()
	var positions := PackedVector3Array()
	var normals := PackedVector3Array()
	var tangents := PackedFloat32Array()
	var colors := PackedColorArray()
	var uv := PackedVector2Array()
	var uv2 := PackedVector2Array()
	for i in vertex_count:
		var o := i * 18
		positions.append(Vector3(v[o], v[o + 1], v[o + 2]))
		normals.append(Vector3(v[o + 3], v[o + 4], v[o + 5]))
		for k in 4:
			tangents.append(v[o + 6 + k])
		colors.append(Color(v[o + 10], v[o + 11], v[o + 12], v[o + 13]))
		uv.append(Vector2(v[o + 14], v[o + 15]))
		uv2.append(Vector2(v[o + 16], v[o + 17]))
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = positions
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_TANGENT] = tangents
	arrays[Mesh.ARRAY_COLOR] = colors
	arrays[Mesh.ARRAY_TEX_UV] = uv
	arrays[Mesh.ARRAY_TEX_UV2] = uv2
	arrays[Mesh.ARRAY_INDEX] = file.get_buffer(index_count * 4).to_int32_array()
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	# The meshes bend in the wind and are drawn through MultiMesh.
	mesh.custom_aabb = mesh.get_aabb().grow(0.05)
	ResourceSaver.save(mesh, target, ResourceSaver.FLAG_COMPRESS)
