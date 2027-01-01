shader_type spatial;
render_mode cull_disabled, unshaded, skip_vertex_transform;

// Casts the shadows of plants, rocks and dead wood. Seated and cleared as in ground_cover.gdshader.
#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#include "plant_ground.gdshaderinc"
#define TREE_GROUND_HEIGHT(p) plant_ground(p, INSTANCE_CUSTOM.w, MODEL_MATRIX)
#define TREE_SHADOW
#include "res://assets/vegetation/materials/tree_mesh.gdshaderinc"
