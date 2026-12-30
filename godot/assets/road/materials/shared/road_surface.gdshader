// Stochastic hex-tiling adaptation based on Morten S. Mikkelsen's method.
// Original Godot shader implementation copyright (c) 2022 mmikk, noddingSloth.
// MIT License: https://opensource.org/licenses/MIT
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

shader_type spatial;
render_mode cull_back, diffuse_burley, specular_schlick_ggx;

// UVs are authored per surface: asphalt and paint use world-XZ UVs for continuity,
// while concrete uses road-aligned metric UVs. Tangents are generated from those
// exact UVs and the generated surface normals before the ArrayMesh is committed.
// Optional stochastic hex tiling breaks visible repetition.
uniform sampler2D albedo_texture : source_color, repeat_enable, filter_linear_mipmap, hint_default_white;
uniform sampler2D orm_texture : repeat_enable, filter_linear_mipmap, hint_default_white;
uniform sampler2D normal_texture : hint_normal, repeat_enable, filter_linear_mipmap;
uniform float normal_strength : hint_range(0.0, 2.0, 0.01) = 1.0;
uniform bool use_normal_map = true;
uniform bool use_ao_map = true;
uniform vec2 texture_world_size = vec2(8.0, 8.0);
uniform bool use_mesh_uv = true;

uniform bool use_stochastic_tiling = false;
uniform float stochastic_rotation : hint_range(0.0, 1.0, 0.01) = 1.0;
uniform float stochastic_contrast : hint_range(0.5, 0.95, 0.01) = 0.75;
uniform vec3 albedo_tint = vec3(1.0);
uniform float albedo_desaturation : hint_range(0.0, 1.0, 0.01) = 0.0;
uniform bool marking_overlay = false;
uniform vec3 marking_tint = vec3(0.78, 0.68, 0.42);
uniform float marking_texture_influence : hint_range(0.0, 0.5, 0.01) = 0.18;
uniform sampler2D wear_mask_texture : repeat_enable, filter_linear_mipmap, hint_default_white;
uniform float wear_strength : hint_range(0.0, 1.0, 0.01) = 0.0;
uniform vec3 wear_tint = vec3(0.58, 0.55, 0.50);

varying vec3 world_position;
const float SQRT3 = 1.7320508075688772;

void triangle_grid(out float w1, out float w2, out float w3, out ivec2 id1, out ivec2 id2, out ivec2 id3, vec2 st) {
    st *= 2.0 * SQRT3;
    mat2 grid_to_skewed = mat2(vec2(1.0, 0.0), vec2(-0.57735027, 1.15470054));
    vec2 skewed = grid_to_skewed * st;
    ivec2 base_id = ivec2(floor(skewed));
    vec3 temp = vec3(fract(skewed), 0.0);
    temp.z = 1.0 - temp.x - temp.y;
    float s = step(0.0, -temp.z);
    float s2 = 2.0 * s - 1.0;
    w1 = -temp.z * s2;
    w2 = s - temp.y * s2;
    w3 = s - temp.x * s2;
    id1 = base_id + ivec2(int(s), int(s));
    id2 = base_id + ivec2(int(s), int(1.0 - s));
    id3 = base_id + ivec2(int(1.0 - s), int(s));
}

vec2 stochastic_hash(vec2 p) {
    mat2 m = mat2(vec2(127.1, 269.5), vec2(311.7, 183.3));
    return fract(sin(m * p) * 43758.5453);
}

vec2 hex_center(ivec2 vertex_id) {
    mat2 inverse_skew = mat2(vec2(1.0, 0.0), vec2(0.5, 1.0 / 1.15470054));
    return (inverse_skew * vec2(vertex_id)) / (2.0 * SQRT3);
}

mat2 stochastic_rotation_matrix(ivec2 vertex_id) {
    float angle = (stochastic_hash(vec2(vertex_id)).x * 2.0 - 1.0) * PI * stochastic_rotation;
    float c = cos(angle);
    float s = sin(angle);
    return mat2(vec2(c, s), vec2(-s, c));
}

void stochastic_coordinates(vec2 st, out vec2 uv1, out vec2 uv2, out vec2 uv3, out vec2 dx1, out vec2 dy1, out vec2 dx2, out vec2 dy2, out vec2 dx3, out vec2 dy3, out vec3 grid_weights) {
    vec2 dst_dx = dFdx(st);
    vec2 dst_dy = dFdy(st);
    float w1, w2, w3;
    ivec2 id1, id2, id3;
    triangle_grid(w1, w2, w3, id1, id2, id3, st);
    mat2 rot1 = stochastic_rotation_matrix(id1);
    mat2 rot2 = stochastic_rotation_matrix(id2);
    mat2 rot3 = stochastic_rotation_matrix(id3);
    vec2 center1 = hex_center(id1);
    vec2 center2 = hex_center(id2);
    vec2 center3 = hex_center(id3);
    uv1 = rot1 * (st - center1) + center1 + stochastic_hash(vec2(id1));
    uv2 = rot2 * (st - center2) + center2 + stochastic_hash(vec2(id2));
    uv3 = rot3 * (st - center3) + center3 + stochastic_hash(vec2(id3));
    dx1 = rot1 * dst_dx; dy1 = rot1 * dst_dy;
    dx2 = rot2 * dst_dx; dy2 = rot2 * dst_dy;
    dx3 = rot3 * dst_dx; dy3 = rot3 * dst_dy;
    grid_weights = vec3(w1, w2, w3);
}

vec3 sharpen_stochastic_weights(vec3 weights, float contrast) {
    float exponent = log(1.0 - contrast) / log(0.5);
    vec3 side = 2.0 * step(vec3(0.5), weights);
    vec3 middle = 2.0 * (vec3(1.0) - side);
    vec3 adjusted = 0.5 * side + 0.25 * middle * pow(max(vec3(0.0), side + weights * middle), vec3(exponent));
    return adjusted / max(adjusted.x + adjusted.y + adjusted.z, 0.00001);
}

void vertex() {
    world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
    // Directional concrete uses road-aligned mesh UVs measured in metres;
    // isotropic materials retain continuous world-XZ projection.
    vec2 material_uv = use_mesh_uv
        ? UV / max(texture_world_size, vec2(0.1))
        : world_position.xz / max(texture_world_size, vec2(0.1));
    vec4 albedo;
    vec4 orm = vec4(1.0, 0.94, 0.0, 1.0);
    vec3 sampled_normal = vec3(0.5, 0.5, 1.0);
    if (use_stochastic_tiling) {
        vec2 uv1, uv2, uv3;
        vec2 dx1, dy1, dx2, dy2, dx3, dy3;
        vec3 weights;
        stochastic_coordinates(material_uv, uv1, uv2, uv3, dx1, dy1, dx2, dy2, dx3, dy3, weights);
        vec4 a1 = textureGrad(albedo_texture, uv1, dx1, dy1);
        vec4 a2 = textureGrad(albedo_texture, uv2, dx2, dy2);
        vec4 a3 = textureGrad(albedo_texture, uv3, dx3, dy3);
        vec3 luminance = vec3(dot(a1.rgb, vec3(0.299, 0.587, 0.114)), dot(a2.rgb, vec3(0.299, 0.587, 0.114)), dot(a3.rgb, vec3(0.299, 0.587, 0.114)));
        luminance = mix(vec3(1.0), luminance, 0.6);
        weights *= pow(max(luminance, vec3(0.0001)), vec3(7.0));
        weights /= max(weights.x + weights.y + weights.z, 0.00001);
        if (stochastic_contrast != 0.5) {
            weights = sharpen_stochastic_weights(weights, stochastic_contrast);
        }
        albedo = weights.x * a1 + weights.y * a2 + weights.z * a3;
        if (!marking_overlay) {
            vec4 o1 = textureGrad(orm_texture, uv1, dx1, dy1);
            vec4 o2 = textureGrad(orm_texture, uv2, dx2, dy2);
            vec4 o3 = textureGrad(orm_texture, uv3, dx3, dy3);
            orm = weights.x * o1 + weights.y * o2 + weights.z * o3;
        }
        if (use_normal_map && !marking_overlay) {
            vec3 n1 = textureGrad(normal_texture, uv1, dx1, dy1).rgb;
            vec3 n2 = textureGrad(normal_texture, uv2, dx2, dy2).rgb;
            vec3 n3 = textureGrad(normal_texture, uv3, dx3, dy3).rgb;
            sampled_normal = weights.x * n1 + weights.y * n2 + weights.z * n3;
        }
    } else {
        albedo = texture(albedo_texture, material_uv);
        if (!marking_overlay) {
            orm = texture(orm_texture, material_uv);
        }
        if (use_normal_map && !marking_overlay) {
            sampled_normal = texture(normal_texture, material_uv).rgb;
        }
    }
    vec3 base_color = albedo.rgb * albedo_tint;
    float base_luminance = dot(base_color, vec3(0.299, 0.587, 0.114));
    base_color = mix(base_color, vec3(base_luminance), albedo_desaturation);
    if (marking_overlay) {
        // Paint reuses asphalt maps and retains only a trace of their grain.
        float paint_grain = dot(albedo.rgb, vec3(0.299, 0.587, 0.114));
        base_color = marking_tint * mix(0.90, clamp(paint_grain, 0.55, 1.25), marking_texture_influence);
    }
    if (wear_strength > 0.001) {
        // A shared grayscale mask can later carry cracks, patches, and edge wear.
        float wear_mask = texture(wear_mask_texture, world_position.xz / max(texture_world_size, vec2(0.1))).r;
        base_color = mix(base_color, base_color * wear_tint, wear_mask * wear_strength);
    }
    ALBEDO = base_color;
    AO = marking_overlay ? 1.0 : (use_ao_map ? clamp(orm.r, 0.0, 1.0) : 1.0);
    ROUGHNESS = marking_overlay ? 0.94 : clamp(orm.g, 0.04, 1.0);
    METALLIC = marking_overlay ? 0.0 : clamp(orm.b, 0.0, 1.0);
    if (use_normal_map && !marking_overlay) {
        vec3 tangent_normal = normalize(mix(vec3(0.0, 0.0, 1.0), sampled_normal * 2.0 - 1.0, normal_strength));
        NORMAL_MAP = tangent_normal * 0.5 + 0.5;
    }
}
