shader_type spatial;
render_mode world_vertex_coords, unshaded;
#include "terrain_grid.gdshaderinc"

void vertex() {
	VERTEX = terrain_vertex(VERTEX.xz, UV, MODEL_MATRIX[0][0]);
}
