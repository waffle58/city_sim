shader_type spatial;
render_mode cull_back, diffuse_burley, specular_schlick_ggx;

uniform sampler2D grass_albedo : source_color, repeat_enable, filter_linear_mipmap;
uniform sampler2D grass_normal : hint_normal, repeat_enable, filter_linear_mipmap;
uniform sampler2D grass_orm : repeat_enable, filter_linear_mipmap;
uniform sampler2D soil_albedo : source_color, repeat_enable, filter_linear_mipmap;
uniform sampler2D soil_normal : hint_normal, repeat_enable, filter_linear_mipmap;
uniform sampler2D soil_orm : repeat_enable, filter_linear_mipmap;
uniform sampler2D rock_albedo : source_color, repeat_enable, filter_linear_mipmap;
uniform sampler2D rock_normal : hint_normal, repeat_enable, filter_linear_mipmap;
uniform sampler2D rock_orm : repeat_enable, filter_linear_mipmap;
uniform float texture_world_size = 8.0;
uniform float normal_strength : hint_range(0.0, 1.0, 0.01) = 0.28;
uniform float soil_slope_start : hint_range(0.0, 1.0, 0.01) = 0.18;
uniform float soil_slope_end : hint_range(0.0, 1.0, 0.01) = 0.52;
uniform float rock_slope_start : hint_range(0.0, 1.0, 0.01) = 0.58;
uniform float rock_slope_end : hint_range(0.0, 1.0, 0.01) = 0.82;
uniform vec3 albedo_tint = vec3(1.0);

group_uniforms biomes;
// World height of the sea; far below ground when the world has none.
uniform float sea_level = -100000.0;
uniform float forest_amount : hint_range(0.0, 1.0, 0.01) = 0.0;
uniform vec3 grass_color_a : source_color = vec3(0.30, 0.45, 0.17);
uniform vec3 grass_color_b : source_color = vec3(0.43, 0.52, 0.22);
uniform vec3 forest_color : source_color = vec3(0.13, 0.24, 0.13);
uniform vec3 soil_color_tint : source_color = vec3(0.40, 0.33, 0.23);
uniform vec3 rock_color_tint : source_color = vec3(0.46, 0.45, 0.43);
uniform vec3 beach_color : source_color = vec3(0.70, 0.64, 0.49);
uniform vec3 seabed_color : source_color = vec3(0.20, 0.25, 0.20);
group_uniforms;

varying vec3 world_position;
varying vec3 world_normal;

float value_noise(vec2 p) {
	vec2 cell = floor(p);
	vec2 f = smoothstep(vec2(0.0), vec2(1.0), fract(p));
	vec4 corners = vec4(
		dot(cell, vec2(127.1, 311.7)),
		dot(cell + vec2(1.0, 0.0), vec2(127.1, 311.7)),
		dot(cell + vec2(0.0, 1.0), vec2(127.1, 311.7)),
		dot(cell + vec2(1.0, 1.0), vec2(127.1, 311.7))
	);
	corners = fract(sin(corners) * 43758.5453);
	return mix(mix(corners.x, corners.y, f.x), mix(corners.z, corners.w, f.x), f.y);
}

// Keeps a texture's grain while the colour comes from the biome.
float grain(vec3 color, sampler2D tex) {
	vec3 luma = vec3(0.2126, 0.7152, 0.0722);
	float average = dot(textureLod(tex, vec2(0.5), 20.0).rgb, luma);
	return clamp(dot(color, luma) / max(average, 0.001), 0.6, 1.5);
}

vec2 tile_random(vec2 cell) {
	vec2 seed = vec2(
		dot(cell, vec2(127.1, 311.7)),
		dot(cell, vec2(269.5, 183.3))
	);
	return fract(sin(seed) * 43758.5453);
}

vec4 stochastic_sample(sampler2D tex, vec2 uv) {
	vec2 cell = floor(uv);
	vec2 blend = smoothstep(vec2(0.0), vec2(1.0), fract(uv));
	vec4 c00 = texture(tex, uv + tile_random(cell));
	vec4 c10 = texture(tex, uv + tile_random(cell + vec2(1.0, 0.0)));
	vec4 c01 = texture(tex, uv + tile_random(cell + vec2(0.0, 1.0)));
	vec4 c11 = texture(tex, uv + tile_random(cell + vec2(1.0, 1.0)));
	return mix(mix(c00, c10, blend.x), mix(c01, c11, blend.x), blend.y);
}

void vertex() {
	world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	world_normal = normalize(MODEL_NORMAL_MATRIX * NORMAL);
}

void fragment() {
	vec2 uv = world_position.xz / max(texture_world_size, 0.1);
	float slope = 1.0 - clamp(abs(normalize(world_normal).y), 0.0, 1.0);
	float patches = value_noise(world_position.xz / 620.0) * 0.65
		+ value_noise(world_position.xz / 90.0) * 0.35;
	float above_sea = world_position.y - sea_level;
	bool has_sea = sea_level > -10000.0;

	float rock_weight = smoothstep(rock_slope_start, rock_slope_end, slope + (patches - 0.5) * 0.08);
	if (has_sea) {
		rock_weight = max(rock_weight, smoothstep(430.0, 560.0, above_sea + (patches - 0.5) * 160.0));
	}
	float soil_weight = smoothstep(soil_slope_start, soil_slope_end, slope) * (1.0 - rock_weight);
	float grass_weight = 1.0 - soil_weight - rock_weight;
	// Woodland thickens inland, uphill and on slopes.
	float woodland = patches + clamp(above_sea, 0.0, 250.0) * 0.0012 + slope * 0.9;
	float forest_weight = smoothstep(0.56, 0.68, woodland) * forest_amount;

	vec3 grass_sample = stochastic_sample(grass_albedo, uv).rgb;
	vec3 soil_sample = texture(soil_albedo, uv).rgb;
	vec3 rock_sample = texture(rock_albedo, uv).rgb;
	float grass_grain = grain(grass_sample, grass_albedo);
	vec3 grass_color = mix(grass_color_a, grass_color_b,
		value_noise(world_position.xz / 240.0)) * grass_grain;
	// Canopy clumps stand in for trees at a distance.
	float canopy = 0.75 + 0.5 * value_noise(world_position.xz / 14.0);
	grass_color = mix(grass_color, forest_color * canopy * mix(1.0, grass_grain, 0.5), forest_weight);
	vec3 soil_color = soil_color_tint * grain(soil_sample, soil_albedo);
	vec3 rock_color = rock_color_tint * grain(rock_sample, rock_albedo) * (0.85 + 0.3 * patches);
	vec3 grass_normal_sample = texture(grass_normal, uv).rgb * 2.0 - 1.0;
	vec3 soil_normal_sample = texture(soil_normal, uv).rgb * 2.0 - 1.0;
	vec3 rock_normal_sample = texture(rock_normal, uv).rgb * 2.0 - 1.0;
	vec3 grass_orm_sample = texture(grass_orm, uv).rgb;
	vec3 soil_orm_sample = texture(soil_orm, uv).rgb;
	vec3 rock_orm_sample = texture(rock_orm, uv).rgb;

	vec3 weights = vec3(grass_weight, soil_weight, rock_weight);
	vec3 color = grass_color * grass_weight + soil_color * soil_weight + rock_color * rock_weight;
	if (has_sea) {
		float beach = 1.0 - smoothstep(1.2, 3.0, above_sea + (patches - 0.5) * 2.0);
		color = mix(color, beach_color * grass_grain, beach * (1.0 - smoothstep(0.08, 0.2, slope)));
		color = mix(color, seabed_color, 1.0 - smoothstep(-4.0, -0.5, above_sea));
	}
	ALBEDO = color * albedo_tint;
	NORMAL_MAP = normalize(
		grass_normal_sample * grass_weight
		+ soil_normal_sample * soil_weight
		+ rock_normal_sample * rock_weight
	) * 0.5 + 0.5;
	NORMAL_MAP = mix(vec3(0.5, 0.5, 1.0), NORMAL_MAP, normal_strength);
	AO = grass_orm_sample.r * grass_weight + soil_orm_sample.r * soil_weight + rock_orm_sample.r * rock_weight;
	ROUGHNESS = grass_orm_sample.g * grass_weight + soil_orm_sample.g * soil_weight + rock_orm_sample.g * rock_weight;
	METALLIC = grass_orm_sample.b * grass_weight + soil_orm_sample.b * soil_weight + rock_orm_sample.b * rock_weight;
}
