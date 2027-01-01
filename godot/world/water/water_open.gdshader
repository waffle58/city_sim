shader_type spatial;
// The sea and the lakes: wind waves, swell, and surf where the bed shelves.
// Depth is written so that a lake hides the sea plane below its deep bed.
render_mode blend_premul_alpha, depth_draw_always, cull_disabled, diffuse_lambert, specular_schlick_ggx;

#include "water_common.gdshaderinc"

// Wave steepness, 1 for the open sea.
uniform float wind : hint_range(0.0, 1.5) = 1.0;
// Breaking waves, 0 on lakes.
uniform float surf : hint_range(0.0, 1.0) = 1.0;

// Rivers in and out of a lake: x, z, m3/s (negative for outlets).
uniform vec4 ports[8];
uniform int port_count : hint_range(0, 8) = 0;

const float CYCLE = 6.0;

varying vec3 world_position;

void vertex() {
	world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

// The same sum as lake_current() in crates/sim/src/flow.rs.
vec2 lake_current(vec2 at, float depth) {
	vec2 flow = vec2(0.0);
	for (int i = 0; i < port_count; i++) {
		vec2 from_port = at - ports[i].xy;
		flow += from_port * ports[i].z / (PI * max(depth, 1.0) * max(dot(from_port, from_port), 64.0));
	}
	return flow / max(length(flow), 1.0);
}

// Breakers roll in along lines of equal depth, about 35 m apart on a beach.
// `steep` is 1 under cliffs, where swell bursts against the rock instead.
float surf_foam(vec2 at, float depth, float steep, float lace, float bubbles) {
	float sets = broad_noise(at + TIME * 0.5, 700.0);
	float phase = depth / 0.95 + TIME * 0.11 + sets * 1.6;
	float since = fract(phase);
	// Each breaker has gaps that differ from the next one's.
	float gaps = broad_noise(at + floor(phase) * vec2(137.0, 211.0), 900.0);
	float shoal = 1.0 - smoothstep(1.5, 3.3, depth);
	float front = smoothstep(0.0, 0.04, since) * (1.0 - smoothstep(0.1, 0.3, since));
	float trail = smoothstep(0.0, 0.1, since) * exp(-since * 2.5);
	float strong = smoothstep(0.3, 0.75, gaps + shoal * 0.25);
	float foam = front * strong * shoal * (0.3 + 0.7 * smoothstep(0.1, 0.6, lace + bubbles * 0.5));
	foam = max(foam, trail * (0.3 + 0.7 * strong) * shoal * smoothstep(0.15, 0.6, lace) * 0.7);
	// Swash at the very edge, and the white collar around rock.
	float surge = 0.5 + 0.5 * sin(TIME * 0.55 + sets * 14.0);
	float reach = mix(0.2 + 0.35 * surge, 0.9 + 1.5 * surge, steep);
	float swash = 1.0 - smoothstep(reach * 0.3, reach + 0.3, depth);
	return clamp(max(foam, swash * (0.2 + 0.8 * smoothstep(0.1, 0.65, lace + bubbles * 0.35))), 0.0, 1.0);
}

void fragment() {
	vec2 at = world_position.xz;
	float away = length(VERTEX);
	float depth = max(world_position.y - terrain_height(at), 0.0);

	// Three sizes of wave. What gets too small to draw turns into roughness.
	float calm = mix(0.35, 1.0, smoothstep(0.1, 4.0, depth));
	// Slow gusts keep wide water from looking like one even sheet.
	float gust = broad_noise(at + TIME, 2900.0) * 0.5 + broad_noise(at, 9100.0) * 0.5;
	float breeze = wind * calm * (0.6 + 0.8 * gust);
	float wide_blend;
	vec4 wide_shift = stochastic_shift(at, 1100.0, wide_blend);
	float near_blend;
	vec4 near_shift = stochastic_shift(at, 230.0, near_blend);
	vec2 swell = wave_slope(at, 0.0, WAVE_TILE * 9.0, vec2(0.94, 0.34), vec2(5.6, 4.2) * TIME, wide_shift, wide_blend);
	vec2 waves = wave_slope(at, 0.0, WAVE_TILE, vec2(0.98, -0.2), vec2(1.9, 1.4) * TIME, wide_shift, wide_blend);
	vec2 chop = wave_slope(at, 0.0, WAVE_TILE * 0.43, vec2(0.8, 0.6), vec2(1.1, 0.8) * TIME, wide_shift, wide_blend);
	vec2 ripples = wave_slope(at, 1.0, RIPPLE_TILE, vec2(0.91, 0.41), vec2(0.5, 0.35) * TIME, near_shift, near_blend);
	if (port_count > 0) {
		// Ripples ride the current for one cycle, under cover of a second set.
		vec2 current = lake_current(at, depth) * CYCLE;
		float phase = fract(TIME / CYCLE);
		float other = fract(phase + 0.5);
		vec2 wind_drift = vec2(0.5, 0.35) * TIME;
		ripples = mix(
			wave_slope(at - current * (phase - 0.5), 1.0, RIPPLE_TILE, vec2(0.91, 0.41), wind_drift, near_shift, near_blend),
			wave_slope(at - current * (other - 0.5) + 2.7, 1.0, RIPPLE_TILE, vec2(0.91, 0.41), wind_drift, near_shift, near_blend),
			abs(phase * 2.0 - 1.0));
	}
	vec2 slope = swell * 0.35 * surf + (waves * 0.55 + chop * 0.35) * breeze
		+ ripples * 0.4 * breeze * (1.0 - smoothstep(60.0, 300.0, away));
	vec3 normal = normalize(vec3(slope.x, 1.0, slope.y));
	// Grazing pixels would otherwise look at the back of a wave.
	vec3 to_eye = normalize(CAMERA_POSITION_WORLD - world_position);
	normal = normalize(normal + to_eye * max(0.0, 0.04 - dot(normal, to_eye)) * 1.5);

	float opacity = 1.0 - exp(-depth * murk);
	// Far off a pixel covers both ground and water.
	opacity = mix(opacity, 1.0, smoothstep(6000.0, 20000.0, away));
	vec3 body = water_body(depth);

	float foam = 0.0;
	vec2 lace_at = (at + slope * 1.5) / FOAM_TILE;
	if (surf > 0.0 && depth < 4.0) {
		vec2 near_foam = foam_picture(lace_at + TIME * 0.01, near_shift, near_blend);
		vec2 wide_foam = foam_picture(lace_at * 0.31 - TIME * 0.004, wide_shift, wide_blend);
		vec3 bed = terrain_normal(at);
		float steep = smoothstep(0.06, 0.13, length(bed.xz));
		foam = surf * surf_foam(at, depth, steep, max(near_foam.r, wide_foam.r), near_foam.g);
	}

	// The last centimetres fade out, so the shore has no hard line.
	float presence = smoothstep(0.0, 0.12, depth);
	foam *= presence;
	float facing = clamp(dot(normal, to_eye), 0.0, 1.0);
	float mirror = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
	float cover = 1.0 - (1.0 - opacity) * (1.0 - mirror);

	ALBEDO = body * (1.0 - foam) * opacity * presence + FOAM_COLOR * foam;
	ALPHA = max(cover * presence, foam);
	ROUGHNESS = mix(mix(0.08, 0.2, smoothstep(50.0, 4000.0, away)) + 0.04 * breeze, 0.9, foam);
	SPECULAR = 0.35 * presence;
	NORMAL = normalize((VIEW_MATRIX * vec4(normal, 0.0)).xyz);
}
