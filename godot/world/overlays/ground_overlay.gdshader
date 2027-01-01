shader_type spatial;
// Paints building aids with no geometry of their own, on one full-screen quad.
// Grid, brush and angle guide hug whatever the depth buffer holds. Height and
// slope views follow the terrain heightmap alone, so plants never bend them.
render_mode unshaded, depth_test_disabled, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;

#include "res://world/terrain/terrain_clipmap.gdshaderinc"

uniform sampler2D depth_texture : hint_depth_texture, repeat_disable, filter_nearest;
uniform float base_height = 500.0;

group_uniforms contours;
uniform float contour_strength : hint_range(0.0, 1.0) = 0.0;
uniform float contour_step = 5.0;
uniform vec3 contour_color : source_color = vec3(1.0, 0.95, 0.82);

group_uniforms topography;
uniform float topography_strength : hint_range(0.0, 1.0) = 0.0;
uniform float topography_lines : hint_range(0.0, 1.0) = 0.0;

group_uniforms slope;
uniform float slope_strength : hint_range(0.0, 1.0) = 0.0;
// Degrees: easy building below x, difficult above y, impossible above z.
uniform vec3 slope_limits = vec3(6.0, 14.0, 26.0);

group_uniforms grid;
uniform float grid_strength : hint_range(0.0, 1.0) = 0.0;
uniform float grid_cell = 8.0;
uniform vec2 grid_origin = vec2(0.0);
uniform float grid_angle = 0.0;
uniform float grid_radius = 160.0;

group_uniforms cursor;
uniform vec3 cursor_position = vec3(0.0);
uniform vec3 accent_color : source_color = vec3(0.35, 0.78, 1.0);
uniform float brush_radius = 0.0;
// Fraction of the radius at full strength.
uniform float brush_core : hint_range(0.0, 1.0) = 0.35;

group_uniforms protractor;
uniform float protractor_radius = 0.0;
uniform vec3 protractor_center = vec3(0.0);
// Radians, atan(z, x).
uniform float protractor_from = 0.0;
uniform float protractor_to = 0.0;

void vertex() {
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
}

// Coverage of a line `width_px` wide where `value` crosses a multiple of `step`.
float lines(float value, float step_size, float width_px) {
	float v = value / step_size;
	float pixel = max(fwidth(v), 1e-5);
	float d = abs(fract(v - 0.5) - 0.5) / pixel;
	// Fade out before neighbouring lines merge into a solid tone.
	return clamp(width_px * 0.5 + 0.5 - d, 0.0, 1.0) * (1.0 - smoothstep(0.12, 0.35, pixel));
}

float ring(float d, float radius, float width_px) {
	// At silhouettes depth jumps and fwidth() explodes; the cap keeps rings off ridge lines.
	float pixel = clamp(fwidth(d), 1e-4, max(radius * 0.04, 1e-3));
	return clamp(width_px * 0.5 + 0.5 - abs(d - radius) / pixel, 0.0, 1.0);
}

vec4 over(vec4 below, vec3 color, float alpha) {
	float a = alpha + below.a * (1.0 - alpha);
	return vec4(a > 0.0 ? (color * alpha + below.rgb * below.a * (1.0 - alpha)) / a : color, a);
}

// Where the view ray meets the heightmap, searching on from `start`, the
// nearest surface drawn (never behind the ground). w is 0 if it finds none.
vec4 ground_hit(vec3 eye, vec3 direction, float start) {
	float before = start * 0.995;
	float t = before;
	for (int i = 0; i < 40; i++) {
		vec3 p = eye + direction * t;
		float gap = p.y - terrain_height(p.xz);
		if (gap <= 0.0) {
			for (int j = 0; j < 10; j++) {
				float middle = (before + t) * 0.5;
				vec3 q = eye + direction * middle;
				if (q.y > terrain_height(q.xz)) {
					before = middle;
				} else {
					t = middle;
				}
			}
			return vec4(eye + direction * t, 1.0);
		}
		before = t;
		t += max(gap * 0.6, t * 0.002);
	}
	return vec4(eye + direction * t, 0.0);
}

void fragment() {
	float depth = textureLod(depth_texture, SCREEN_UV, 0.0).r;
	vec4 view = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, depth, 1.0);
	view.xyz /= view.w;
	// Relative to the camera first: world-scale floats are too coarse to differentiate.
	vec3 relative = mat3(INV_VIEW_MATRIX) * view.xyz;
	vec3 world = relative + CAMERA_POSITION_WORLD;
	vec4 ground = vec4(world, 0.0);
	if (max(slope_strength, max(contour_strength, topography_strength)) > 0.0) {
		float range = length(relative);
		ground = ground_hit(CAMERA_POSITION_WORLD, relative / range, range);
	}
	// fwidth() must run on every pixel, so the sky is dropped only after the lines.
	float steepness = degrees(acos(clamp(terrain_normal(ground.xz).y, 0.0, 1.0)));

	vec4 result = vec4(0.0);

	vec3 easy = vec3(0.16, 0.62, 0.34);
	vec3 careful = vec3(0.93, 0.74, 0.20);
	vec3 never = vec3(0.80, 0.18, 0.16);
	vec3 slope_color = mix(easy, careful, smoothstep(slope_limits.x, slope_limits.y, steepness));
	slope_color = mix(slope_color, never, smoothstep(slope_limits.y, slope_limits.z, steepness));
	result = over(result, slope_color, 0.55 * slope_strength * ground.w);

	float height = ground.y - base_height;
	vec3 tint = mix(vec3(0.02, 0.22, 0.06), vec3(0.64, 0.48, 0.12), smoothstep(0.0, 150.0, height));
	tint = mix(tint, vec3(0.26, 0.09, 0.04), smoothstep(150.0, 400.0, height));
	tint = mix(tint, vec3(0.90), smoothstep(400.0, 800.0, height));
	result = over(result, tint, 0.65 * topography_strength * step(-0.1, height) * ground.w);
	float minor = lines(height, contour_step, 1.2) * 0.45;
	float major = lines(height, contour_step * 5.0, 2.2) * 0.9;
	// Flat ground lying on a contour level would fill with stripes.
	vec3 normal = terrain_normal(ground.xz);
	float sloped = smoothstep(0.001, 0.004, length(normal.xz));
	result = over(result, contour_color, max(minor, major) * sloped * max(contour_strength, topography_lines) * ground.w);

	vec2 offset = world.xz - grid_origin;
	float c = cos(grid_angle);
	float s = sin(grid_angle);
	vec2 local = vec2(c * offset.x + s * offset.y, -s * offset.x + c * offset.y);
	float fine = max(lines(local.x, grid_cell, 1.0), lines(local.y, grid_cell, 1.0)) * 0.35;
	float coarse = max(lines(local.x, grid_cell * 5.0, 1.6), lines(local.y, grid_cell * 5.0, 1.6)) * 0.7;
	float cursor_distance = distance(world.xz, cursor_position.xz);
	float reach = 1.0 - smoothstep(grid_radius * 0.5, grid_radius, cursor_distance);
	result = over(result, vec3(1.0), max(fine, coarse) * reach * grid_strength);

	float edge = ring(cursor_distance, brush_radius, 2.5);
	float core = ring(cursor_distance, brush_radius * brush_core, 1.2) * 0.5;
	float fill = (1.0 - smoothstep(brush_radius * brush_core, brush_radius, cursor_distance)) * 0.20;
	result = over(result, accent_color, max(max(edge, core), fill) * step(0.01, brush_radius));

	vec2 arm = world.xz - protractor_center.xz;
	float arm_distance = length(arm);
	float sweep = protractor_to - protractor_from;
	sweep = atan(sin(sweep), cos(sweep));
	float turn = atan(arm.y, arm.x) - protractor_from;
	turn = atan(sin(turn), cos(turn)) * (sweep < 0.0 ? -1.0 : 1.0);
	float inside = step(0.0, turn) * step(turn, abs(sweep)) * step(arm_distance, protractor_radius);
	float dial = ring(arm_distance, protractor_radius, 2.0) * 0.8;
	float since_tick = abs(fract(turn / radians(15.0) - 0.5) - 0.5) * radians(15.0) * arm_distance;
	float tick = clamp(1.0 - since_tick / max(fwidth(arm_distance), 1e-4), 0.0, 1.0)
		* step(protractor_radius * 0.9, arm_distance) * step(arm_distance, protractor_radius);
	result = over(result, accent_color, max(max(dial, tick * 0.8), inside * 0.28) * step(0.01, protractor_radius));

	if (depth <= 0.0) {
		discard;
	}
	ALBEDO = result.rgb;
	ALPHA = result.a;
}
