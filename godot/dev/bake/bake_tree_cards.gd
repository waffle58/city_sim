extends SceneTree
## Pictures of the tree species for the tree tool's cards, on a clear background.
## Run: tools/dev.sh godot --script res://dev/bake/bake_tree_cards.gd

const Library := preload("res://assets/vegetation/library.gd")
const SIZE := Vector2i(144, 160)


func _initialize() -> void:
	run.call_deferred()


func run() -> void:
	var folder := ProjectSettings.globalize_path("res://ui/images/trees")
	DirAccess.make_dir_recursive_absolute(folder)
	var view := SubViewport.new()
	view.size = SIZE * 3
	view.transparent_bg = true
	view.own_world_3d = true
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(view)
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	view.add_child(camera)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-40, -50, 0)
	sun.light_energy = 2.2
	view.add_child(sun)
	var world := WorldEnvironment.new()
	world.environment = Environment.new()
	world.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	world.environment.ambient_light_color = Color(0.75, 0.85, 1.0)
	world.environment.ambient_light_energy = 1.1
	view.add_child(world)
	for species in Library.SPECIES.size():
		var info: Dictionary = Library.SPECIES[species]["variants"][0]
		var tree := MultiMeshInstance3D.new()
		tree.multimesh = MultiMesh.new()
		tree.multimesh.transform_format = MultiMesh.TRANSFORM_3D
		tree.multimesh.use_custom_data = true
		tree.multimesh.mesh = Library.tree_mesh(species, 0, 0)
		tree.multimesh.instance_count = 1
		var height: float = info["height_m"]
		tree.multimesh.set_instance_transform(0, Transform3D(Basis.from_scale(Vector3.ONE * height), Vector3.ZERO))
		tree.multimesh.set_instance_custom_data(0, Color(0.6, 0.2, height, 0.5))
		tree.material_override = load(Library.TREE_MATERIAL)
		view.add_child(tree)
		camera.size = height * 1.06
		camera.far = 400.0
		camera.look_at_from_position(Vector3(0, height * 0.5 + 12.0, 120.0), Vector3(0, height * 0.5, 0))
		for i in 12:
			await process_frame
		await RenderingServer.frame_post_draw
		var image := view.get_texture().get_image()
		image.resize(SIZE.x, SIZE.y, Image.INTERPOLATE_LANCZOS)
		print("bake_tree_cards: ", species, " ", info["name"], " ", image.save_png(folder.path_join("%d.png" % species)))
		tree.free()
	quit()
