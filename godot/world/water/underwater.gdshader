shader_type spatial;
// Drawn over the whole screen while the camera is below a water surface: the
// view fades into the water's colour with distance, brighter towards the surface.
render_mode unshaded, blend_mix, depth_test_disabled, depth_draw_never, cull_disabled, fog_disabled;

uniform sampler2D depth_map : hint_depth_texture, filter_nearest;
uniform float level = 0.0;
// Daylight, 0 at night.
uniform float light = 1.0;

void vertex() {
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
}

void fragment() {
	vec4 view = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, texture(depth_map, SCREEN_UV).r, 1.0);
	view.xyz /= view.w;
	vec3 ray = normalize(mat3(INV_VIEW_MATRIX) * view.xyz);
	float away = length(view.xyz);
	// The water ends at the surface, whatever lies beyond it.
	float up = max(ray.y, 0.0);
	if (up > 0.001) {
		away = min(away, (level - CAMERA_POSITION_WORLD.y) / up);
	}
	float below = max(level - CAMERA_POSITION_WORLD.y, 0.0);
	vec3 colour = mix(vec3(0.015, 0.07, 0.085), vec3(0.11, 0.27, 0.27), smoothstep(-0.4, 0.7, ray.y));
	// Slow shafts of light under the surface.
	float angle = atan(ray.z, ray.x);
	float shafts = sin(angle * 17.0 + TIME * 0.4) * sin(angle * 29.0 - TIME * 0.27);
	colour *= 1.0 + max(shafts, 0.0) * 0.35 * smoothstep(-0.1, 0.5, ray.y);
	ALBEDO = colour * light * mix(0.35, 1.0, exp(-below * 0.06));
	ALPHA = clamp(0.25 + 0.75 * (1.0 - exp(-away * 0.09)), 0.0, 1.0);
}
