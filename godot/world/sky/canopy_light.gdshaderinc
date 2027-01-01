// Sunlight that finds its way through a wood. Include after weather.gdshaderinc.
// Trees' shadow casters leave out whatever lies on a beam, so every bough on the way opens together and
// the spot falls on ground, bark and leaves alike. Lit surfaces add the light scattered from those spots.

// Round gaps in the crowns: 0.5 at a gap's rim, more inside. Made by sky.gd, seamless over GAP_TILE metres.
global uniform sampler2D canopy_gaps : filter_linear_mipmap, repeat_enable;
// rgb: sunlight as scattered inside a wood, w: 0 while nothing casts shadows, as no gap would show.
global uniform vec4 canopy_sun;
// Tree cover (red) of the whole map; xy: its corner, z: 1 / its size in metres.
global uniform sampler2D forest_cover : filter_linear_mipmap, repeat_disable;
global uniform highp vec4 forest_area;

const float GAP_TILE = 48.0;
// The gaps are fixed at this height, so spots creep over the ground as the sun moves.
const float GAP_LEVEL = 560.0;

// Where the line from a point to the sun crosses the gaps. `slant`: the sun's x, z over its height.
vec2 gap_place(vec3 world, vec2 slant) {
	return world.xz + slant * (GAP_LEVEL - world.y);
}

// Where the swaying boughs have moved that place to; z: how much its gap has opened or closed.
vec3 gap_sway(vec2 place) {
	float slow = TIME * 0.8 + dot(place, vec2(0.13, 0.07));
	vec2 sway = (wind.xy * sin(slow) + vec2(-wind.y, wind.x) * 0.5 * sin(slow * 1.7)) * wind.z * 0.5;
	float breath = 0.16 * wind.z * sin(TIME * 1.5 + dot(place, vec2(0.9, 1.3)));
	return vec3((place + sway) / GAP_TILE, breath);
}

// For shadow casters: whether the sun gets through here.
bool sun_gap(vec2 place) {
	vec3 gap = gap_sway(place);
	return texture(canopy_gaps, gap.xy).r + gap.z > 0.5;
}

// How much the light of a wood holds at a place, 0..1. It carries on over roads and other narrow clearings,
// so everything standing there is lit alike.
float in_wood(vec2 at) {
	return canopy_sun.w * smoothstep(0.3, 0.75, textureLod(forest_cover, (at - forest_area.xy) * forest_area.z, 1.0).r);
}

// Light scattered to a place inside a wood, 0..1: more near sunlit spots.
float canopy_glow(vec3 world) {
	vec2 place = gap_place(world, cloud_sun / 2000.0) / GAP_TILE;
	return 0.25 + 0.75 * smoothstep(0.12, 0.5, textureLod(canopy_gaps, place, 4.0).r);
}

// Leaves pass green and some red on, bark and soil get what the leaves sent down.
const vec3 GLOW_LEAF = vec3(0.72, 0.9, 0.2);
const vec3 GLOW_NEEDLE = vec3(0.34, 0.44, 0.2);
const vec3 GLOW_GROUND = vec3(0.6, 0.6, 0.34);
// Inside a wood the sky lights less and the sun's spots stand out more.
const float INSIDE_SKY = 0.58;
const float INSIDE_SUN = 1.8;
// Crowns and bark are lit near enough to full already; more would wash them out.
const float INSIDE_SUN_TREE = 1.25;
