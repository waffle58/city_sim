shader_type spatial;
// Rivers and streams. UV = (across 0..1, metres downstream),
// COLOR = (speed / 4, depth / 8, bank fade, width / 64), TANGENT = flow.
render_mode blend_premul_alpha, depth_draw_never, cull_disabled, diffuse_lambert, specular_schlick_ggx;

#include "water_common.gdshaderinc"

const float CYCLE = 5.0;

varying vec3 world_position;
varying vec3 flow_direction;

void vertex() {
	world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	flow_direction = (MODEL_MATRIX * vec4(TANGENT, 0.0)).xyz;
}

void fragment() {
	// Slower at the banks, as in crates/sim/src/flow.rs.
	float off = abs(UV.x * 2.0 - 1.0);
	float speed = COLOR.r * 4.0 * (1.0 - 0.7 * off * off);
	float width = COLOR.a * 64.0;
	float bank = COLOR.b;
	float away = length(VERTEX);
	vec3 flow = normalize(flow_direction);
	vec2 along = normalize(flow.xz + vec2(1e-5, 0.0));
	vec2 side = vec2(-along.y, along.x);
	float drawn = max(world_position.y - terrain_height(world_position.xz), 0.0);
	// Far ground is too coarse to hold the river bed.
	float depth = mix(drawn, COLOR.g * 8.0 * bank, smoothstep(400.0, 1200.0, away));

	// The pattern drifts for one cycle, then starts again under cover of its twin,
	// so changes of speed along the river never stretch it.
	vec2 at = vec2((UV.x - 0.5) * width, UV.y);
	float first = fract(TIME / CYCLE);
	float second = fract(TIME / CYCLE + 0.5);
	float blend = abs(first * 2.0 - 1.0);
	float drift = speed * CYCLE;
	vec2 at_first = at - vec2(0.0, (first - 0.5) * drift);
	vec2 at_second = at - vec2(3.7, (second - 0.5) * drift + 5.3);
	// Stretched along the current.
	vec2 stretch = vec2(1.0, 0.55);
	float near_blend;
	vec4 near_shift = stochastic_shift(world_position.xz, 230.0, near_blend);
	vec2 near_slope = mix(
		wave_slope(at_first * stretch, 1.0, RIPPLE_TILE, vec2(0.6, 0.8), vec2(0.0), near_shift, near_blend),
		wave_slope(at_second * stretch, 1.0, RIPPLE_TILE, vec2(0.6, 0.8), vec2(0.0), near_shift, near_blend), blend);
	vec2 wide_slope = mix(
		wave_slope(at_first * stretch, 0.0, 30.0, vec2(0.8, 0.6), vec2(0.0), near_shift, near_blend),
		wave_slope(at_second * stretch, 0.0, 30.0, vec2(0.8, 0.6), vec2(0.0), near_shift, near_blend), blend);
	// A steep bed or a fast shallow current breaks the surface.
	float fall = smoothstep(0.006, 0.05, -flow.y);
	float rough_water = clamp(smoothstep(0.8, 2.4, speed) * (1.0 - smoothstep(0.3, 1.6, depth)) + fall, 0.0, 1.0);
	vec2 local = (near_slope * (1.0 - smoothstep(60.0, 350.0, away)) + wide_slope * 0.7) * mix(0.22, 0.9, rough_water);
	vec2 slope = side * local.x + along * local.y;
	vec3 normal = normalize(vec3(slope.x, 1.0, slope.y));
	vec3 to_eye = normalize(CAMERA_POSITION_WORLD - world_position);

	float lace = mix(foam_picture(at_first * stretch / 7.0, near_shift, near_blend).r,
		foam_picture(at_second * stretch / 7.0, near_shift, near_blend).r, blend);
	float foam = rough_water * smoothstep(0.5 - 0.4 * rough_water, 0.8, lace) * 0.85;

	float presence = smoothstep(0.0, 0.1, depth) * smoothstep(0.0, 0.25, bank);
	foam *= presence;
	float opacity = 1.0 - exp(-depth * murk);
	float facing = clamp(dot(normal, to_eye), 0.0, 1.0);
	float mirror = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
	float cover = 1.0 - (1.0 - opacity) * (1.0 - mirror);

	ALBEDO = water_body(depth) * (1.0 - foam) * opacity * presence + FOAM_COLOR * foam;
	ALPHA = max(cover * presence, foam);
	ROUGHNESS = mix(mix(0.07, 0.25, smoothstep(50.0, 2000.0, away)), 0.85, foam);
	SPECULAR = 0.35 * presence;
	NORMAL = normalize((VIEW_MATRIX * vec4(normal, 0.0)).xyz);
}
