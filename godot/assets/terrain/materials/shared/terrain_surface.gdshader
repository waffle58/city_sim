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

varying vec3 world_position;
varying vec3 world_normal;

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
	float rock_weight = smoothstep(rock_slope_start, rock_slope_end, slope);
	float soil_weight = smoothstep(soil_slope_start, soil_slope_end, slope) * (1.0 - rock_weight);
	float grass_weight = 1.0 - soil_weight - rock_weight;

	vec3 grass_color = stochastic_sample(grass_albedo, uv).rgb;
	vec3 soil_color = texture(soil_albedo, uv).rgb;
	vec3 rock_color = texture(rock_albedo, uv).rgb;
	vec3 grass_normal_sample = texture(grass_normal, uv).rgb * 2.0 - 1.0;
	vec3 soil_normal_sample = texture(soil_normal, uv).rgb * 2.0 - 1.0;
	vec3 rock_normal_sample = texture(rock_normal, uv).rgb * 2.0 - 1.0;
	vec3 grass_orm_sample = texture(grass_orm, uv).rgb;
	vec3 soil_orm_sample = texture(soil_orm, uv).rgb;
	vec3 rock_orm_sample = texture(rock_orm, uv).rgb;

	vec3 weights = vec3(grass_weight, soil_weight, rock_weight);
	ALBEDO = (grass_color * grass_weight + soil_color * soil_weight + rock_color * rock_weight) * albedo_tint;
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
