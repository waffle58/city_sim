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

    // Godot 4.7 Forward+ uses reverse-Z and rejects transparent fragments
    // whose depth is exactly equal to the opaque terrain depth. These polygons
    // intentionally lie on the terrain surface, so an equal-depth test can
    // punch holes through the overlay. Advance by exactly one representable
    // float step toward the camera; this is a depth-buffer tie-break, not a
    // world-space vertex lift. The normal depth test still rejects casters
    // that are actually in front of the terrain.
    DEPTH = min(uintBitsToFloat(floatBitsToUint(FRAGCOORD.z) + 1u), 1.0);
}
