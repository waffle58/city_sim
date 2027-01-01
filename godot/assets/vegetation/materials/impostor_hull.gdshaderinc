// Outline of the tree in each impostor frame, baked by dev/bake/bake_hulls.gd.
// For the cards of VegetationLibrary.impostor_hull_mesh().
uniform sampler2DArray impostor_hulls : filter_nearest, repeat_disable;

// Half width of the tree at a corner of its card, as a share of the frame's.
// corner: UV2 of the card, x = row from 0 at the bottom to 7 at the top, y = 1 for a plain card.
float hull_width(vec2 cell, float layer, vec2 corner) {
	if (corner.y > 0.5) {
		return 1.0;
	}
	int at = int(corner.x + 0.5);
	vec4 four = texelFetch(impostor_hulls, ivec3(int(cell.x + 0.5) * 2 + (at >> 2), int(cell.y + 0.5), int(layer + 0.5)), 0);
	// Godot's shader reader warns about a vector indexed by a variable.
	return dot(four, vec4(equal(ivec4(at & 3), ivec4(0, 1, 2, 3))));
}
