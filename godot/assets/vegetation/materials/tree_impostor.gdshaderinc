// Tier 2: hemi-octahedral impostor. Include after shader_type and render_mode.
// Define TREE_GROUND_HEIGHT(world_xz) before including to seat trees on the live terrain.
// Draws the quads made by VegetationLibrary.impostor_mesh(): VERTEX.xy is a corner in -1..1,
// UV2 = (atlas layer, half width of a frame as a fraction of tree height).
// Define IMPOSTOR_HULL for the cards of impostor_hull_mesh(), and then IMPOSTOR_CARD as well.
#include "foliage_common.gdshaderinc"
#include "impostor_frames.gdshaderinc"
#ifdef IMPOSTOR_HULL
#include "impostor_hull.gdshaderinc"
#endif
#include "res://world/sky/weather.gdshaderinc"
#include "res://world/sky/canopy_light.gdshaderinc"

// (atlas layer, half width); a renderer may take them from elsewhere to batch variants.
#ifndef IMPOSTOR_CARD
#define IMPOSTOR_CARD UV2
#endif

uniform sampler2DArray impostor_albedo : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2DArray impostor_normal : hint_default_black, filter_linear_mipmap, repeat_disable;

varying flat vec2 v_fade;
varying float v_open; // set per pixel: share of sunlight let through by the tree's own boughs
varying flat float v_share_b;
varying flat vec4 v_cells;
varying flat vec3 v_info; // layer, tint, tree height in metres
varying flat vec2 v_yaw;
varying flat float v_light;
varying flat vec4 v_tone; // colour of the kind, 1 for needles
varying float v_foot; // how close to the ground, seen from the side
// Half of each chunk's trees, marked by a stand age below 0, fade out over this range.
uniform vec2 thin_out = vec2(1.0e9, 1.1e9);
const int IMPOSTOR_KIND[17] = {0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 1, 0, 5, 5};
varying vec2 v_inside; // how deep inside a wood, light scattered there
varying vec2 v_uv_a;
varying vec2 v_uv_b;

// Position inside a frame where the view ray through a card corner meets that frame's plane.
vec2 frame_position(vec2 cell, vec3 eye, vec3 corner, float half_width) {
	vec3 facing = frame_direction(cell);
	vec3 right;
	vec3 up;
	frame_axes(facing, right, up);
	vec2 extent = vec2(half_width, FRAME_HALF_HEIGHT);
	vec3 ray = corner - eye;
	vec3 hit = eye - ray * (dot(eye, facing) / dot(ray, facing));
	return vec2(dot(hit, right), -dot(hit, up)) / extent * 0.5 + 0.5;
}

void vertex() {
	vec3 origin = MODEL_MATRIX[3].xyz;
#ifdef TREE_GROUND_HEIGHT
	origin.y = TREE_GROUND_HEIGHT(origin.xz);
#endif
	v_fade = tier_fade(origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz);
	if (INSTANCE_CUSTOM.w < 0.0) {
		v_fade.x = min(v_fade.x, 1.0 - clamp((distance(origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz) - thin_out.x) / (thin_out.y - thin_out.x), 0.0, 1.0));
	}
	if (v_fade.x <= 0.0 || v_fade.y <= 0.0) {
		POSITION = vec4(0.0, 0.0, -10.0, 1.0);
	} else {
		float width = length(MODEL_MATRIX[0].xyz);
		float height = length(MODEL_MATRIX[1].xyz);
		vec3 scale = vec3(width, height, width);
		v_yaw = vec2(MODEL_MATRIX[0].x, MODEL_MATRIX[0].z) / width;
		mat3 turn = mat3(vec3(v_yaw.x, 0.0, v_yaw.y), vec3(0.0, 1.0, 0.0), vec3(-v_yaw.y, 0.0, v_yaw.x));
		vec3 centre = origin + vec3(0.0, height * 0.5, 0.0);

		// Everything below is in tree space: origin at mid height, tree height 1.
		vec3 eye;
		if (PROJECTION_MATRIX[3][3] > 0.5) {
			eye = (INV_VIEW_MATRIX[2].xyz * turn) * 1000.0;
		} else {
			eye = ((INV_VIEW_MATRIX[3].xyz - centre) * turn) / scale;
		}
		eye.y = max(eye.y, 0.0005);
		vec3 toward = normalize(eye + vec3(0.0, 0.0, 1.0e-5));
		vec3 right;
		vec3 up;
		frame_axes(toward, right, up);
		float half_width = IMPOSTOR_CARD.y;
		float reach = 0.5 * length(toward.xz) + half_width * toward.y;

		vec2 grid = direction_to_grid(toward);
		vec2 cell = min(floor(grid), vec2(FRAME_GRID - 2.0));
		vec2 f = grid - cell;
		// The two nearest of the three surrounding frames. Near their boundary pixels are dithered
		// between them, which keeps needles crisp and costs one colour sample instead of three.
		vec2 cells[3] = {cell, cell + vec2(1.0), cell + (f.x > f.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0))};
		vec3 weight = vec3(1.0 - max(f.x, f.y), min(f.x, f.y), abs(f.x - f.y));
		int least = weight.x < weight.y ? (weight.x < weight.z ? 0 : 2) : (weight.y < weight.z ? 1 : 2);
		int first = least == 0 ? 1 : 0;
		int second = least == 2 ? 1 : 2;
		float w_first = weight[first] - weight[least];
		float w_second = weight[second] - weight[least];
		v_share_b = smoothstep(0.3, 0.7, w_second / max(w_first + w_second, 1.0e-4));
		v_cells = vec4(cells[first], cells[second]);
		float side = half_width;
#ifdef IMPOSTOR_HULL
		// Wide enough for both frames, with room for the turn between them.
		side *= min(max(hull_width(cells[first], IMPOSTOR_CARD.x, UV2), hull_width(cells[second], IMPOSTOR_CARD.x, UV2)) + 0.03, 1.0);
#endif
		vec3 corner = right * VERTEX.x * side + up * VERTEX.y * reach;
		v_uv_a = frame_position(cells[first], eye, corner, half_width);
		v_uv_b = frame_position(cells[second], eye, corner, half_width);
		v_light = cloud_light(origin.xz);
		v_info = vec3(IMPOSTOR_CARD.x, INSTANCE_CUSTOM.x, height);

		vec3 world = centre + turn * (corner * scale);
		// Only for a viewer in or near the wood; from afar the crowns' own shade is right.
		int kind = IMPOSTOR_KIND[int(IMPOSTOR_CARD.x + 0.5)];
		float stand = smoothstep(0.35, 0.65, textureLod(cloud_noise, origin.xz / 4200.0, 0.0).r);
		v_tone = kind < 5 ? vec4(species_tone(kind, INSTANCE_CUSTOM.x, stand), kind == 3 ? 0.0 : 1.0) : vec4(0.50, 0.46, 0.41, 1.0);
		v_foot = (1.0 - toward.y) * (1.0 - (corner.y + 0.5) * height / 4.0);
		v_inside.x = in_wood(origin.xz) * (1.0 - smoothstep(-0.2, 0.3, corner.y)) * (1.0 - smoothstep(120.0, 300.0, distance(origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz)));
		v_inside.y = v_inside.x * canopy_glow(world);
		if (PROJECTION_MATRIX[3][3] > 0.5) {
			// In the shadow map the card is moved back behind most of the crown, so only the lowest boughs of its own tree are shaded.
			world -= INV_VIEW_MATRIX[2].xyz * height * (0.25 * abs(INV_VIEW_MATRIX[2].y) + half_width * 0.6);
		}
		VERTEX = (VIEW_MATRIX * vec4(world, 1.0)).xyz;
		POSITION = PROJECTION_MATRIX * vec4(VERTEX, 1.0);
		NORMAL = vec3(0.0, 0.0, 1.0);
	}
}

vec3 atlas(vec2 cell, vec2 uv, float layer) {
	return vec3((cell + clamp(uv, 0.004, 0.996)) / FRAME_GRID, layer);
}

void fragment() {
	if (tier_hidden(v_fade, FRAGCOORD.xy)) {
		discard;
	}
	// A second, shifted dither so it does not line up with the tier fade.
	float pick = fract(52.9829189 * fract(dot(floor(FRAGCOORD.xy) + 37.0, vec2(0.00583715, 0.06711056))));
	bool use_b = pick < v_share_b;
	vec3 at = atlas(use_b ? v_cells.zw : v_cells.xy, use_b ? v_uv_b : v_uv_a, v_info.x);
	// Both frames minify alike; taking the level from one avoids seams between dithered neighbours.
	vec2 texel = v_uv_a * vec2(textureSize(impostor_albedo, 0).xy) / FRAME_GRID;
	float lod = max(0.5 * log2(max(dot(dFdx(texel), dFdx(texel)), dot(dFdy(texel), dFdy(texel)))) - 0.35, 0.0);
	vec4 color = textureLod(impostor_albedo, at, lod);
	if (color.a < 0.5) {
		discard;
	}
	// The pictures hold bark as well, which keeps its colour; snags have no green.
	float leafy = v_info.x > 14.5 ? 1.0 : smoothstep(-0.05, 0.12, (color.g - color.r) / max(color.g, 0.001));
	ALBEDO = tree_tint(color.rgb, v_info.y) * mix(vec3(1.0), v_tone.rgb, leafy) * v_light * (1.0 - 0.5 * clamp(v_foot, 0.0, 1.0));
	EMISSION = ALBEDO * mix(GLOW_LEAF, GLOW_NEEDLE, v_tone.a) * canopy_sun.rgb * v_inside.y;
	ALBEDO *= mix(1.0, INSIDE_SUN_TREE, v_inside.x);
	AO = mix(1.0, INSIDE_SKY, v_inside.x);
	vec4 packed = textureLod(impostor_normal, at, lod);
	vec3 normal = unpack_crown_normal(packed.rg);
	normal = vec3(v_yaw.x * normal.x - v_yaw.y * normal.z, normal.y, v_yaw.y * normal.x + v_yaw.x * normal.z);
	NORMAL = normalize(mat3(VIEW_MATRIX) * normal);
	// Receive shadows at the crown surface instead of on the flat card.
	LIGHT_VERTEX = VERTEX + VIEW * ((packed.b - 0.5) * FRAME_DEPTH_RANGE * v_info.z);
	v_open = packed.a;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	float facing = dot(NORMAL, LIGHT);
	float open = smoothstep(0.34, 0.86, v_open + facing * 0.3);
	DIFFUSE_LIGHT += needle_diffuse(NORMAL, LIGHT, VIEW, 1.0, v_tone.a) * open * ATTENUATION * LIGHT_COLOR / PI;
}
