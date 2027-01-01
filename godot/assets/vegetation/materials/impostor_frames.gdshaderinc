// Layout of an impostor atlas. Shared by the baker and the impostor shader.
// FRAME_GRID x FRAME_GRID views of the upper hemisphere; frames are centred on mid height.
const float FRAME_GRID = 10.0;
const float FRAME_HALF_HEIGHT = 0.56;
const float FRAME_DEPTH_RANGE = 1.1;

// Grid coordinates 0..FRAME_GRID-1 for a unit direction with y >= 0.
vec2 direction_to_grid(vec3 d) {
	vec2 p = d.xz / (abs(d.x) + abs(d.y) + abs(d.z));
	return clamp(vec2(p.x + p.y, p.x - p.y) * 0.5 + 0.5, 0.0, 1.0) * (FRAME_GRID - 1.0);
}

vec3 frame_direction(vec2 cell) {
	vec2 e = cell / (FRAME_GRID - 1.0) * 2.0 - 1.0;
	vec2 p = vec2(e.x + e.y, e.x - e.y) * 0.5;
	return normalize(vec3(p.x, 1.0 - abs(p.x) - abs(p.y), p.y));
}

void frame_axes(vec3 facing, out vec3 right, out vec3 up) {
	right = normalize(vec3(facing.z, 0.0, -facing.x));
	up = cross(facing, right);
}

// Crown normals point up or outwards, so the upper hemisphere is enough.
vec2 pack_crown_normal(vec3 n) {
	n.y = max(n.y, 0.0);
	vec2 p = n.xz / (abs(n.x) + n.y + abs(n.z));
	return vec2(p.x + p.y, p.x - p.y) * 0.5 + 0.5;
}

vec3 unpack_crown_normal(vec2 stored) {
	vec2 e = stored * 2.0 - 1.0;
	vec2 p = vec2(e.x + e.y, e.x - e.y) * 0.5;
	return vec3(p.x, max(1.0 - abs(p.x) - abs(p.y), 0.0), p.y);
}
