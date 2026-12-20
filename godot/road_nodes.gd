extends Node3D

## Spheres at every road node — shows where connections live and where
## snapping lands. Rebuilds when get_roads_revision() changes.

@export var bridge_path: NodePath = "../CityBridge"
@export var node_radius := 1.5

@onready var bridge: Node = get_node_or_null(bridge_path)
var last_rev := -1
var mm_instance: MultiMeshInstance3D

func _ready() -> void:
	mm_instance = MultiMeshInstance3D.new()
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	var sphere := SphereMesh.new()
	sphere.radius = node_radius
	sphere.height = node_radius * 2.0
	sphere.radial_segments = 8
	sphere.rings = 4
	mm.mesh = sphere
	mm_instance.multimesh = mm
	var mat := StandardMaterial3D.new()
	mat.albedo_color = Color(0.2, 0.6, 1.0)
	mat.emission_enabled = true
	mat.emission = Color(0.2, 0.6, 1.0)
	mat.emission_energy_multiplier = 2.0
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mm_instance.material_override = mat
	add_child(mm_instance)

func _process(_delta: float) -> void:
	if bridge == null: return
	var rev: int = bridge.get_roads_revision()
	if rev == last_rev: return
	last_rev = rev
	_rebuild()

func _rebuild() -> void:
	var buf: PackedFloat32Array = bridge.get_road_nodes_buffer()
	var count := int(buf.size() / 3.0)
	var mm := mm_instance.multimesh
	mm.instance_count = count
	mm.visible_instance_count = count
	if count == 0:
		return
	var transforms := PackedFloat32Array()
	transforms.resize(count * 12)
	for i in count:
		var x := buf[i * 3 + 0]
		var z := buf[i * 3 + 1]
		var y: float = bridge.get_terrain_height(x, z) + 1.0
		transforms[i * 12 + 0] = 1.0
		transforms[i * 12 + 1] = 0.0
		transforms[i * 12 + 2] = 0.0
		transforms[i * 12 + 3] = x
		transforms[i * 12 + 4] = 0.0
		transforms[i * 12 + 5] = 1.0
		transforms[i * 12 + 6] = 0.0
		transforms[i * 12 + 7] = y
		transforms[i * 12 + 8] = 0.0
		transforms[i * 12 + 9] = 0.0
		transforms[i * 12 + 10] = 1.0
		transforms[i * 12 + 11] = z
	mm.buffer = transforms
