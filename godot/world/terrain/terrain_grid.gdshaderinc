// Places the grid mesh: UV holds the vertex's quad numbers. Needs world_vertex_coords.
#include "terrain_clipmap.gdshaderinc"

vec3 terrain_vertex(vec2 world_xz, vec2 quad_index, float quad) {
	// Odd vertices slide onto their even neighbour before the coarser grid begins.
	float morph = clamp(terrain_distance(world_xz) / (quad * 32.0) - 3.0, 0.0, 1.0);
	if (quad < 2.0 * exp2(TERRAIN_TOP_LEVEL)) {
		world_xz -= mod(quad_index, 2.0) * quad * morph;
	}
	return vec3(world_xz.x, terrain_height(world_xz), world_xz.y);
}
