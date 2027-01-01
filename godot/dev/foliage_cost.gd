extends "res://dev/bench.gd"
## What each part of the vegetation costs: every view is measured whole, then with one part hidden
## (milliseconds of GPU time, millions of triangles).
## Same arguments as bench.gd.


func _visit(view: String, stop: Dictionary) -> void:
	await super(view, stop)
	var whole: float = await _gpu_ms()
	var drawn := Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME) / 1.0e6
	var parts := _parts()
	var line := "cost: %s  whole %.2f" % [view, whole]
	for part: String in parts:
		var hidden: Array[Node3D] = []
		for node: Node3D in parts[part]:
			if node.visible:
				node.visible = false
				# The canopy shows itself again every frame.
				node.set_process(false)
				hidden.append(node)
		var cost: float = whole - await _gpu_ms()
		line += "  %s %.2f (%.2fM)" % [part, cost, drawn - Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME) / 1.0e6]
		for node in hidden:
			node.visible = true
			node.set_process(node.has_method("_process"))
	print(line)


func _gpu_ms() -> float:
	var frames := PackedFloat32Array()
	var gpu := PackedFloat32Array()
	var cpu := PackedFloat32Array()
	await _sample(0.3, frames, gpu, cpu, Callable())
	gpu.clear()
	await _sample(0.9, frames, gpu, cpu, Callable())
	return _spread(gpu)["mean"]


func _parts() -> Dictionary:
	var trees: Node3D = main.renderers["vegetation"]
	var scatter: Node3D = trees._scatter
	var parts := {
		"all": [trees], "near": trees._near, "mid": trees._mid, "near_shade": trees._shade,
		"far": [], "far_shade": [], "meadow": [trees._meadow], "canopy": [trees._canopy], "scatter": [scatter], "scatter_shade": [],
	}
	for data: Dictionary in trees._chunks.values():
		if data["node"] != null:
			parts["far"].append(data["node"])
			parts["far_shade"].append(data["node"].get_child(0))
	for pair: Dictionary in scatter._meshes:
		var kind: String = scatter._kinds[pair["type"]]["name"]
		if not parts.has(kind):
			parts[kind] = []
		parts[kind].append_array([pair["near"], pair["far"]])
		if pair["shade"] != null:
			parts["scatter_shade"].append(pair["shade"])
	return parts
