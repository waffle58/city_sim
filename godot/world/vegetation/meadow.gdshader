shader_type spatial;
render_mode cull_disabled, specular_disabled, skip_vertex_transform;

// Grass and flowers around the camera. A patch is a fixed mesh of tufts; where each tuft stands, its
// kind, size and colour follow from its place in the world and the ground the terrain draws there,
// so edits of the land need no work on the CPU.
// VERTEX: corner of a card, x and z in widths, y 0..1 up. UV: the card. UV2: the tuft's place in the patch, 0..1.
#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#include "res://world/terrain/terrain_cover.gdshaderinc"
#include "res://assets/vegetation/materials/foliage_common.gdshaderinc"
#include "res://world/sky/weather.gdshaderinc"

uniform sampler2DArray cards : source_color, filter_linear_mipmap, repeat_disable;
uniform float patch_size = 4.0;
// Tufts thin out between these distances.
uniform vec2 thin = vec2(14.0, 26.0);

// As in terrain.gdshader.
uniform vec4 layers[12];
uniform sampler2D color_near : source_color, filter_linear, repeat_disable;
uniform sampler2D cover_mask : filter_linear, repeat_disable;
uniform sampler2D noise_map : filter_linear, repeat_enable;
uniform vec3 color_near_area;
uniform vec3 cover_mask_area;
uniform float sea_level = -10000.0;

// Grass cards: turf, meadow, tall with seed heads, straw. Width and height in metres.
const vec2 GRASS_SIZE[4] = {vec2(0.55, 0.17), vec2(0.60, 0.36), vec2(0.62, 0.74), vec2(0.62, 0.58)};
// Flower cards: dandelion, dandelion clock, oxeye daisy, buttercup, foxglove, fireweed, pearly everlasting, seashore lupine.
const vec2 FLOWER_SIZE[8] = {vec2(0.24, 0.26), vec2(0.24, 0.32), vec2(0.30, 0.52), vec2(0.28, 0.32),
	vec2(0.50, 1.25), vec2(0.55, 1.30), vec2(0.42, 0.70), vec2(0.36, 0.42)};

varying vec3 v_card;
varying flat vec3 v_tint; // negative for flowers, which keep their colours
varying float v_up;
varying flat float v_light;

float noise(vec2 at) {
	return textureLod(noise_map, at, 0.0).r;
}

vec4 hash4(vec2 p) {
	vec4 q = fract(vec4(p.xyxy) * vec4(0.1031, 0.1030, 0.0973, 0.1099));
	q += dot(q, q.wzxy + 33.33);
	return fract((q.xxyz + q.yzzw) * q.zywx);
}

void vertex() {
	vec2 at = MODEL_MATRIX[3].xz + UV2 * patch_size;
	vec4 random = hash4(floor(mod(at, 4096.0) * 16.0));
	vec4 other = hash4(floor(mod(at, 4096.0) * 16.0) + 71.0);
	vec3 eye = MAIN_CAM_INV_VIEW_MATRIX[3].xyz;
	float limit = mix(thin.x, thin.y, random.x);
	float grown = clamp((limit - distance(at, eye.xz)) / (limit * 0.15), 0.0, 1.0);
	float ground = terrain_height(at);
	grown *= step(distance(vec3(at.x, ground, at.y), eye), thin.y);
	float amount = 0.0;
	float medium;
	float small;
	float above = ground - sea_level;
	int layer = COASTAL_GRASS;
	float trees = 0.0;
	float worn = 0.0;
	vec3 picture;
	if (grown > 0.0) {
		medium = noise(mat2(vec2(0.454, 0.891), vec2(-0.891, 0.454)) * at / 311.0);
		small = noise(at / 83.0);
		float rough_edge = medium + small - 1.0;
		vec4 mask = textureLod(cover_mask, (at - cover_mask_area.xy) * cover_mask_area.z, 0.0);
		vec4 control = terrain_control(at);
		picture = textureLod(color_near, (at - color_near_area.xy) * color_near_area.z, 0.0).rgb;
		layer = cover_open(cover_green(picture), rough_edge, above);
		trees = cover_trees(mask.r, rough_edge);
		float open = layer == SLASH ? 0.22 + 0.5 * smoothstep(0.5, 0.62, small) : 1.0;
		float stage = cover_floor(mask.r, medium, small);
		float under = 0.05 * smoothstep(1.6, 2.0, stage) + 0.6 * smoothstep(2.3, 3.0, stage);
		amount = mix(open, under, trees);
		worn = max(control.r, control.b);
		// Dune grass holds the top of the beach, thinner towards the sea.
		float sand = max(smoothstep(0.2, 0.6, mask.a + rough_edge * 0.3), 1.0 - smoothstep(2.5, 5.0, above + rough_edge * 2.5));
		amount = mix(amount, 0.35 * smoothstep(2.0, 4.5, above) * smoothstep(0.45, 0.6, small), sand);
		amount *= 1.0 - smoothstep(0.3, 0.7, worn);
		amount *= 1.0 - smoothstep(0.1, 0.5, control.g);
		// Last, so that nothing above brings grass back onto a road.
		amount *= 1.0 - step(0.2, control.a);
		layer = sand > 0.5 ? DRY_GRASS : layer;
		vec3 slope = terrain_normal(at);
		amount *= smoothstep(0.66, 0.78, slope.y) * (1.0 - smoothstep(0.3, 0.6, mask.b));
		NORMAL = mat3(VIEW_MATRIX) * slope;
	}
	if (random.y >= amount) {
		POSITION = vec4(0.0, 0.0, -10.0, 1.0);
	} else {
		// Swathes a few dozen metres wide, with ragged edges.
		float swathe = noise(at.yx / 47.0 + 0.37) + (random.z - 0.5) * 0.16;
		int kind = swathe < 0.46 ? 0 : (swathe < 0.56 ? 1 : 2);
		float dry = noise(at / 131.0 + 0.71) + (other.x - 0.5) * 0.25;
		if (trees > 0.5) {
			kind = min(kind, 1);
		} else if (layer == SLASH ? dry > 0.42 : (layer == DRY_GRASS && dry > 0.54)) {
			kind = 3;
		}
		vec2 size = GRASS_SIZE[kind];
		v_card = vec3((vec2(float(kind & 1), float(kind >> 1)) + UV) * 0.5, 0.0);

		// Flowers gather in patches of one or two kinds.
		float patch = smoothstep(0.50, 0.62, noise(at / 29.0 + 0.13));
		float worn_edge = smoothstep(0.02, 0.12, worn);
		float share = layer == SLASH ? 0.16 * patch : 0.10 * patch + 0.006;
		share = max(share, 0.10 * worn_edge) * (1.0 - trees);
		bool flower = other.y < share;
		if (flower) {
			float choice = noise(at.yx / 61.0 + 0.53) + (other.z - 0.5) * 0.12;
			int bloom;
			if (worn_edge > other.w) {
				bloom = random.z < 0.7 ? 0 : (random.z < 0.82 ? 1 : 2);
			} else if (layer == SLASH) {
				bloom = choice < 0.47 ? 4 : (choice < 0.55 ? 5 : 6);
			} else if (layer == COASTAL_GRASS && above < 25.0 && choice > 0.52) {
				bloom = 7;
			} else {
				bloom = choice < 0.46 ? 3 : (choice < 0.54 ? (random.z < 0.85 ? 0 : 1) : 2);
			}
			size = FLOWER_SIZE[bloom];
			v_card = vec3((vec2(float(bloom & 3), float(bloom >> 2)) + UV) * vec2(0.25, 0.5), 1.0);
		}
		size *= mix(0.7, 1.3, random.w) * (0.75 + 0.5 * medium);
		// Sparse distant tufts are wider, so the cover looks as full.
		size.x *= 1.0 + 0.5 * smoothstep(12.0, 50.0, distance(at, eye.xz)) * (flower ? 0.3 : 1.0);

		float turn = other.w * TAU;
		vec2 flat_offset = mat2(vec2(cos(turn), sin(turn)), vec2(-sin(turn), cos(turn))) * VERTEX.xz * size.x;
		// Blades bow with each passing gust and tremble a little across it.
		float gust = wind_gust(at);
		float bow = gust * (0.55 + 0.06 * sin(TIME * 2.1 + random.z * TAU)) * (flower ? 0.6 : 1.0) * VERTEX.y;
		vec2 sway = (wind.xy * bow + vec2(-wind.y, wind.x) * sin(TIME * 1.7 + random.w * TAU) * 0.05 * gust * VERTEX.y) * size.y;
		vec3 world = vec3(at.x, ground - 0.02, at.y) + vec3(flat_offset.x + sway.x, VERTEX.y * size.y * grown * (1.0 - 0.45 * bow * bow), flat_offset.y + sway.y);
		VERTEX = (VIEW_MATRIX * vec4(world, 1.0)).xyz;
		POSITION = PROJECTION_MATRIX * vec4(VERTEX, 1.0);
		v_up = 1.0 - UV.y;

		// The ground's own colour there, leaning to green or straw tuft by tuft.
		vec3 mean = layers[trees > 0.5 ? COASTAL_GRASS : layer].rgb;
		mean *= mix(vec3(1.0), clamp(picture / mean, vec3(0.25), vec3(3.0)), trees > 0.5 ? 0.2 : 0.55);
		const vec3 GREEN = vec3(0.075, 0.125, 0.026);
		const vec3 YELLOWISH = vec3(0.165, 0.165, 0.045);
		const vec3 STRAW = vec3(0.24, 0.185, 0.085);
		vec3 own = kind == 3 ? STRAW : mix(GREEN, YELLOWISH, clamp((dry - 0.36) * 3.0 + (random.z - 0.5) * 0.5, 0.0, 1.0));
		v_tint = flower ? vec3(-1.0) : mix(mean, own, 0.6) * mix(0.85, 1.2, other.z);
		// Bowed blades show their paler sides, so a gust runs over a field as a wave of light.
		v_light = cloud_light(at) * (flower ? 0.8 : 0.9 + 0.45 * gust);
	}
}

void fragment() {
	vec4 texel = texture(cards, v_card);
	if (texel.a < 0.5) {
		discard;
	}
	// The cards are drawn around a mean of 0.25. Blades darken towards the root.
	vec3 colour = v_tint.r < 0.0 ? texel.rgb : texel.rgb * 4.0 * v_tint;
	ALBEDO = colour * mix(0.55, 1.15, v_up) * v_light;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	DIFFUSE_LIGHT += foliage_diffuse(NORMAL, LIGHT, VIEW, 0.7) * ATTENUATION * LIGHT_COLOR / PI;
}
