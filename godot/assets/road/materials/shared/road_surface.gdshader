shader_type spatial;
render_mode cull_disabled, diffuse_burley, specular_schlick_ggx;

// World-XZ projection gives road ribbons and junction patches one continuous
// mapping, avoiding segment-local UV phase resets and coordinate jumps.
uniform sampler2D albedo_texture : source_color, repeat_enable, filter_linear_mipmap, hint_default_white;
uniform sampler2D orm_texture : repeat_enable, filter_linear_mipmap, hint_default_white;
uniform vec2 texture_world_size = vec2(8.0, 8.0);
varying vec3 world_position;

void vertex() {
    world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
    vec2 material_uv = world_position.xz / max(texture_world_size, vec2(0.1));
    vec3 albedo = texture(albedo_texture, material_uv).rgb;
    vec3 orm = texture(orm_texture, material_uv).rgb;
    ALBEDO = albedo;
    AO = clamp(orm.r, 0.0, 1.0);
    ROUGHNESS = clamp(orm.g, 0.04, 1.0);
    METALLIC = clamp(orm.b, 0.0, 1.0);
}
