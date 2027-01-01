shader_type spatial;
render_mode cull_disabled, unshaded, skip_vertex_transform;

// Casts the shadows of near trees.
#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#define TREE_GROUND_HEIGHT(p) terrain_height(p)
#define TREE_SHADOW
#define TREE_SUN_GAPS
#include "res://assets/vegetation/materials/tree_mesh.gdshaderinc"
