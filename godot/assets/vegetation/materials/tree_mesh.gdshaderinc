// Tiers 0 and 1: real geometry. Include after shader_type and render_mode.
// Define TREE_GROUND_HEIGHT(world_xz) before including to seat trees on the live terrain.
// Vertex colour: R openness to the sky, G flutter, B branch phase, A 1 for rigid things such as logs and rocks.
// Define TREE_SHADOW for a caster that only tests the cut-out: no dither, one plain sample.
// INSTANCE_CUSTOM = (tint, phase, height in metres, stand age).
#include "foliage_common.gdshaderinc"

#ifdef TREE_SHADOW
uniform sampler2DArray foliage_albedo : source_color, filter_linear_mipmap, repeat_enable;
#else
uniform sampler2DArray foliage_albedo : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
#endif
uniform sampler2DArray foliage_normal : hint_default_black, filter_linear_mipmap, repeat_enable;
uniform vec2 wind_direction = vec2(0.8, 0.6);
uniform float wind_strength : hint_range(0.0, 2.0) = 0.5;

varying flat vec2 v_fade;
varying flat vec2 v_surface; // texture layer, foliage flag
varying float v_shade;
varying flat float v_tint;
varying vec3 v_normal;
varying vec3 v_tangent;

void vertex() {
	vec3 origin = MODEL_MATRIX[3].xyz;
#ifdef TREE_GROUND_HEIGHT
	origin.y = TREE_GROUND_HEIGHT(origin.xz);
#endif
#ifdef TREE_SHADOW
	v_fade = shadow_tier(origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz);
#else
	v_fade = tier_fade(origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz);
#endif
	if (v_fade.x <= 0.0 || v_fade.y <= 0.0) {
		POSITION = vec4(0.0, 0.0, -10.0, 1.0);
	} else {
		mat3 basis = mat3(MODEL_MATRIX);
		vec3 offset = basis * VERTEX;
		float phase = INSTANCE_CUSTOM.y * 6.2832;
		float gust = sin(TIME * 0.45 + dot(origin.xz, vec2(0.021, 0.017))) * 0.5 + 0.7;
		float lean = (sin(TIME * 1.1 + phase) * 0.35 + 0.5) * gust * VERTEX.y * VERTEX.y * 0.018 * INSTANCE_CUSTOM.z * (1.0 - COLOR.a);
		float flutter = sin(TIME * (2.1 + COLOR.b) + phase + COLOR.b * 6.2832) * COLOR.g * gust * 0.13;
		offset.xz += wind_direction * lean * wind_strength;
		offset += vec3(wind_direction.y * 0.5, 1.0, -wind_direction.x * 0.5) * flutter * wind_strength;
		vec3 world = origin + offset;
		POSITION = PROJECTION_MATRIX * VIEW_MATRIX * vec4(world, 1.0);
		VERTEX = (VIEW_MATRIX * vec4(world, 1.0)).xyz;
		v_normal = mat3(VIEW_MATRIX) * normalize(basis * NORMAL);
		v_tangent = mat3(VIEW_MATRIX) * normalize(basis * TANGENT);
		NORMAL = v_normal;
		v_shade = crown_shade(COLOR.r);
		v_surface = UV2;
		v_tint = INSTANCE_CUSTOM.x;
	}
}

#ifdef TREE_SHADOW
void fragment() {
	if (texture(foliage_albedo, vec3(UV, v_surface.x), 0.5).a < 0.5) {
		discard;
	}
}
#else
void fragment() {
	vec4 texel = texture(foliage_albedo, vec3(UV, v_surface.x));
	if (texel.a < 0.5 || tier_hidden(v_fade, FRAGCOORD.xy)) {
		discard;
	}
	vec2 bump = texture(foliage_normal, vec3(UV, v_surface.x)).rg * 2.0 - 1.0;
	vec3 tangent = normalize(v_tangent);
	vec3 normal = normalize(v_normal);
	// The crown normal is kept on both sides of a card, so the tree lights as one mass.
	NORMAL = normalize(normal + (tangent * bump.x + cross(normal, tangent) * bump.y) * mix(0.9, 0.55, v_surface.y));
	ALBEDO = mix(texel.rgb, tree_tint(texel.rgb, v_tint), v_surface.y) * v_shade;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	DIFFUSE_LIGHT += foliage_diffuse(NORMAL, LIGHT, VIEW, v_surface.y) * ATTENUATION * LIGHT_COLOR / PI;
}
#endif
