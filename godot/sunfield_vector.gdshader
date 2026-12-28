shader_type spatial;
render_mode unshaded, cull_disabled;

uniform vec4 shadow_color : source_color = vec4(0.10, 0.14, 0.12, 0.42);
uniform float pssm_fade_start = 105.0;
uniform float pssm_fade_end = 140.0;
uniform bool pssm_enabled = true;

varying vec3 world_position;

void vertex() {
    world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
    float camera_distance = distance(CAMERA_POSITION_WORLD, world_position);
    float sunfield_weight = pssm_enabled
        ? smoothstep(pssm_fade_start, pssm_fade_end, camera_distance)
        : 1.0;
    ALBEDO = shadow_color.rgb;
    ALPHA = shadow_color.a * sunfield_weight;
}
