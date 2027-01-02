// The ground, for every shader that has to sit on it. Filled by terrain_renderer.gd.
// Works in vertex() and fragment(); needs nothing but world x, z.
// Level k has 2 m * 2^k texels, stored at their world position modulo 512 texels.
// Distances must match crates/bridge/src/render/nodes.rs.

global uniform highp sampler2DArray terrain_height_map : filter_linear, repeat_enable;
global uniform sampler2DArray terrain_normal_map : filter_linear, repeat_enable;
global uniform sampler2DArray terrain_control_map : filter_linear, repeat_enable;
global uniform sampler2DArray terrain_dry_map : filter_linear, repeat_enable;
// Camera x, z, its height above the ground, and the finest level that is loaded.
global uniform highp vec4 terrain_view;

const float TERRAIN_TOP_LEVEL = 8.0;

// What decides detail: the larger of horizontal distance along an axis and camera height.
float terrain_distance(vec2 world_xz) {
	vec2 away = abs(world_xz - terrain_view.xy);
	return max(max(away.x, away.y), terrain_view.z);
}

// x: level, y: how far it has faded into the next one.
vec2 terrain_level(vec2 world_xz) {
	float d = max(terrain_distance(world_xz) / 128.0, 1.0);
	float level = max(min(floor(log2(d)), TERRAIN_TOP_LEVEL), terrain_view.w);
	float fade = clamp(d * 2.0 * exp2(-level) - 3.0, 0.0, 1.0);
	return vec2(level, level < TERRAIN_TOP_LEVEL ? fade : 0.0);
}

vec3 terrain_uv(vec2 world_xz, float level) {
	return vec3((world_xz * 0.5 * exp2(-level) + 0.5) / 512.0, level);
}

// World y of the drawn ground.
float terrain_height(vec2 world_xz) {
	vec2 level = terrain_level(world_xz);
	float height = textureLod(terrain_height_map, terrain_uv(world_xz, level.x), 0.0).r;
	if (level.y > 0.0) {
		height = mix(height, textureLod(terrain_height_map, terrain_uv(world_xz, level.x + 1.0), 0.0).r, level.y);
	}
	return height;
}

vec3 terrain_normal(vec2 world_xz) {
	vec2 level = terrain_level(world_xz);
	vec2 slope = textureLod(terrain_normal_map, terrain_uv(world_xz, level.x), 0.0).rg;
	if (level.y > 0.0) {
		slope = mix(slope, textureLod(terrain_normal_map, terrain_uv(world_xz, level.x + 1.0), 0.0).rg, level.y);
	}
	return vec3(slope.x, sqrt(max(1.0 - dot(slope, slope), 0.0025)), slope.y);
}

// 1 on ground below sea level that the sea does not reach, 0 in the sea and on high ground.
float terrain_dry(vec2 world_xz) {
	vec2 level = terrain_level(world_xz);
	float dry = textureLod(terrain_dry_map, terrain_uv(world_xz, level.x), 0.0).r;
	if (level.y > 0.0) {
		dry = mix(dry, textureLod(terrain_dry_map, terrain_uv(world_xz, level.x + 1.0), 0.0).r, level.y);
	}
	return smoothstep(0.4, 0.6, dry);
}

// R track, G river bank, B paved shoulder, A cleared.
vec4 terrain_control(vec2 world_xz) {
	vec2 level = terrain_level(world_xz);
	vec4 control = textureLod(terrain_control_map, terrain_uv(world_xz, level.x), 0.0);
	if (level.y > 0.0) {
		control = mix(control, textureLod(terrain_control_map, terrain_uv(world_xz, level.x + 1.0), 0.0), level.y);
	}
	return control;
}
