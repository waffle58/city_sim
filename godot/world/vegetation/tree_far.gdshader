shader_type spatial;
render_mode cull_disabled, specular_disabled, skip_vertex_transform;

// Tier 2, seated on the live terrain. One MultiMesh holds every variant of a chunk:
// INSTANCE_CUSTOM.y is the atlas layer instead of the wind phase.
#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#define TREE_GROUND_HEIGHT(p) terrain_height(p)
uniform float half_widths[17];
#define IMPOSTOR_CARD vec2(INSTANCE_CUSTOM.y, half_widths[int(INSTANCE_CUSTOM.y + 0.5)])
#define IMPOSTOR_HULL
#include "res://assets/vegetation/materials/tree_impostor.gdshaderinc"
