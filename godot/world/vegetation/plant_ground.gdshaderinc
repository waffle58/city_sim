// Seat of plants, rocks and dead wood. Include after terrain_clipmap.gdshaderinc, in vertex() only.

// Anything that would reach over cleared ground (roads, rivers, bulldozed) is sunk far below it.
// `reach`: metres from its middle to its ends.
float plant_ground(vec2 at, float reach, mat4 model) {
	float cleared = terrain_control(at).a;
	if (reach > 0.7) {
		vec2 along = normalize(model[0].xz + vec2(1.0e-5, 0.0)) * reach;
		vec2 across = vec2(-along.y, along.x);
		cleared = max(cleared, max(terrain_control(at + along).a, terrain_control(at - along).a));
		cleared = max(cleared, max(terrain_control(at + across).a, terrain_control(at - across).a));
		if (reach > 2.5) {
			cleared = max(cleared, max(terrain_control(at + along * 0.5).a, terrain_control(at - along * 0.5).a));
			cleared = max(cleared, max(terrain_control(at + across * 0.5).a, terrain_control(at - across * 0.5).a));
		}
	}
	return terrain_height(at) - step(0.25, cleared) * 5000.0;
}
