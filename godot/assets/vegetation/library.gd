extends RefCounted
## What the vegetation assets are and how to draw them. Everything is static.
##
## Trees are normalised: origin at the ground, height 1. Scale an instance uniformly by its height in metres.
## Tiers 0 and 1 share one material, as do all impostors, so a tier needs one MultiMesh per variant and one material.
## MultiMesh custom data is (tint 0..1, phase 0..1, height in metres, stand age).

const TREE_TABLE := preload("res://assets/vegetation/tree_table.gd")
const SPECIES := TREE_TABLE.SPECIES
const ROOT := "res://assets/vegetation/"

const TREE_MATERIAL := ROOT + "materials/tree_mesh.tres"
## Outline of every impostor frame, from dev/bake/bake_hulls.gd; read by materials/impostor_hull.gdshaderinc.
const IMPOSTOR_HULLS := ROOT + "impostor_hulls.res"
const IMPOSTOR_MATERIAL := ROOT + "materials/tree_impostor.tres"


static func variant_count(species: int) -> int:
	return SPECIES[species]["variants"].size()


## lod 0 or 1.
static func mesh_path(species: int, variant: int, lod: int) -> String:
	return "%smeshes/%s_lod%d.res" % [ROOT, SPECIES[species]["variants"][variant]["name"], lod]


static func tree_mesh(species: int, variant: int, lod: int) -> ArrayMesh:
	return load(mesh_path(species, variant, lod))


## Two-triangle quad carrying the atlas layer and frame width of one variant; draw it with IMPOSTOR_MATERIAL.
static func impostor_mesh(species: int, variant: int) -> ArrayMesh:
	var info: Dictionary = SPECIES[species]["variants"][variant]
	var extra := Vector2(info["impostor_layer"], impostor_half_width(info))
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3(-1, -1, 0), Vector3(1, -1, 0), Vector3(1, 1, 0), Vector3(-1, 1, 0)])
	arrays[Mesh.ARRAY_TEX_UV2] = PackedVector2Array([extra, extra, extra, extra])
	arrays[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 2, 1, 0, 3, 2])
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var r: float = info["bounds_radius"]
	mesh.custom_aabb = AABB(Vector3(-r, 0, -r), Vector3(2 * r, 1, 2 * r))
	return mesh


## Card that follows the outline of the tree (materials/impostor_hull.gdshaderinc) instead of filling the
## frame: eight rows of two corners. VERTEX.xy as in impostor_mesh(), UV2 = (row, 0).
## `plain` gives the two-triangle card for the same shaders, UV2.y = 1.
static func impostor_hull_mesh(plain := false) -> ArrayMesh:
	var last := 1 if plain else 7
	var vertices := PackedVector3Array()
	var rows := PackedVector2Array()
	var indices := PackedInt32Array()
	for row in last + 1:
		var y := row * 2.0 / last - 1.0
		vertices.append_array([Vector3(-1, y, 0), Vector3(1, y, 0)])
		rows.append_array([Vector2(row, int(plain)), Vector2(row, int(plain))])
		if row > 0:
			var at := row * 2
			indices.append_array([at - 2, at + 1, at - 1, at - 2, at, at + 1])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_TEX_UV2] = rows
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## Half width of an impostor frame as a fraction of tree height.
static func impostor_half_width(info: Dictionary) -> float:
	return info["bounds_radius"] * 1.03


## Layers of canopy_albedo.res (rgb colour, a height) and canopy_normal.res (rg normal x and z, b sunlight let through).
## The textures tile every CANOPY_TILE_M metres; height 1 means height_m. Sample them with materials/canopy.gdshaderinc.
const CANOPY: Array[Dictionary] = [
	{"name": "conifer", "height_m": 48.0},
	{"name": "mixed", "height_m": 42.0},
	{"name": "young", "height_m": 11.0},
]
const CANOPY_TILE_M := 256.0
const CANOPY_ALBEDO := ROOT + "canopy_albedo.res"
const CANOPY_NORMAL := ROOT + "canopy_normal.res"


## Grass (layer 0) and flower (layer 1) cards, drawn by world/vegetation/meadow.gd.
const MEADOW_ALBEDO := ROOT + "meadow_albedo.res"

## Undergrowth and props. Meshes are in metres with the origin on the ground; both levels use UNDERGROWTH_MATERIAL.
## Give instances the same custom data as trees, with their height in metres.
const UNDERGROWTH_MATERIAL := ROOT + "materials/undergrowth.tres"
const UNDERGROWTH: Array[Dictionary] = [
	{"name": "sword_fern", "meshes": ["fern_a", "fern_b"], "height_m": 0.55, "radius_m": 0.95, "draw_distance_m": 90.0},
	{"name": "salal", "meshes": ["salal_a", "salal_b"], "height_m": 0.95, "radius_m": 1.1, "draw_distance_m": 110.0},
	{"name": "driftwood", "meshes": ["driftwood"], "height_m": 1.5, "radius_m": 4.0, "draw_distance_m": 350.0},
	{"name": "fallen_log", "meshes": ["log"], "height_m": 0.7, "radius_m": 4.6, "draw_distance_m": 200.0},
	{"name": "mossy_boulder", "meshes": ["boulder_a", "boulder_b", "boulder_c"], "height_m": 1.0, "radius_m": 1.0, "draw_distance_m": 250.0},
	{"name": "stump", "meshes": ["stump"], "height_m": 0.5, "radius_m": 0.8, "draw_distance_m": 120.0},
]


static func undergrowth_path(mesh_name: String, lod: int) -> String:
	return "%sundergrowth/%s_lod%d.res" % [ROOT, mesh_name, lod]
