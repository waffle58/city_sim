shader_type spatial;
render_mode unshaded, cull_disabled, skip_vertex_transform, fog_disabled;
// Draws a tree unlit for the impostor and canopy bakes. Values are written so that the 8-bit
// sRGB viewport stores them unchanged.

#include "res://assets/vegetation/materials/foliage_common.gdshaderinc"
#include "res://assets/vegetation/materials/impostor_frames.gdshaderinc"

uniform sampler2DArray foliage_albedo : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray foliage_normal : hint_default_black, filter_linear_mipmap, repeat_enable;
uniform int pass_index; // 0 colour, 1 impostor normal and depth, 2 crown openness, 3 world normal, 4 world height
uniform float height_range = 50.0;

varying vec3 v_object_normal;
varying vec3 v_object_tangent;
varying vec3 v_world;
varying mat3 v_basis;

vec3 stored(vec3 c) {
	return mix(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, lessThanEqual(c, vec3(0.04045)));
}

void vertex() {
	v_world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	VERTEX = (VIEW_MATRIX * vec4(v_world, 1.0)).xyz;
	v_object_normal = NORMAL;
	v_object_tangent = TANGENT;
	v_basis = mat3(MODEL_MATRIX);
}

void fragment() {
	vec4 texel = texture(foliage_albedo, vec3(UV, UV2.x));
	if (texel.a < 0.5) {
		discard;
	}
	vec2 bump = texture(foliage_normal, vec3(UV, UV2.x)).rg * 2.0 - 1.0;
	vec3 n = normalize(v_object_normal);
	vec3 t = normalize(v_object_tangent);
	n = normalize(n + (t * bump.x + cross(n, t) * bump.y) * mix(0.9, 0.55, UV2.y));
	if (pass_index == 0) {
		ALBEDO = texel.rgb * crown_shade(COLOR.r);
	} else if (pass_index == 1) {
		ALBEDO = stored(vec3(pack_crown_normal(n), v_world.z / FRAME_DEPTH_RANGE + 0.5));
	} else if (pass_index == 2) {
		ALBEDO = stored(vec3(COLOR.r));
	} else if (pass_index == 3) {
		ALBEDO = stored(normalize(v_basis * n) * 0.5 + 0.5);
	} else {
		ALBEDO = stored(vec3(v_world.y / height_range));
	}
}
