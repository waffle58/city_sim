extends MultiMeshInstance3D

const COUNT := 100000
const AREA := 200.0
const SPEED := 8.0

var positions: PackedVector3Array
var headings: PackedFloat32Array

func _ready() -> void:
	# 4.7: format must be set BEFORE instance_count (which clears buffers).
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.instance_count = COUNT
	multimesh.visible_instance_count = COUNT

	randomize()
	positions.resize(COUNT)
	headings.resize(COUNT)
	for i in COUNT:
		positions[i] = Vector3(
			randf_range(-AREA, AREA),
			0.5,
			randf_range(-AREA, AREA)
		)
		headings[i] = randf_range(-PI, PI)

	_push_buffer()

func _process(delta: float) -> void:
	for i in COUNT:
		var p: Vector3 = positions[i]
		p.x += cos(headings[i]) * SPEED * delta
		p.z += sin(headings[i]) * SPEED * delta
		if p.x > AREA: p.x = -AREA
		if p.x < -AREA: p.x = AREA
		if p.z > AREA: p.z = -AREA
		if p.z < -AREA: p.z = AREA
		positions[i] = p
	_push_buffer()

func _push_buffer() -> void:
	var buf := PackedFloat32Array()
	buf.resize(COUNT * 12)
	for i in COUNT:
		var base := i * 12
		var p: Vector3 = positions[i]
		buf[base + 0] = 1.0
		buf[base + 3] = p.x
		buf[base + 5] = 1.0
		buf[base + 7] = p.y
		buf[base + 10] = 1.0
		buf[base + 11] = p.z
	multimesh.buffer = buf
