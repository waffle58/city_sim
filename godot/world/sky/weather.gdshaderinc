// One wind and one cloud layer for everything outdoors. Filled by sky.gd every frame.

// xy: metres the gusts have travelled (world x, z), z: scale of all wind, 0 for a dead calm.
global uniform highp vec4 wind;
// Wind per region of the map (weather_state.gd): where it blows to, as long as it is strong, 0..1.
global uniform highp sampler2D wind_regions : filter_linear, repeat_disable;
// Seamless noise, mostly between 0.25 and 0.75.
global uniform sampler2D cloud_noise : filter_linear_mipmap, repeat_enable;
// xy: offset of the cloud pattern, z: noise level where cloud begins, w: how much its shadow darkens.
global uniform highp vec4 cloud_field;
// Shift of a cloud's shadow on the ground, metres.
global uniform vec2 cloud_sun;

// Pattern repeats per metre, for clouds about 2 km up.
const float CLOUD_SCALE = 5.5e-5;
const float GUST_TILE = 210.0;
// Metres covered by wind_regions, around the origin.
const float WIND_SPAN = 80000.0;

float cloud_cover(float shape) {
	return smoothstep(cloud_field.z, cloud_field.z + 0.22, shape);
}

// Brightness left under the clouds; multiply it into the albedo.
float cloud_light(vec2 at) {
	return 1.0 - cloud_field.w * cloud_cover(textureLod(cloud_noise, (at + cloud_sun) * CLOUD_SCALE + cloud_field.xy, 0.0).r);
}

// The steady wind at a place. xy: direction it blows towards (world x, z), z: strength 0..1.
vec3 wind_at(vec2 at) {
	vec2 blows = textureLod(wind_regions, at / WIND_SPAN + 0.5, 0.0).rg;
	float strength = length(blows);
	return vec3(blows / max(strength, 1e-4), min(strength, 1.0) * wind.z);
}

// Strength at a moment, from the steady strength: gusts a few dozen metres wide that travel over the map.
float wind_gust(vec2 at, float strength) {
	float wave = textureLod(cloud_noise, (at - wind.xy) / GUST_TILE, 0.0).r;
	return strength * (0.25 + 0.75 * smoothstep(0.35, 0.68, wave));
}
