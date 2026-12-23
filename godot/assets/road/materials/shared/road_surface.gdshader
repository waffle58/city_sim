shader_type spatial;
render_mode cull_disabled, diffuse_burley, specular_schlick_ggx;

// Road ribbons provide UVs in world metres (U = distance along the road,
// V = lateral distance). Junction patches currently provide world X/Z metres.
uniform sampler2D albedo_texture : source_color, repeat_enable, filter_linear_mipmap, hint_default_white;
uniform sampler2D orm_texture : repeat_enable, filter_linear_mipmap, hint_default_white;
uniform vec2 texture_world_size = vec2(5.0, 8.0);

varying vec3 world_geometric_normal;

void vertex() {
    world_geometric_normal = normalize(MODEL_NORMAL_MATRIX * NORMAL);
}

void fragment() {
    // A larger physical tile footprint reduces high-frequency repetition and
    // gives a typical road width approximately one cross-road texture tile.
    vec2 material_uv = UV / max(texture_world_size, vec2(0.1));
    vec3 albedo = texture(albedo_texture, material_uv).rgb;
    vec3 orm = texture(orm_texture, material_uv).rgb;

    // Keep the source maps authoritative. Normal mapping and procedural
    // micro-detail are deliberately disabled in this performance baseline.
    ALBEDO = albedo;
    ROUGHNESS = clamp(orm.g, 0.04, 1.0);
    METALLIC = clamp(orm.b, 0.0, 1.0);
    AO = clamp(orm.r, 0.0, 1.0);
    NORMAL = normalize(mat3(VIEW_MATRIX) * normalize(world_geometric_normal));
}
