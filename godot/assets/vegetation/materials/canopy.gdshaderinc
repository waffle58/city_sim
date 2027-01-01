// Tier 3: the forest seen from far away, drawn by the terrain shader over ground raised by stand height.
// The textures come from the same trees as the other tiers, so use foliage_diffuse() for their light too.
#include "foliage_common.gdshaderinc"

uniform sampler2DArray canopy_albedo : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray canopy_normal : hint_default_white, filter_linear_mipmap_anisotropic, repeat_enable;

struct Canopy {
	vec3 albedo;
	vec3 normal; // over level ground, +y up
	float height; // 0..1 of the stand's tallest trees
	float open; // share of sunlight reaching this point
};

// layer: 0 conifer, 1 mixed with alder, 2 young plantation.
Canopy canopy_sample(vec2 world_xz, float layer) {
	vec2 uv = world_xz / 256.0;
	vec4 color = texture(canopy_albedo, vec3(uv, layer));
	vec4 surface = texture(canopy_normal, vec3(uv, layer));
	vec2 slope = surface.rg * 2.0 - 1.0;
	Canopy c;
	// Gaps between crowns see little sky; the warm gain offsets the bluer light on flatter normals.
	c.albedo = color.rgb * vec3(1.08, 1.02, 0.86) * mix(0.3, 0.98, surface.b);
	c.albedo *= layer < 0.5 ? vec3(0.58, 0.69, 0.75) : (layer < 1.5 ? vec3(0.84, 0.86, 0.78) : TONES[4]);
	c.normal = normalize(vec3(slope.x, sqrt(max(1.0 - dot(slope, slope), 0.04)), slope.y));
	c.height = color.a;
	c.open = surface.b;
	return c;
}

// For light(): normal and light in view space. Matches the impostors' self-shadowing.
vec3 canopy_diffuse(vec3 normal, vec3 light, vec3 view, float open) {
	float lit = smoothstep(0.34, 1.0, open * 0.85 + dot(normal, light) * 0.3);
	return foliage_diffuse(normal, light, view, 1.0) * lit;
}
