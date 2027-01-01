extends SceneTree
## Renders every tree variant into its hemi-octahedral atlas: one tall orthographic picture with the tree
## repeated once per frame, each copy turned so that frame's view direction faces the camera.
## Run: tools/dev.sh godot --script res://dev/bake/bake_impostors.gd -- <output dir>
## Then tools/assets/pack_impostors.py and pack_textures.gd.

const Library := preload("res://assets/vegetation/library.gd")
const GRID := 10
const FRAME := Vector2i(128, 256)
const HALF_HEIGHT := 0.56
const OVERSAMPLE := 3


func _initialize() -> void:
	run.call_deferred()


func run() -> void:
	var target := OS.get_cmdline_user_args()[0]
	var viewport := SubViewport.new()
	viewport.size = FRAME * GRID * OVERSAMPLE
	viewport.transparent_bg = true
	viewport.own_world_3d = true
	viewport.render_target_update_mode = SubViewport.UPDATE_DISABLED
	viewport.positional_shadow_atlas_size = 0
	root.add_child(viewport)
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.position = Vector3(0, 0, 10)
	camera.keep_aspect = Camera3D.KEEP_HEIGHT
	camera.size = 2 * HALF_HEIGHT * GRID
	viewport.add_child(camera)
	camera.make_current()
	var material := ShaderMaterial.new()
	material.shader = load("res://dev/bake/tree_capture.gdshader")
	var source: ShaderMaterial = load(Library.TREE_MATERIAL)
	for name in ["foliage_albedo", "foliage_normal"]:
		material.set_shader_parameter(name, source.get_shader_parameter(name))
	for species in Library.SPECIES.size():
		for variant in Library.variant_count(species):
			var info: Dictionary = Library.SPECIES[species]["variants"][variant]
			var multi := MultiMesh.new()
			multi.transform_format = MultiMesh.TRANSFORM_3D
			multi.mesh = Library.tree_mesh(species, variant, 0)
			multi.instance_count = GRID * GRID
			# Frames are stored half as wide as tall; squeeze the picture to match each tree's own width.
			var squeeze: float = HALF_HEIGHT * 0.5 / Library.impostor_half_width(info)
			for i in GRID * GRID:
				var cell := Vector2(i % GRID, i / GRID)
				var facing := frame_direction(cell)
				var right := Vector3(facing.z, 0, -facing.x).normalized()
				var turn := Basis(right, facing.cross(right), facing).transposed()
				var at := Vector3((cell.x + 0.5 - GRID * 0.5) * HALF_HEIGHT, (GRID * 0.5 - cell.y - 0.5) * 2 * HALF_HEIGHT, 0)
				var stretch := Basis().scaled(Vector3(squeeze, 1, 1))
				multi.set_instance_transform(i, Transform3D(stretch * turn, at + stretch * turn * Vector3(0, -0.5, 0)))
			var node := MultiMeshInstance3D.new()
			node.multimesh = multi
			node.material_override = material
			viewport.add_child(node)
			for index in 3:
				material.set_shader_parameter("pass_index", index)
				viewport.render_target_update_mode = SubViewport.UPDATE_ONCE
				await process_frame
				await RenderingServer.frame_post_draw
				var image := viewport.get_texture().get_image()
				image.convert(Image.FORMAT_RGBA8)
				var file := FileAccess.open(target.path_join("impostor_%s_%d.rgba" % [info["name"], index]), FileAccess.WRITE)
				file.store_buffer(image.get_data())
				file.close()
			node.free()
	print("impostors baked at ", viewport.size)
	quit()


func frame_direction(cell: Vector2) -> Vector3:
	var e := cell / (GRID - 1.0) * 2.0 - Vector2.ONE
	var p := Vector2(e.x + e.y, e.x - e.y) * 0.5
	return Vector3(p.x, 1.0 - absf(p.x) - absf(p.y), p.y).normalized()
