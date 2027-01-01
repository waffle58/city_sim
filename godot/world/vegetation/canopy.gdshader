shader_type spatial;
render_mode world_vertex_coords, specular_disabled;

// Tier 3, out to the horizon: the forest as a skin over the terrain, raised to crown height and
// coloured from the same trees as the other tiers. It uses the terrain's grid, so it is as fine as the
// ground there. Where no trees stand, and in front of the impostors' range, it stays below the ground.
#include "res://world/terrain/terrain_grid.gdshaderinc"
#include "res://world/terrain/terrain_cover.gdshaderinc"
#include "res://world/sky/weather.gdshaderinc"
#include "res://assets/vegetation/materials/canopy.gdshaderinc"

// The skin rises between these distances, hidden among the last impostors.
uniform vec2 rise = vec2(2100.0, 2500.0);
// As in terrain.gdshader.
uniform sampler2D color_far : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2D cover_mask : filter_linear_mipmap, repeat_disable;
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
uniform vec3 color_far_area;
uniform vec3 cover_mask_area;

// Metres in one step of the mask's stand height, times 255.
const float STAND_M = 63.75;
const float HIDDEN_M = -12.0;

varying highp vec3 world;
varying float v_young;
varying float v_light;
varying float v_open; // set per pixel: share of sunlight let through

void vertex() {
	float quad = MODEL_MATRIX[0][0];
	vec3 ground = terrain_vertex(VERTEX.xz, UV, quad);
	vec2 at = ground.xz;
	float there = smoothstep(rise.x, rise.y, distance(ground, MAIN_CAM_INV_VIEW_MATRIX[3].xyz));
	float lift = HIDDEN_M;
	if (there > 0.0) {
		float texel = 1.0 / (cover_mask_area.z * float(textureSize(cover_mask, 0).x));
		vec2 mask = textureLod(cover_mask, (at - cover_mask_area.xy) * cover_mask_area.z, log2(max(quad / texel, 1.0))).rg;
		float rough_edge = textureLod(noise_map, at / 311.0, 0.0).r + textureLod(noise_map, at / 83.0, 0.0).r - 1.0;
		float trees = cover_trees(mask.r, rough_edge) * (1.0 - step(0.35, terrain_control(at).a));
		float stand = mask.g * STAND_M;
		v_young = 1.0 - smoothstep(13.0, 20.0, stand);
		// Uneven crowns keep the skyline ragged.
		float crowns = textureLod(canopy_albedo, vec3(at / 256.0, 0.0), 4.0).a;
		lift = mix(HIDDEN_M, stand * (0.5 + 0.5 * crowns), smoothstep(0.1, 0.7, trees) * there);
	}
	v_light = cloud_light(at);
	VERTEX = ground + vec3(0.0, lift, 0.0);
	world = VERTEX;
	NORMAL = vec3(0.0, 1.0, 0.0);
}

void fragment() {
	vec2 at = world.xz;
	// The grid is too coarse for rivers, roads and ragged clearings; they are cut out here.
	vec4 control = terrain_control(at);
	float cover = texture(cover_mask, (at - cover_mask_area.xy) * cover_mask_area.z).r;
	float ragged = texture(noise_map, at / 83.0).r + texture(noise_map, at / 311.0).r - 1.0;
	if (max(max(control.a, control.g), max(control.r, control.b)) > 0.3 || cover_trees(cover, ragged) < 0.45) {
		discard;
	}
	float pick = smoothstep(0.42, 0.58, texture(noise_map, at / 1730.0).r);
	Canopy c = canopy_sample(at, v_young > 0.5 ? 2.0 : (pick > 0.75 ? 1.0 : 0.0));
	vec3 picture = texture(color_far, (at - color_far_area.xy) * color_far_area.z).rgb;
	float bright = dot(picture, vec3(0.3, 0.6, 0.1)) / 0.045;
	// As species_tone() does for single trees.
	float stand = smoothstep(0.35, 0.65, texture(cloud_noise, at / 4200.0).r);
	c.albedo *= mix(vec3(0.84, 0.90, 1.04), vec3(1.16, 1.10, 0.92), stand);
	ALBEDO = c.albedo * 1.2 * clamp(mix(1.0, bright, 0.6), 0.7, 1.5) * v_light;
	vec3 slope = terrain_normal(at);
	NORMAL = normalize(mat3(VIEW_MATRIX) * vec3(slope.x + c.normal.x, slope.y * c.normal.y, slope.z + c.normal.z));
	v_open = c.open;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	float open = smoothstep(0.34, 1.0, v_open * 0.85 + dot(NORMAL, LIGHT) * 0.3);
	DIFFUSE_LIGHT += needle_diffuse(NORMAL, LIGHT, VIEW, 1.0, 0.8) * open * ATTENUATION * LIGHT_COLOR / PI;
}
