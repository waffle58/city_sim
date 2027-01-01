// Shared by every vegetation tier so they match in colour, light and cross-fade.

uniform float fade_in_start = -2.0;
uniform float fade_in_end = -1.0;
uniform float fade_out_start = 1.0e9;
uniform float fade_out_end = 1.1e9;

// x: share of pixels still shown by the fade-out, y: share already shown by the fade-in.
vec2 tier_fade(vec3 origin, vec3 camera) {
	float d = distance(origin, camera);
	return vec2(
		1.0 - clamp((d - fade_out_start) / (fade_out_end - fade_out_start), 0.0, 1.0),
		clamp((d - fade_in_start) / (fade_in_end - fade_in_start), 0.0, 1.0));
}

// Shadow casters change tier whole, each tree at its own distance inside the same band.
vec2 shadow_tier(vec3 origin, vec3 camera) {
	float pick = fract(sin(dot(origin.xz, vec2(12.9898, 78.233))) * 43758.5453);
	vec2 fade = tier_fade(origin, camera);
	return vec2(step(pick, fade.x - 1.0e-4), step(1.0 - pick, fade.y + 1.0e-4));
}

// The tier fading out and the tier fading in keep complementary pixels, so a cross-fade has no holes.
bool tier_hidden(vec2 fade, vec2 pixel) {
	float dither = fract(52.9829189 * fract(dot(floor(pixel), vec2(0.06711056, 0.00583715))));
	return dither >= fade.x || dither < 1.0 - fade.y;
}

// tint 0..1: individual colour variation from cool and dark to warm and light.
vec3 tree_tint(vec3 albedo, float tint) {
	float t = tint - 0.5;
	return albedo * (1.0 + t * vec3(0.42, 0.24, -0.04));
}

// What the scans' greens are multiplied by, per kind: 0 spruce, 1 hemlock, 2 Douglas-fir, 3 alder, 4 young conifer.
// Needles are darker and cooler than broad leaves, so the kinds tell apart by colour alone, at any distance.
// `stand` 0..1 drifts over hundreds of metres. Hemlocks of a warm tint stand in for redcedar.
const vec3 TONES[5] = {
	vec3(0.56, 0.69, 0.84), vec3(0.64, 0.74, 0.72), vec3(0.50, 0.59, 0.60), vec3(1.04, 1.06, 0.84), vec3(0.72, 0.82, 0.76)};
const vec3 CEDAR = vec3(0.72, 0.76, 0.54);

bool is_cedar(int kind, float tint) {
	return kind == 1 && tint > 0.7;
}

vec3 species_tone(int kind, float tint, float stand) {
	vec3 tone = is_cedar(kind, tint) ? CEDAR : TONES[kind];
	return tone * mix(vec3(0.84, 0.90, 1.04), vec3(1.16, 1.10, 0.92), stand);
}

// Crown occlusion is part of the albedo so meshes, impostors and canopy share it.
float crown_shade(float ao) {
	return mix(0.3, 1.0, ao);
}

// Wrapped diffuse plus light leaking through needles when looking towards the sun.
// Multiply by ATTENUATION * LIGHT_COLOR / PI and add to DIFFUSE_LIGHT.
// `needle` 1: dense needles let little light through.
vec3 needle_diffuse(vec3 normal, vec3 light, vec3 view, float foliage, float needle) {
	float facing = dot(normal, light);
	float wrapped = clamp((facing + 0.3) / 1.3, 0.0, 1.0);
	float through = clamp(-dot(light, view), 0.0, 1.0);
	through *= through * (1.0 - wrapped * 0.5);
	return mix(vec3(max(facing, 0.0)), vec3(wrapped) + through * mix(vec3(0.42, 0.48, 0.16), vec3(0.16, 0.19, 0.09), needle), foliage);
}

vec3 foliage_diffuse(vec3 normal, vec3 light, vec3 view, float foliage) {
	return needle_diffuse(normal, light, view, foliage, 0.0);
}
