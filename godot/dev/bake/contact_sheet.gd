extends SceneTree
## Renders the tree library for inspection.
## Run: tools/dev.sh godot --script res://dev/bake/contact_sheet.gd -- <output dir> <view> [view...]
## Any view may end in :noshadow.
## Views: species<n>:<elevation degrees>[:<close>] | forest<tier>:<elevation> | canopy:<elevation> | under:<elevation> | ground:<elevation> | perf:<elevation>

const Library := preload("res://assets/vegetation/library.gd")
var camera := Camera3D.new()
var sun := DirectionalLight3D.new()
var stage := Node3D.new()
var mesh_material: ShaderMaterial = load(Library.TREE_MATERIAL)
var impostor_material: ShaderMaterial


func _initialize() -> void:
	run.call_deferred()


func run() -> void:
	var args := OS.get_cmdline_user_args()
	root.size = Vector2i(1920, 1080)
	root.content_scale_mode = Window.CONTENT_SCALE_MODE_DISABLED
	if ResourceLoader.exists("res://assets/vegetation/impostor_albedo.res"):
		impostor_material = load(Library.IMPOSTOR_MATERIAL)
	RenderingServer.viewport_set_measure_render_time(root.get_viewport_rid(), true)
	build_world()
	for view in args.slice(1):
		for child in stage.get_children():
			child.free()
		var parts := view.split(":")
		sun.shadow_enabled = not view.ends_with("noshadow")
		var elevation := deg_to_rad(float(parts[1]))
		if view.begins_with("species"):
			show_species(int(parts[0].trim_prefix("species")), elevation, parts.has("close"))
		elif view.begins_with("forest"):
			show_forest(parts[0].trim_prefix("forest"), elevation)
		elif view.begins_with("canopy"):
			show_canopy(elevation)
		elif view.begins_with("under"):
			show_undergrowth(elevation)
		elif view.begins_with("ground"):
			show_ground(elevation)
		elif view.begins_with("perf"):
			show_forest("2", elevation, Vector2(0, -400), 200)
			look_from(Vector3(0, 15, 0), 420, elevation, 60)
		for i in 12:
			await process_frame
		var gpu := 0.0
		for i in 40:
			await process_frame
			gpu += RenderingServer.viewport_get_measured_render_time_gpu(root.get_viewport_rid()) / 40.0
		root.get_texture().get_image().save_png(args[0].path_join(view.replace(":", "_") + ".png"))
		print(view, " gpu %.2f ms, primitives " % gpu, root.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE, Viewport.RENDER_INFO_PRIMITIVES_IN_FRAME))
	quit()


func build_world() -> void:
	root.add_child(stage)
	root.add_child(camera)
	camera.far = 6000
	camera.make_current()
	sun.rotation = Vector3(deg_to_rad(-42), deg_to_rad(-55), 0)
	sun.light_energy = 1.6
	sun.light_color = Color(1.0, 0.95, 0.87)
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 700
	root.add_child(sun)
	var sky := Sky.new()
	var look := ProceduralSkyMaterial.new()
	look.sky_top_color = Color(0.25, 0.42, 0.68)
	look.sky_horizon_color = Color(0.66, 0.74, 0.82)
	look.ground_horizon_color = Color(0.5, 0.55, 0.55)
	look.ground_bottom_color = Color(0.10, 0.11, 0.08)
	sky.sky_material = look
	var world := WorldEnvironment.new()
	world.environment = Environment.new()
	world.environment.background_mode = Environment.BG_SKY
	world.environment.sky = sky
	world.environment.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	world.environment.tonemap_mode = Environment.TONE_MAPPER_AGX
	root.add_child(world)
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(6000, 6000)
	var earth := StandardMaterial3D.new()
	earth.albedo_color = Color(0.16, 0.17, 0.09)
	earth.roughness = 1
	plane.material = earth
	ground.mesh = plane
	root.add_child(ground)


func place(mesh: Mesh, material: Material, transforms: Array[Transform3D], custom: Array[Color]) -> void:
	var multi := MultiMesh.new()
	multi.transform_format = MultiMesh.TRANSFORM_3D
	multi.use_custom_data = true
	multi.mesh = mesh
	multi.instance_count = transforms.size()
	for i in transforms.size():
		multi.set_instance_transform(i, transforms[i])
		multi.set_instance_custom_data(i, custom[i])
	var node := MultiMeshInstance3D.new()
	node.multimesh = multi
	node.material_override = material
	stage.add_child(node)


func tier_mesh(species: int, variant: int, tier: int) -> Mesh:
	return Library.impostor_mesh(species, variant) if tier == 2 else Library.tree_mesh(species, variant, tier)


func tier_material(tier: int) -> Material:
	return impostor_material if tier == 2 else mesh_material


func look_from(target: Vector3, distance: float, elevation: float, fov: float) -> void:
	camera.fov = fov
	camera.position = target + Vector3(0, sin(elevation), cos(elevation)) * distance
	camera.look_at(target, Vector3.UP if elevation < 1.5 else Vector3.FORWARD)


func show_species(species: int, elevation: float, close: bool) -> void:
	var tiers := 3 if impostor_material else 2
	var x := 0.0
	var tallest := 0.0
	for variant in Library.variant_count(species):
		var info: Dictionary = Library.SPECIES[species]["variants"][variant]
		var height: float = info["height_m"]
		var spacing := maxf(info["radius"] * 2.3, 0.3) * height
		tallest = maxf(tallest, height)
		for tier in tiers:
			x += spacing * 0.5
			var at: Array[Transform3D] = [Transform3D(Basis().scaled(Vector3.ONE * height), Vector3(x, 0, 0))]
			var custom: Array[Color] = [Color(0.5, 0.2, height, 0.5)]
			place(tier_mesh(species, variant, tier), tier_material(tier), at, custom)
			x += spacing * 0.5
	var target := Vector3(x * 0.5, tallest * 0.45, 0)
	if close:
		var info: Dictionary = Library.SPECIES[species]["variants"][0]
		var h: float = info["height_m"]
		look_from(Vector3(info["radius"] * 1.5 * h, h * 0.62, 0), h * 0.9, elevation, 50)
	else:
		var span := maxf(x * 1.04, tallest * 1.25 * 16.0 / 9.0)
		look_from(target, span * 0.5 / tan(deg_to_rad(15)) * 9.0 / 16.0, elevation, 30)


## A mixed stand about 400 m wide. tier "0", "1", "2", or "x" for a cross-fade between 1 and 2 half-way back.
func show_forest(tier: String, elevation: float, centre := Vector2.ZERO, side := 0) -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 7
	var at := {}
	var custom := {}
	var columns := side if side else 70
	var rows := side if side else 62
	for gz in rows:
		for gx in columns:
			var species: int = [0, 1, 1, 2, 2, 0, 3, 5][rng.randi() % 8]
			if species > 2 and rng.randf() < 0.6:
				species = 1
			var variant := rng.randi() % mini(2, Library.variant_count(species))
			var height: float = Library.SPECIES[species]["variants"][variant]["height_m"] * rng.randf_range(0.6, 0.95)
			var p := Vector3(centre.x + (gx - columns / 2) * 6.6 + rng.randf_range(-2.8, 2.8), 0, centre.y + (gz - rows / 2) * 6.6 + rng.randf_range(-2.8, 2.8))
			var key := species * 10 + variant
			if not at.has(key):
				at[key] = [] as Array[Transform3D]
				custom[key] = [] as Array[Color]
			at[key].append(Transform3D(Basis(Vector3.UP, rng.randf() * TAU).scaled(Vector3.ONE * height), p))
			custom[key].append(Color(rng.randf(), rng.randf(), height, 0.5))
	for key: int in at:
		if tier == "x":
			var near := mesh_material.duplicate()
			near.set_shader_parameter("fade_out_start", 290.0)
			near.set_shader_parameter("fade_out_end", 330.0)
			var far := impostor_material.duplicate()
			far.set_shader_parameter("fade_in_start", 290.0)
			far.set_shader_parameter("fade_in_end", 330.0)
			place(tier_mesh(key / 10, key % 10, 1), near, at[key], custom[key])
			place(tier_mesh(key / 10, key % 10, 2), far, at[key], custom[key])
		else:
			place(tier_mesh(key / 10, key % 10, int(tier)), tier_material(int(tier)), at[key], custom[key])
	look_from(Vector3(0, 15, 0), 310, elevation, 45)


## Left half impostors, right half the canopy texture on raised ground, seen from 1.1 km.
func show_canopy(elevation: float) -> void:
	show_forest("2", elevation, Vector2(-230, 0))
	var material := ShaderMaterial.new()
	material.shader = load("res://dev/bake/canopy_preview.gdshader")
	material.set_shader_parameter("canopy_albedo", load(Library.CANOPY_ALBEDO))
	material.set_shader_parameter("canopy_normal", load(Library.CANOPY_NORMAL))
	material.set_shader_parameter("raise", 38.0)
	var plane := PlaneMesh.new()
	plane.size = Vector2(460, 410)
	plane.subdivide_width = 460
	plane.subdivide_depth = 410
	plane.material = material
	var node := MeshInstance3D.new()
	node.mesh = plane
	node.position = Vector3(232, 0, 0)
	stage.add_child(node)
	look_from(Vector3(0, 15, 0), 1100, elevation, 30)


func show_undergrowth(elevation: float) -> void:
	var material: Material = load(Library.UNDERGROWTH_MATERIAL)
	var x := 0.0
	for kind in Library.UNDERGROWTH:
		for name: String in kind["meshes"]:
			var gap: float = kind["radius_m"] * 2.0 + 0.3
			for lod in 2:
				var at: Array[Transform3D] = [Transform3D(Basis(), Vector3(x + gap * 0.5, 0, (lod * 2 - 1) * -2.2))]
				var custom: Array[Color] = [Color(0.5, 0.3, kind["height_m"], 0)]
				place(load(Library.undergrowth_path(name, lod)), material, at, custom)
			x += gap
	look_from(Vector3(x * (0.2 if elevation < 0.5 else 0.72), 0.5, 0), 15, elevation, 40)


## Every ground and road layer on 20 m squares, tiled at its real size.
func show_ground(elevation: float) -> void:
	var ground := preload("res://assets/terrain/library.gd")
	var roads := preload("res://assets/roads/library.gd")
	for i in ground.LAYERS.size() + roads.LAYERS.size():
		var is_road := i >= ground.LAYERS.size()
		var layer := i - ground.LAYERS.size() if is_road else i
		var source: Script = roads if is_road else ground
		var material := ShaderMaterial.new()
		material.shader = load("res://dev/bake/ground_preview.gdshader")
		material.set_shader_parameter("surface", load(source.SURFACE))
		material.set_shader_parameter("detail", load(source.DETAIL))
		material.set_shader_parameter("layer", layer)
		material.set_shader_parameter("tile", source.LAYERS[layer]["tile_m"])
		var plane := PlaneMesh.new()
		plane.size = Vector2(20, 20)
		plane.material = material
		var node := MeshInstance3D.new()
		node.mesh = plane
		node.position = Vector3((i % 5 - 2) * 20.3, 0.2, (i / 5 - 1) * 20.3)
		stage.add_child(node)
	look_from(Vector3.ZERO, 75, elevation, 45)
