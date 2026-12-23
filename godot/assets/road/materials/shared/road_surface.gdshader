shader_type spatial;
render_mode cull_disabled, diffuse_burley, specular_schlick_ggx;

// Ribbon surfaces receive road-aligned UVs from the Rust bridge:
// U = distance along the centerline, V = lateral distance across the surface.
// Junction patches temporarily use world X/Z UVs until their topology/mapping
// receives its own dedicated implementation.
uniform sampler2D albedo_texture : source_color, repeat_enable, filter_linear_mipmap, hint_default_white;
uniform sampler2D normal_texture : hint_normal, repeat_enable, filter_linear_mipmap;
uniform sampler2D orm_texture : repeat_enable, filter_linear_mipmap, hint_default_white;
uniform sampler2D detail_texture : repeat_enable, filter_linear_mipmap, hint_default_white;

uniform vec4 base_color : source_color = vec4(0.105, 0.11, 0.12, 1.0);
uniform float texture_scale = 0.2;
uniform float roughness = 0.92;
uniform float normal_strength = 0.35;
uniform float ao_strength = 1.0;
uniform float metallic_strength = 0.0;
uniform float grain_strength = 0.035;
uniform float detail_strength = 0.025;

varying vec3 world_position;
varying vec3 world_geometric_normal;

float hash_2d(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float value_noise(vec2 p) {
    vec2 cell = floor(p);
    vec2 local = fract(p);
    local = local * local * (3.0 - 2.0 * local);
    float a = hash_2d(cell);
    float b = hash_2d(cell + vec2(1.0, 0.0));
    float c = hash_2d(cell + vec2(0.0, 1.0));
    float d = hash_2d(cell + vec2(1.0, 1.0));
    return mix(mix(a, b, local.x), mix(c, d, local.x), local.y);
}

void vertex() {
    world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
    world_geometric_normal = normalize(MODEL_NORMAL_MATRIX * NORMAL);
}

void fragment() {
    vec2 material_uv = UV * texture_scale;
    vec4 base_sample = texture(albedo_texture, material_uv);
    vec3 orm = texture(orm_texture, material_uv).rgb;
    float detail = texture(detail_texture, material_uv * 0.37).r - 0.5;

    // Keep a subtle procedural fallback in addition to the replaceable maps.
    float grain = value_noise(UV * 3.7) - 0.5;
    float broad_variation = value_noise(UV * 0.19) - 0.5;
    float variation = 1.0
        + grain * grain_strength
        + broad_variation * grain_strength * 0.45
        + detail * detail_strength;

    ALBEDO = base_color.rgb * base_sample.rgb * variation;
    ROUGHNESS = clamp(roughness * mix(0.85, 1.0, orm.g), 0.04, 1.0);
    METALLIC = clamp(metallic_strength * orm.b, 0.0, 1.0);
    AO = mix(1.0, orm.r, ao_strength);

    vec3 geometric_normal = normalize(world_geometric_normal);
    NORMAL = normalize(mat3(VIEW_MATRIX) * geometric_normal);

    // Normal maps are currently disabled for the placeholder materials.
    // Keep the optional path available, but skip derivative/tangent work and
    // the normal texture fetch entirely when strength is zero.
    if (normal_strength > 0.001) {
        vec3 dp1 = dFdx(world_position);
        vec3 dp2 = dFdy(world_position);
        vec2 duv1 = dFdx(UV);
        vec2 duv2 = dFdy(UV);
        vec3 tangent = dp1 * duv2.y - dp2 * duv1.y;
        vec3 bitangent = -dp1 * duv2.x + dp2 * duv1.x;

        if (length(tangent) < 0.0001 || length(bitangent) < 0.0001) {
            tangent = vec3(1.0, 0.0, 0.0)
                - geometric_normal * dot(geometric_normal, vec3(1.0, 0.0, 0.0));
            if (length(tangent) < 0.001) {
                tangent = vec3(0.0, 0.0, 1.0)
                    - geometric_normal * dot(geometric_normal, vec3(0.0, 0.0, 1.0));
            }
            tangent = normalize(tangent);
            bitangent = normalize(cross(geometric_normal, tangent));
        } else {
            tangent = normalize(tangent);
            bitangent = normalize(bitangent);
        }

        if (dot(cross(tangent, bitangent), geometric_normal) < 0.0) {
            bitangent = -bitangent;
        }

        vec3 sampled_normal = texture(normal_texture, material_uv).rgb * 2.0 - 1.0;
        sampled_normal.xy *= normal_strength;
        vec3 world_normal = normalize(
            tangent * sampled_normal.x
            + bitangent * sampled_normal.y
            + geometric_normal * max(sampled_normal.z, 0.001)
        );
        NORMAL = normalize(mat3(VIEW_MATRIX) * world_normal);
    }
}
