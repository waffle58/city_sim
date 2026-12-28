shader_type spatial;
render_mode diffuse_burley, specular_schlick_ggx, cull_disabled;

uniform vec4 terrain_albedo : source_color = vec4(0.68, 0.75, 0.63, 1.0);
uniform sampler2D sunfield_texture : filter_linear, repeat_disable;
uniform vec2 sunfield_origin = vec2(0.0);
uniform vec2 sunfield_dimensions = vec2(0.0);
uniform float sunfield_cell_size = 2.0;
uniform float pssm_fade_start = 105.0;
uniform float pssm_fade_end = 140.0;
uniform bool pssm_enabled = true;
uniform bool sunfield_enabled = false;
uniform bool sunfield_vector_mode = false;

varying vec3 world_position;

void vertex() {
    world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
    float sunfield_visibility = 1.0;
    float camera_distance = distance(CAMERA_POSITION_WORLD, world_position);
    float far_weight = pssm_enabled ? smoothstep(pssm_fade_start, pssm_fade_end, camera_distance) : 1.0;

    if (sunfield_enabled && !sunfield_vector_mode && far_weight > 0.0) {
        vec2 grid = (world_position.xz - sunfield_origin) / sunfield_cell_size;
        bool inside = all(greaterThanEqual(grid, vec2(0.0))) &&
            all(lessThanEqual(grid, sunfield_dimensions - vec2(1.0)));
        if (inside) {
            vec2 uv = (grid + vec2(0.5)) / sunfield_dimensions;
            float ceiling = texture(sunfield_texture, uv).r;
            float shadow_depth = ceiling - world_position.y;
            // Linear reconstruction places the threshold between texel centers;
            // keep the transition narrow so this is sub-cell edge placement,
            // not a broad blur or shadow dilation.
            sunfield_visibility = 1.0 - smoothstep(0.015, 0.075, shadow_depth);
        }
    }

    // Keep Godot's StandardMaterial-style PBR lighting path. The previous
    // custom light() function replaced the engine's normal direct/specular
    // response and was responsible for the terrain's visibly incorrect look.
    // SunField is a broad terrain occlusion term, so it modulates albedo while
    // normal PSSM continues to handle direct near-field shadows.
    float shadowed_visibility = mix(0.45, 1.0, sunfield_visibility);
    float combined_visibility = sunfield_vector_mode ? 1.0 : mix(1.0, shadowed_visibility, far_weight);
    ALBEDO = terrain_albedo.rgb * combined_visibility;
    ROUGHNESS = 0.96;
    METALLIC = 0.0;
}
