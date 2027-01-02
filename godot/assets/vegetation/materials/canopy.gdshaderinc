// Tier 3: the forest seen from far away, a skin over the ground raised by stand height (canopy.gdshader).
// The terrain shader paints the same picture on the ground between the trees.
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

// As noise() in crates/bridge/src/render/trees.rs, so the skin favours the kinds that stand there.
float forest_noise(vec2 at, float size, uint seed) {
	at /= size;
	ivec2 cell = ivec2(floor(at));
	vec2 t = at - vec2(cell);
	t = t * t * (3.0 - 2.0 * t);
	float corner[4];
	for (int i = 0; i < 4; i++) {
		uint h = (uint(cell.x + (i & 1)) * 0x9E3779B1u + uint(cell.y + (i >> 1))) * 0x85EBCA77u + seed * 0xC2B2AE3Du;
		h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
		h = (h ^ (h >> 12u)) * 0x297A2D39u;
		corner[i] = float((h ^ (h >> 15u)) >> 8u) / 16777215.0;
	}
	return mix(mix(corner[0], corner[1], t.x), mix(corner[2], corner[3], t.x), t.y);
}

// Mean colour of the conifers at a place, and the share of alder there, after Habitat::species() in trees.rs.
// `cover` 0..1 and `stand` in metres come from the cover mask, `above_sea` in metres.
vec4 forest_mix(vec2 at, float cover, float stand, float above_sea) {
	float regrowth = 1.0 - smoothstep(9.0, 17.0, stand);
	float edge = 1.0 - smoothstep(0.12, 0.72, cover);
	float low = 1.0 - smoothstep(350.0, 650.0, above_sea);
	float hill = (forest_noise(at, 610.0, 4u) * 0.45 + forest_noise(at, 190.0, 5u) * 0.35 + 0.1);
	float mature = 1.0 - 0.9 * regrowth;
	float spruce = mature * 0.2;
	float hemlock = mature * (0.35 + 0.5 * smoothstep(0.35, 0.7, hill));
	float fir = mature * (0.1 + 0.9 * (1.0 - smoothstep(0.3, 0.65, hill)));
	float young = regrowth * 2.2 + edge * 0.3 + 0.02;
	float alder = low * (0.22 * regrowth + 0.25 * edge + 0.03);
	float conifers = spruce + hemlock + fir + young;
	vec3 tone = TONES[0] * spruce + mix(TONES[1], CEDAR, 0.3) * hemlock + TONES[2] * fir + TONES[4] * young;
	return vec4(tone / conifers, alder / (conifers + alder));
}

// The forest from above. `kinds`: forest_mix(), `grove`: noise of some 80 m, 0..1, `drift`: as `stand` in species_tone().
Canopy canopy_sample(vec2 world_xz, vec4 kinds, float stand, float grove, float drift) {
	float layer = stand + (grove - 0.5) * 8.0 < 15.0 ? 2.0 : (grove < 0.3 + kinds.a ? 1.0 : 0.0);
	vec2 uv = world_xz / 256.0;
	vec4 color = texture(canopy_albedo, vec3(uv, layer));
	vec4 surface = texture(canopy_normal, vec3(uv, layer));
	vec2 slope = surface.rg * 2.0 - 1.0;
	Canopy c;
	// Gaps between crowns see little sky; the warm gain offsets the bluer light on flatter normals.
	c.albedo = color.rgb * vec3(1.08, 1.02, 0.86) * mix(0.3, 0.98, surface.b);
	// The mixed patch holds alders, which are the brighter crowns.
	float alder = layer == 1.0 ? smoothstep(0.10, 0.22, color.g) : 0.0;
	c.albedo *= mix(kinds.rgb, TONES[3], alder) * mix(vec3(0.84, 0.90, 1.04), vec3(1.16, 1.10, 0.92), drift);
	c.normal = normalize(vec3(slope.x, sqrt(max(1.0 - dot(slope, slope), 0.04)), slope.y));
	c.height = color.a;
	c.open = surface.b;
	return c;
}
