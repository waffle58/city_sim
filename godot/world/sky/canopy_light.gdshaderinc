// Sunlight that finds its way through a wood. Include after weather.gdshaderinc.
// Trees' shadow casters leave out whatever lies on a beam, so every bough on the way opens together and
// the spot falls on ground, bark and leaves alike. Lit surfaces add the light scattered from those spots.

// Round gaps in the crowns: 0.5 at a gap's rim, more inside. Made by sky.gd, seamless over GAP_TILE metres.
global uniform sampler2D canopy_gaps : filter_linear_mipmap, repeat_enable;
// rgb: sunlight as scattered inside a wood, w: 0 while nothing casts shadows, as no gap would show.
global uniform vec4 canopy_sun;
// Trees standing around the camera, see wood_map.gd. Red: crown area over ground area / 8, green: that times
// the crowns' height / 80 m. Repeats over the world. xy: middle of the part that counts, z: 1 / its side, w: half its side.
global uniform sampler2D forest_cover : filter_linear_mipmap, repeat_enable;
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
	vec3 blows = wind_at(place);
	vec2 sway = (blows.xy * sin(slow) + vec2(-blows.y, blows.x) * 0.5 * sin(slow * 1.7)) * blows.z * 0.5;
	float breath = 0.16 * blows.z * sin(TIME * 1.5 + dot(place, vec2(0.9, 1.3)));
	return vec3((place + sway) / GAP_TILE, breath);
}

// For shadow casters: whether the sun gets through here.
bool sun_gap(vec2 place) {
	vec3 gap = gap_sway(place);
	return texture(canopy_gaps, gap.xy).r + gap.z > 0.5;
}

// How much the light of a wood holds at a place, 0..1: none where no trees stand. Averaged over some 40 m, so it
// carries on over roads and other narrow clearings and everything standing there is lit alike.
float in_wood(vec2 at) {
	vec2 off = abs(at - forest_area.xy);
	float near = 1.0 - smoothstep(0.8, 0.98, max(off.x, off.y) / max(forest_area.w, 1.0));
	return canopy_sun.w * near * smoothstep(0.06, 0.28, textureLod(forest_cover, at * forest_area.z, 2.0).r * 8.0);
}

// How high the crowns around a place reach, in metres.
float crown_top(vec2 at) {
	vec2 wood = textureLod(forest_cover, at * forest_area.z, 3.0).rg;
	return 80.0 * wood.g / max(wood.r, 0.004);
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
