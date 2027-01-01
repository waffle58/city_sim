extends SceneTree
## Renders wrapping 256 m forest patches from straight above, built from the library's own trees.
## Run: tools/dev.sh godot --script res://dev/bake/bake_canopy.gd -- <output dir>
## Then tools/assets/pack_canopy.py and pack_textures.gd.

const Library := preload("res://assets/vegetation/library.gd")
const TILE := 256.0
const SIDE := 4096
const PATCHES := ["conifer", "mixed", "young"]


func _initialize() -> void:
	run.call_deferred()


func run() -> void:
	var target := OS.get_cmdline_user_args()[0]
	var viewport := SubViewport.new()
	viewport.size = Vector2i(SIDE, SIDE)
	viewport.transparent_bg = true
	viewport.own_world_3d = true
	viewport.positional_shadow_atlas_size = 0
	root.add_child(viewport)
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.position = Vector3(0, 100, 0)
	camera.rotation_degrees = Vector3(-90, 0, 0)
	camera.size = TILE
	viewport.add_child(camera)
	camera.make_current()
	var material := ShaderMaterial.new()
	material.shader = load("res://dev/bake/tree_capture.gdshader")
	var source: ShaderMaterial = load(Library.TREE_MATERIAL)
	for name in ["foliage_albedo", "foliage_normal"]:
		material.set_shader_parameter(name, source.get_shader_parameter(name))
	for index in PATCHES.size():
		var stand := Node3D.new()
		viewport.add_child(stand)
		plant(stand, index, material)
		material.set_shader_parameter("height_range", Library.CANOPY[index]["height_m"])
		for pass_index in [0, 2, 3, 4]:
			material.set_shader_parameter("pass_index", pass_index)
			viewport.render_target_update_mode = SubViewport.UPDATE_ONCE
			await process_frame
			await RenderingServer.frame_post_draw
			var image := viewport.get_texture().get_image()
			image.convert(Image.FORMAT_RGBA8)
			var file := FileAccess.open(target.path_join("canopy_%d_%d.rgba" % [index, pass_index]), FileAccess.WRITE)
			file.store_buffer(image.get_data())
			file.close()
		stand.free()
	print("canopy baked")
	quit()


func plant(stand: Node3D, patch: int, material: Material) -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 40 + patch
	var groves := FastNoiseLite.new()
	groves.seed = 5
	groves.frequency = 1.0
	var cells: int = [50, 52, 86][patch]
	var step := TILE / cells
	var tallest: float = Library.CANOPY[patch]["height_m"]
	var batches := {}
	for z in cells:
		for x in cells:
			var p := Vector2(x + 0.5 + rng.randf_range(-0.42, 0.42), z + 0.5 + rng.randf_range(-0.42, 0.42)) * step
			# Noise on a torus, so groves and gaps wrap.
			var a := p / TILE * TAU
			var g := groves.get_noise_3d(cos(a.x) * 2.3 + 7.0, sin(a.x) * 2.3 + cos(a.y) * 2.3, sin(a.y) * 2.3)
			var species: int = [0, 1, 1, 2][rng.randi() % 4]
			var height := tallest * rng.randf_range(0.62, 0.97)
			if patch == 0 and rng.randf() < 0.05:
				continue
			if patch == 1 and g + rng.randf_range(-0.3, 0.3) > 0.02:
				species = 3
				height = tallest * rng.randf_range(0.42, 0.62)
			elif patch == 2:
				species = 4
				height = tallest * rng.randf_range(0.6, 0.98)
			var key := species * 10 + rng.randi() % (3 if species == 3 else 2)
			if not batches.has(key):
				batches[key] = [] as Array[Transform3D]
			var basis := Basis(Vector3.UP, rng.randf() * TAU).scaled(Vector3.ONE * height)
			for oz in [-1, 0, 1]:
				for ox in [-1, 0, 1]:
					var at := p + Vector2(ox - 0.5, oz - 0.5) * TILE
					if absf(at.x) < TILE * 0.5 + 12.0 and absf(at.y) < TILE * 0.5 + 12.0:
						batches[key].append(Transform3D(basis, Vector3(at.x, 0, at.y)))
	for key: int in batches:
		var multi := MultiMesh.new()
		multi.transform_format = MultiMesh.TRANSFORM_3D
		multi.mesh = Library.tree_mesh(key / 10, key % 10, 0)
		multi.instance_count = batches[key].size()
		for i in batches[key].size():
			multi.set_instance_transform(i, batches[key][i])
		var node := MultiMeshInstance3D.new()
		node.multimesh = multi
		node.material_override = material
		stand.add_child(node)
