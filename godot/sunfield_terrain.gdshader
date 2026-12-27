shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx;

uniform vec4 terrain_albedo : source_color = vec4(0.68, 0.75, 0.63, 1.0);
uniform sampler2D sunfield_texture : filter_nearest, repeat_disable;
uniform vec2 sunfield_origin = vec2(0.0);
uniform vec2 sunfield_dimensions = vec2(0.0);
uniform float sunfield_cell_size = 2.0;
uniform float pssm_fade_start = 105.0;
uniform float pssm_fade_end = 140.0;
uniform bool pssm_enabled = true;
uniform bool sunfield_enabled = false;

varying vec3 world_position;

void vertex() {
    world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
    ALBEDO = terrain_albedo.rgb;
    ROUGHNESS = 0.96;
    METALLIC = 0.0;
}

void light() {
    float ndotl = max(dot(NORMAL, LIGHT), 0.0);
    float camera_distance = distance(CAMERA_POSITION_WORLD, world_position);
    float far_weight = pssm_enabled ? smoothstep(pssm_fade_start, pssm_fade_end, camera_distance) : 1.0;
    float sunfield_visibility = 1.0;

    if (sunfield_enabled && far_weight > 0.0) {
        vec2 grid = (world_position.xz - sunfield_origin) / sunfield_cell_size;
        bool inside = all(greaterThanEqual(grid, vec2(0.0))) &&
            all(lessThanEqual(grid, sunfield_dimensions - vec2(1.0)));
        if (inside) {
            vec2 uv = (grid + vec2(0.5)) / sunfield_dimensions;
            float ceiling = texture(sunfield_texture, uv).r;
            float shadow_depth = ceiling - world_position.y;
            float field_visibility = 1.0 - smoothstep(0.04, 0.24, shadow_depth);
            sunfield_visibility = mix(1.0, field_visibility, far_weight);
        }
    }

    float combined_attenuation = ATTENUATION * sunfield_visibility;
    DIFFUSE_LIGHT += ALBEDO * LIGHT_COLOR * LIGHT_ENERGY * ndotl * combined_attenuation;
    SPECULAR_LIGHT += LIGHT_COLOR * LIGHT_ENERGY * pow(max(dot(reflect(-LIGHT, NORMAL), VIEW), 0.0), 32.0) * combined_attenuation * 0.025;
}
