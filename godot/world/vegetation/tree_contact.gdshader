shader_type spatial;
// Shade and litter on the ground round a trunk, so that trees do not stand on it like posts.
// Drawn once over the ground: a disc per tree, draped on the terrain.
render_mode blend_mul, unshaded, depth_draw_never, skip_vertex_transform, shadows_disabled, fog_disabled;
#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#include "res://world/sky/weather.gdshaderinc"

uniform vec2 reach = vec2(60.0, 90.0);
// Radius as a share of the tree's width.
const float SHARE = 0.065;
const vec3 SHADE = vec3(0.34, 0.29, 0.25);

varying vec3 v_at; // x, z within the disc, strength
varying vec2 v_world;

void vertex() {
	vec3 origin = MODEL_MATRIX[3].xyz;
	origin.y = terrain_height(origin.xz);
	float strength = 1.0 - smoothstep(reach.x, reach.y, distance(origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz));
	if (strength <= 0.0) {
		POSITION = vec4(0.0, 0.0, -10.0, 1.0);
	} else {
		vec2 at = origin.xz + VERTEX.xz * (length(MODEL_MATRIX[0].xyz) * SHARE + 0.35);
		v_at = vec3(VERTEX.xz, strength);
		v_world = at;
		// A little towards the eye, clear of the coarser ground.
		VERTEX = (VIEW_MATRIX * vec4(at.x, terrain_height(at) + 0.03, at.y, 1.0)).xyz * 0.997;
		POSITION = PROJECTION_MATRIX * vec4(VERTEX, 1.0);
	}
}

void fragment() {
	float ragged = texture(cloud_noise, v_world / 9.0).r - 0.5;
	float near = clamp(1.0 - length(v_at.xy) + ragged * 0.5 * length(v_at.xy), 0.0, 1.0);
	near *= 1.0 - smoothstep(0.85, 1.0, length(v_at.xy));
	ALBEDO = mix(vec3(1.0), SHADE, near * near * (3.0 - 2.0 * near) * v_at.z);
}
