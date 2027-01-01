shader_type spatial;
render_mode cull_disabled, specular_disabled, skip_vertex_transform;

// Plants, rocks and dead wood: seated on the live terrain, and gone from cleared ground
// (roads, rivers, bulldozed) by being sunk far below it.
#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#include "plant_ground.gdshaderinc"
#define TREE_GROUND_HEIGHT(p) plant_ground(p, INSTANCE_CUSTOM.w, MODEL_MATRIX)
#define TREE_SHRINKS
#include "res://assets/vegetation/materials/tree_mesh.gdshaderinc"
