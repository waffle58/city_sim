shader_type spatial;
render_mode cull_disabled, specular_disabled, skip_vertex_transform;

// Tiers 0 and 1, seated on the live terrain.
#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#define TREE_GROUND_HEIGHT(p) terrain_height(p)
#define TREE_STANDS
#include "res://assets/vegetation/materials/tree_mesh.gdshaderinc"
