shader_type spatial;
render_mode cull_disabled, unshaded, skip_vertex_transform;

// Casts the shadows of plants, rocks and dead wood. Seated and cleared as in ground_cover.gdshader.
#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#define TREE_GROUND_HEIGHT(p) (terrain_height(p) - step(0.25, terrain_control(p).a) * 5000.0)
#define TREE_SHADOW
#include "res://assets/vegetation/materials/tree_mesh.gdshaderinc"
