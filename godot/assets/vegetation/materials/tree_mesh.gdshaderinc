// Tiers 0 and 1: real geometry. Include after shader_type and render_mode.
// Define TREE_GROUND_HEIGHT(world_xz) before including to seat trees on the live terrain.
// Vertex colour: R openness to the sky, G flutter, B branch phase, A 1 for rigid things such as logs and rocks.
// Define TREE_SHADOW for a caster that only tests the cut-out: no dither, one plain sample.
// Define TREE_SUN_GAPS for a caster whose leaves let sunbeams through.
// Define TREE_SHRINKS for small plants that shrink away one by one towards `shrink_end`.
// INSTANCE_CUSTOM = (tint, phase, height in metres, stand age, or reach in metres for plants and dead wood).
#include "foliage_common.gdshaderinc"
#include "res://world/sky/weather.gdshaderinc"
#include "res://world/sky/canopy_light.gdshaderinc"

// Anisotropic filtering costs a tenth of the vegetation's time here and barely shows.
uniform sampler2DArray foliage_albedo : source_color, filter_linear_mipmap, repeat_enable;
uniform sampler2DArray foliage_normal : hint_default_black, filter_linear_mipmap, repeat_enable;

#ifdef TREE_SHRINKS
// Metres, 0 for never. Each plant goes at its own distance, from SHRINK_FROM of it on; the order is the
// instance's phase, which scatter.gd sorts by to leave out the ones that are gone.
uniform float shrink_end = 0.0;
const float SHRINK_FROM = 0.35;
#endif

varying flat vec2 v_fade;
varying flat vec2 v_surface; // texture layer, foliage flag
varying float v_shade;
varying vec2 v_inside; // how deep inside a wood, light scattered there
#ifdef TREE_SUN_GAPS
varying highp vec2 v_gap;
#endif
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
	float grown = 1.0;
#ifdef TREE_SHRINKS
	if (shrink_end > 0.0) {
		float limit = shrink_end * mix(1.0, SHRINK_FROM, INSTANCE_CUSTOM.y);
		grown = clamp((limit - distance(origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz)) / (limit * 0.2), 0.0, 1.0);
	}
#endif
	if (grown <= 0.0 || v_fade.x <= 0.0 || v_fade.y <= 0.0) {
		POSITION = vec4(0.0, 0.0, -10.0, 1.0);
	} else {
		mat3 basis = mat3(MODEL_MATRIX);
		vec3 offset = basis * VERTEX * grown;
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
#ifdef TREE_SUN_GAPS
		v_gap = gap_place(world, INV_VIEW_MATRIX[2].xz / max(INV_VIEW_MATRIX[2].y, 0.05));
#endif
#ifndef TREE_SHADOW
		v_inside.x = (1.0 - smoothstep(0.3, 0.8, VERTEX.y)) * (1.0 - COLOR.a);
		v_inside.y = v_inside.x * canopy_glow(world);
#endif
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
#ifdef TREE_SUN_GAPS
	if (v_surface.y > 0.5 && sun_gap(v_gap)) {
		discard;
	}
#endif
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
	EMISSION = ALBEDO * mix(GLOW_GROUND, GLOW_LEAF, v_surface.y) * canopy_sun.rgb * v_inside.y;
	ALBEDO *= mix(1.0, INSIDE_SUN, v_inside.x);
	AO = mix(1.0, INSIDE_SKY, v_inside.x);
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	DIFFUSE_LIGHT += foliage_diffuse(NORMAL, LIGHT, VIEW, v_surface.y) * ATTENUATION * LIGHT_COLOR / PI;
}
#endif
