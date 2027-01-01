// Tiers 0 and 1: real geometry. Include after shader_type and render_mode.
// Define TREE_GROUND_HEIGHT(world_xz) before including to seat trees on the live terrain.
// Vertex colour: R openness to the sky, G flutter, B branch phase, A 1 for rigid things such as logs and rocks.
// Define TREE_SHADOW for a caster that only tests the cut-out: no dither, one plain sample.
// INSTANCE_CUSTOM = (tint, phase, height in metres, stand age).
#include "foliage_common.gdshaderinc"
#include "res://world/sky/weather.gdshaderinc"

// Anisotropic filtering costs a tenth of the vegetation's time here and barely shows.
uniform sampler2DArray foliage_albedo : source_color, filter_linear_mipmap, repeat_enable;
uniform sampler2DArray foliage_normal : hint_default_black, filter_linear_mipmap, repeat_enable;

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
		float gust = wind_gust(origin.xz);
		// Tall trees swing slowly round a lean that follows the gusts; VERTEX.y is the height within the tree.
		float pace = 5.5 / sqrt(INSTANCE_CUSTOM.z + 1.0);
		float lean = (1.0 + 0.45 * sin(TIME * pace + phase)) * gust * VERTEX.y * VERTEX.y * 0.011 * INSTANCE_CUSTOM.z * (1.0 - COLOR.a);
		float flutter = sin(TIME * (1.6 + COLOR.b) + phase + COLOR.b * 6.2832) * COLOR.g * gust * 0.06;
		offset.xz += wind.xy * lean;
		offset += vec3(wind.y * 0.5, 1.0, -wind.x * 0.5) * flutter;
		vec3 world = origin + offset;
		POSITION = PROJECTION_MATRIX * VIEW_MATRIX * vec4(world, 1.0);
		VERTEX = (VIEW_MATRIX * vec4(world, 1.0)).xyz;
		v_normal = mat3(VIEW_MATRIX) * normalize(basis * NORMAL);
		v_tangent = mat3(VIEW_MATRIX) * normalize(basis * TANGENT);
		NORMAL = v_normal;
		// Close by, the depths of a crown and bark are lighter than the impostors' baked shade.
		float away = distance(origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz);
		v_shade = mix(mix(0.5, 0.3, smoothstep(30.0, 95.0, away)), 1.0, COLOR.r) * cloud_light(origin.xz);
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
