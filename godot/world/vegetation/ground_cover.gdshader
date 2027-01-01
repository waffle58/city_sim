shader_type spatial;
render_mode cull_disabled, specular_disabled, skip_vertex_transform;

// Plants, rocks and dead wood: seated on the live terrain, and gone from cleared ground
// (roads, rivers, bulldozed) by being sunk far below it.
#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#define TREE_GROUND_HEIGHT(p) (terrain_height(p) - step(0.25, terrain_control(p).a) * 5000.0)
#define TREE_SHRINKS
#include "res://assets/vegetation/materials/tree_mesh.gdshaderinc"
