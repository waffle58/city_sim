shader_type spatial;
render_mode world_vertex_coords, diffuse_burley, specular_schlick_ggx;
#include "terrain_grid.gdshaderinc"
#include "terrain_cover.gdshaderinc"
#include "res://world/sky/weather.gdshaderinc"
#include "res://world/sky/canopy_light.gdshaderinc"
#include "res://assets/vegetation/materials/canopy.gdshaderinc"

uniform sampler2DArray ground_surface : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray ground_detail : filter_linear_mipmap_anisotropic, repeat_enable;
// Mean linear colour and tile size in metres of each layer.
uniform vec4 layers[12];
uniform sampler2D color_near : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2D color_far : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2D cover_mask : filter_linear_mipmap, repeat_disable;
uniform sampler2D noise_map : filter_linear_mipmap, repeat_enable;
// World x, z of the corner and 1 / size, for each picture.
uniform vec3 color_near_area;
uniform vec3 color_far_area;
uniform vec3 cover_mask_area;
uniform float sea_level = -10000.0;
// Textures fade into their mean colour over this range.
uniform vec2 detail_fade = vec2(180.0, 600.0);

const int RIVER_GRAVEL = 5;
const int SAND = 6;
const int CLIFF = 8;
const int MOSSY_ROCK = 9;
const int DIRT_TRACK = 10;
const int MUD = 11;

// Between these distances the floor of a wood turns into the forest seen from above, before canopy.gdshader begins.
const vec2 FOREST_FADE = vec2(120.0, 500.0);
const vec3 FOREST_GAIN = vec3(1.15);

varying highp vec3 world;
varying vec4 v_kinds;
varying float v_stand;

struct Ground {
	vec3 albedo;
	vec3 bump; // added to the world normal
	float roughness;
	float ao;
	float height;
};

void vertex() {
	VERTEX = terrain_vertex(VERTEX.xz, UV, MODEL_MATRIX[0][0]);
	world = VERTEX;
	NORMAL = vec3(0.0, 1.0, 0.0);
	vec2 mask = textureLod(cover_mask, (world.xz - cover_mask_area.xy) * cover_mask_area.z, 0.0).rg;
	v_stand = mask.g < 0.004 ? 24.0 : mask.g * 63.75;
	v_kinds = forest_mix(world.xz, mask.r, v_stand, world.y - sea_level);
}

// One texture patch, shifted and turned at random so its repeats never line up.
void patch_sample(int index, float number, bool turned, vec2 uv, vec2 dx, vec2 dy, out vec4 surface, out vec4 detail) {
	vec2 random = fract(sin(vec2(number * 127.1, number * 311.7) + 1.7) * 43758.5);
	float angle = turned ? random.x * TAU : 0.0;
	mat2 turn = mat2(vec2(cos(angle), sin(angle)), vec2(-sin(angle), cos(angle)));
	vec3 at = vec3(turn * uv + random, float(index));
	surface = textureGrad(ground_surface, at, turn * dx, turn * dy);
	detail = textureGrad(ground_detail, at, turn * dx, turn * dy);
	// Normals are stored x right, y up while v runs down; turn them back with the patch.
	vec2 n = vec2(detail.r * 2.0 - 1.0, 1.0 - detail.g * 2.0) * turn;
	detail.rg = vec2(n.x, -n.y);
}

// `near` 0 skips the textures. `right` and `up` are the world directions of the texture axes.
// `patches` is smooth noise; its whole steps choose the patch.
Ground layer(int index, vec2 at, vec2 dx, vec2 dy, vec3 right, vec3 up, float patches, vec3 tint, float tinting, float near) {
	vec4 info = layers[index];
	Ground g;
	g.albedo = info.rgb;
	g.bump = vec3(0.0);
	g.roughness = 0.92;
	g.ao = 1.0;
	g.height = 0.5;
	if (near > 0.0) {
		float scale = 1.0 / info.a;
		vec2 uv = at * scale;
		vec2 uv_dx = dx * scale;
		vec2 uv_dy = dy * scale;
		bool turned = up.y == 0.0;
		float number = floor(patches);
		float seam = smoothstep(0.35, 0.65, patches - number);
		vec4 surface;
		vec4 detail;
		patch_sample(index, seam < 0.5 ? number : number + 1.0, turned, uv, uv_dx, uv_dy, surface, detail);
		if (seam > 0.01 && seam < 0.99) {
			vec4 other_surface;
			vec4 other_detail;
			patch_sample(index, seam < 0.5 ? number + 1.0 : number, turned, uv, uv_dx, uv_dy, other_surface, other_detail);
			float share = seam < 0.5 ? seam : 1.0 - seam;
			share = clamp(share + (other_surface.a - surface.a) * share, 0.0, 1.0);
			surface = mix(surface, other_surface, share);
			detail = mix(detail, other_detail, share);
		}
		g.albedo = mix(info.rgb, surface.rgb, near);
		g.bump = (right * detail.r + up * detail.g) * near;
		g.roughness = mix(0.92, detail.b, near);
		g.ao = mix(1.0, detail.a, near);
		g.height = mix(0.5, surface.a, near);
	}
	g.albedo *= mix(vec3(1.0), clamp(tint / info.rgb, vec3(0.25), vec3(3.0)), tinting);
	return g;
}

// Lays `over` on `under`; its high points show first.
Ground cover(Ground under, Ground over, float amount) {
	float a = clamp((amount * 1.6 - 0.3) + (over.height - under.height) * 0.6 * (1.0 - abs(amount * 2.0 - 1.0)), 0.0, 1.0);
	Ground g;
	g.albedo = mix(under.albedo, over.albedo, a);
	g.bump = mix(under.bump, over.bump, a);
	g.roughness = mix(under.roughness, over.roughness, a);
	g.ao = mix(under.ao, over.ao, a);
	g.height = mix(under.height, over.height, a);
	return g;
}

void fragment() {
	vec2 at = world.xz;
	vec2 dx = dFdx(at);
	vec2 dy = dFdy(at);
	float up_dx = dFdx(world.y);
	float up_dy = dFdy(world.y);
	float near = 1.0 - smoothstep(detail_fade.x, detail_fade.y, length(VERTEX));

	vec3 normal = terrain_normal(at);
	vec4 control = terrain_control(at);

	// Turned and sized so that no two of them repeat together.
	float coarse = texture(noise_map, mat2(vec2(0.921, 0.391), vec2(-0.391, 0.921)) * at / 1730.0).r;
	float medium = texture(noise_map, mat2(vec2(0.454, 0.891), vec2(-0.891, 0.454)) * at / 311.0).r;
	float small = texture(noise_map, at / 83.0).r;
	float fine = clamp((medium + small) * 1.3 - 0.8, 0.0, 1.0);
	float patches = (texture(noise_map, at.yx / 197.0).r + medium) * 9.0;
	float rough_edge = medium + small - 1.0;

	// The pictures are 10 and 20 m a texel; ragged lookups hide the squares.
	vec2 ragged = at + (vec2(fine, texture(noise_map, at.yx / 59.0).r) - 0.5) * 24.0;
	vec4 mask = texture(cover_mask, (ragged - cover_mask_area.xy) * cover_mask_area.z);
	vec2 near_uv = (at - color_near_area.xy) * color_near_area.z;
	vec2 inside = min(near_uv, 1.0 - near_uv);
	vec3 picture = texture(color_near, near_uv).rgb;
	float far_picture = 1.0 - smoothstep(0.0, 0.02, min(inside.x, inside.y));
	vec3 wide_picture = texture(color_far, (at - color_far_area.xy) * color_far_area.z).rgb;
	picture = mix(picture, wide_picture, far_picture);

	float trees = cover_trees(mask.r, rough_edge) * (1.0 - control.a);
	// Trees darken the land in clumps until the forest itself is drawn.
	float clumps = mix(0.5, fine, exp(-length(VERTEX) / 2500.0));
	picture *= mix(1.0, 0.35 + 0.5 * clumps, trees);

	const vec3 EAST = vec3(1.0, 0.0, 0.0);
	const vec3 NORTH = vec3(0.0, 0.0, -1.0);
	Ground g;
	if (trees > 0.01) {
		// Floor of a conifer wood, from damp hollows to light gaps: bare soil, needles (the
		// most), moss, thin grass. The picture shows the crowns, so up close it hardly tints.
		const int FLOOR[4] = {MUD, CONIFER_FLOOR, MOSSY_FLOOR, COASTAL_GRASS};
		float crowns = mix(0.75, 0.2, near);
		float stage = cover_floor(mask.r, medium, small);
		int lower = int(min(floor(stage), 2.0));
		float into = stage - float(lower);
		int main_floor = into > 0.5 ? lower + 1 : lower;
		g = layer(FLOOR[main_floor], at, dx, dy, EAST, NORTH, patches, picture, crowns, near);
		if (near > 0.0 && into > 0.02 && into < 0.98) {
			Ground other = layer(FLOOR[into > 0.5 ? lower : lower + 1], at, dx, dy, EAST, NORTH, patches, picture, crowns, near);
			g = cover(g, other, into > 0.5 ? 1.0 - into : into);
		}
		float above = smoothstep(FOREST_FADE.x, FOREST_FADE.y, length(VERTEX));
		if (above > 0.0) {
			vec2 off = abs(at - forest_area.xy);
			float known = 1.0 - smoothstep(0.5, 0.6, max(off.x, off.y) / max(forest_area.w, 1.0));
			above *= mix(1.0, smoothstep(0.02, 0.12, textureLod(forest_cover, at * forest_area.z, 2.0).r * 8.0), known);
			float drift = smoothstep(0.35, 0.65, texture(cloud_noise, at / 4200.0).r);
			Canopy c = canopy_sample(at, v_kinds, v_stand, small, drift);
			g.albedo = mix(g.albedo, c.albedo * FOREST_GAIN * smoothstep(0.1, 0.8, c.open), above);
			g.bump = mix(g.bump, vec3(c.normal.x, 0.0, c.normal.z), above);
		}
	}
	// Low ground the sea does not reach is land like any other.
	float above_sea = world.y - sea_level;
	if (above_sea < 3.0) {
		above_sea = mix(above_sea, max(above_sea, 6.0), terrain_dry(world.xz));
	}
	if (trees < 0.99) {
		float green = cover_green(picture);
		int open_layer = cover_open(green, rough_edge, above_sea);
		// The imagery's bare soil leans pink; pull it towards brown.
		vec3 soil = dot(picture, vec3(0.3, 0.6, 0.1)) * vec3(1.12, 1.0, 0.76);
		picture = mix(picture, soil, 0.6 * (1.0 - smoothstep(0.05, 0.25, green)));
		Ground open = layer(open_layer, at, dx, dy, EAST, NORTH, patches, picture, 0.7, near);
		if (open_layer != COASTAL_GRASS) {
			// Logged land is a litter of slash, stumps and brush, in streaks left by the yarding.
			float brush = texture(noise_map, mat2(vec2(0.94, 0.34), vec2(-0.34, 0.94)) * at / vec2(41.0, 67.0)).r;
			float debris = texture(noise_map, mat2(vec2(0.77, 0.64), vec2(-0.64, 0.77)) * at / vec2(13.0, 31.0)).r;
			float far_off = 1.0 - 0.6 * near;
			open.albedo *= mix(1.0, 0.26 + 1.14 * smoothstep(0.3, 0.68, debris), far_off);
			float overgrown = smoothstep(0.47, 0.60, brush * 0.65 + small * 0.35);
			open.albedo = mix(open.albedo, vec3(0.040, 0.056, 0.020) * (0.5 + debris), overgrown * 0.75 * far_off);
		}
		if (trees > 0.01) {
			g = cover(open, g, trees);
		} else {
			g = open;
		}
	}

	float sand = cover_sand(mask.a, rough_edge, above_sea, length(normal.xz));
	if (sand > 0.01) {
		Ground beach = layer(SAND, at, dx, dy, EAST, NORTH, patches, picture, 0.0, near);
		// The last wave runs up the sand in tongues: it mirrors the sky behind
		// a thin ragged line of foam. Above it the sand is soaked, then damp.
		float tongue = texture(noise_map, at / 71.0).r;
		float scallop = texture(noise_map, at.yx / 23.0 + 0.37).r;
		float surge = 0.5 + 0.5 * sin(TIME * 0.55 + tongue * 14.0);
		float run = 0.04 + surge * 0.22 + (tongue - 0.5) * 0.5 + (scallop - 0.5) * 0.25;
		float film = 1.0 - smoothstep(run - 0.05, run + 0.03, above_sea);
		float soaked = 1.0 - smoothstep(0.7, 1.7, above_sea + (tongue - 0.5) * 0.7 + (scallop - 0.5) * 0.4);
		float damp_sand = 1.0 - smoothstep(1.3, 3.0, above_sea + rough_edge * 0.8 + (scallop - 0.5) * 0.5);
		beach.albedo *= mix(1.0, 0.68, damp_sand) * mix(1.0, 0.58, soaked) * mix(1.0, 0.92, film);
		beach.roughness = mix(mix(beach.roughness, 0.42, soaked), 0.18, film);
		// Only just above the sea; below it the water draws its own foam.
		float edge = (1.0 - smoothstep(0.0, 0.07, abs(above_sea - run))) * smoothstep(-0.05, 0.05, above_sea);
		edge *= smoothstep(0.35, 0.65, texture(noise_map, at / 5.0).r * 0.5 + scallop * 0.5);
		beach.albedo = mix(beach.albedo, vec3(0.62, 0.65, 0.65), edge * 0.8);
		g = cover(g, beach, sand);
	}
	float bank = smoothstep(0.1, 0.8, control.g + rough_edge * 0.4 * step(0.01, control.g));
	if (bank > 0.01) {
		// Bars of cobble, patches of boulders, and silt where the current slackens.
		float sorted = texture(noise_map, at.yx / 53.0 + 0.61).r * 0.6 + small * 0.4;
		float silt = 1.0 - smoothstep(0.36, 0.46, sorted);
		float boulders = smoothstep(0.56, 0.62, sorted);
		Ground bed;
		if (boulders < 0.99 && silt < 0.99) {
			bed = layer(RIVER_GRAVEL, at, dx, dy, EAST, NORTH, patches, picture, 0.0, near);
		}
		if (silt > 0.01) {
			Ground mud = layer(medium > 0.5 ? SAND : MUD, at, dx, dy, EAST, NORTH, patches, picture, 0.0, near);
			mud.albedo *= medium > 0.5 ? 0.6 : 1.3;
			if (silt < 0.99) {
				bed = cover(bed, mud, silt);
			} else {
				bed = mud;
			}
		}
		if (boulders > 0.01) {
			Ground large = layer(RIVER_GRAVEL, at * 0.3, dx * 0.3, dy * 0.3, EAST, NORTH, patches, picture, 0.0, near);
			large.albedo *= 0.75;
			if (boulders < 0.99) {
				bed = cover(bed, large, boulders);
			} else {
				bed = large;
			}
		}
		bed.albedo *= 0.65 + 0.7 * medium;
		g = cover(g, bed, bank);
	}
	float steep = mix(0.80, 0.62, trees) + rough_edge * 0.10;
	float rock = max(1.0 - smoothstep(steep - 0.10, steep, normal.y), mask.b * 0.9);
	if (rock > 0.01) {
		vec2 side = abs(normal.xz) + 1e-4;
		float along_x = smoothstep(0.35, 0.65, side.y / (side.x + side.y));
		// Moss holds on ledges and on the lower, gentler faces.
		int stone = normal.y + rough_edge * 0.3 > 0.62 ? MOSSY_ROCK : CLIFF;
		Ground face;
		if (along_x > 0.01) {
			face = layer(stone, vec2(at.x, -world.y), vec2(dx.x, -up_dx), vec2(dy.x, -up_dy),
				EAST, vec3(0.0, 1.0, 0.0), patches, picture, 0.3, near);
		}
		if (along_x < 0.99) {
			Ground other = layer(stone, vec2(at.y, -world.y), vec2(dx.y, -up_dx), vec2(dy.y, -up_dy),
				vec3(0.0, 0.0, 1.0), vec3(0.0, 1.0, 0.0), patches, picture, 0.3, near);
			if (along_x > 0.01) {
				face = cover(other, face, along_x);
			} else {
				face = other;
			}
		}
		// Weathering bands follow the bedding.
		face.albedo *= 0.75 + 0.5 * texture(noise_map, vec2((at.x + at.y) / 400.0, world.y / 37.0)).r;
		g = cover(g, face, rock);
	}
	float track = max(control.r, control.b * 0.8);
	if (track > 0.01) {
		g = cover(g, layer(DIRT_TRACK, at, dx, dy, EAST, NORTH, patches, picture, 0.0, near), track);
	}

	// Rock and soil darken where waves reach; the sand has done so already.
	float damp = (1.0 - smoothstep(-0.5, 1.5, above_sea)) * (1.0 - sand);
	ALBEDO = g.albedo * (0.55 + 0.45 * coarse + 0.45 * medium) * mix(1.0, 0.7, damp) * cloud_light(at);
	NORMAL = normalize(mat3(VIEW_MATRIX) * (normal + g.bump - normal * dot(g.bump, normal)));
	ROUGHNESS = mix(g.roughness, 0.55, damp);
	// Crowns hide the sky that damp ground would otherwise mirror.
	SPECULAR = mix(0.3, 0.06, trees * (1.0 - bank));
	AO = g.ao;
	float wood = near > 0.01 ? in_wood(at) * near : 0.0;
	if (wood > 0.01) {
		EMISSION = ALBEDO * GLOW_GROUND * canopy_sun.rgb * canopy_glow(world) * wood * g.ao;
		ALBEDO *= mix(1.0, INSIDE_SUN, wood);
		AO *= mix(1.0, INSIDE_SKY, wood);
	}
	AO_LIGHT_AFFECT = 0.25;
}
