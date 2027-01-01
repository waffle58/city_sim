extends SceneTree

## tools/dev.sh godot --script res://world/overlays/overlay_test.gd
## Draws each aid over a bumpy test ground, checks that it changed the picture
## and that clearing restores it, and saves PNGs to captures/overlays/.

const Overlay := preload("res://world/overlays/ground_overlay.gd")


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	root.size = Vector2i(1280, 720)
	var noise := FastNoiseLite.new()
	noise.frequency = 0.006
	var plane := PlaneMesh.new()
	plane.size = Vector2(800, 800)
	plane.subdivide_width = 200
	plane.subdivide_depth = 200
	var tool := SurfaceTool.new()
	tool.create_from(plane, 0)
	var data := MeshDataTool.new()
	data.create_from_surface(tool.commit(), 0)
	for i in data.get_vertex_count():
		var v := data.get_vertex(i)
		v.y = noise.get_noise_2d(v.x, v.z) * 22.0
		data.set_vertex(i, v)
	var bumpy := ArrayMesh.new()
	data.commit_to_surface(bumpy)
	tool.create_from(bumpy, 0)
	tool.generate_normals()
	var ground := MeshInstance3D.new()
	ground.mesh = tool.commit()
	var paint := StandardMaterial3D.new()
	paint.albedo_color = Color(0.25, 0.32, 0.17)
	ground.material_override = paint
	ground.position.y = 500.0
	root.add_child(ground)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-40, 30, 0)
	root.add_child(sun)
	var camera := Camera3D.new()
	camera.far = 5000.0
	root.add_child(camera)
	camera.look_at_from_position(Vector3(0, 680, 260), Vector3(0, 500, 0))
	camera.make_current()
	var overlay := Overlay.new()
	root.add_child(overlay)
	overlay.move_cursor(Vector3(0, 500, 0))

	var folder := ProjectSettings.globalize_path("res://").path_join("../captures/overlays")
	DirAccess.make_dir_recursive_absolute(folder)
	var plain := await _shot()
	var aids := {
		"contours": func() -> void: overlay.show_contours(true),
		"slope": func() -> void: overlay.show_slope(true),
		"grid": func() -> void: overlay.show_grid(true, Vector2.ZERO, 0.3),
		"brush": func() -> void: overlay.show_brush(60.0),
		"angle": func() -> void: overlay.show_angle(Vector3(0, 500, 0), Vector2(1, 0), Vector2(0.4, -1), 70.0),
	}
	var failures := 0
	for aid: String in aids:
		aids[aid].call()
		var picture := await _shot()
		picture.save_png(folder.path_join(aid + ".png"))
		var drawn := _difference(plain, picture)
		# Brush and angle aids stay near the centre, so the far ridges must not change.
		var strip := Rect2i(0, 0, 1280, 250)
		var stray := 0.0
		if aid in ["brush", "angle"]:
			stray = _difference(plain.get_region(strip), picture.get_region(strip))
		overlay.clear()
		var restored := _difference(plain, await _shot())
		var passed := drawn > 0.0005 and restored < 0.0001 and stray < 0.00001 and not overlay.visible
		failures += 0 if passed else 1
		print("%s %s: drawn %.4f, stray %.6f, left after clearing %.5f" % ["PASS" if passed else "FAIL", aid, drawn, stray, restored])
	quit(failures)


func _shot() -> Image:
	for i in 4:
		await process_frame
	await RenderingServer.frame_post_draw
	return root.get_texture().get_image()


func _difference(a: Image, b: Image) -> float:
	return a.compute_image_metrics(b, false)["mean"] / 255.0
