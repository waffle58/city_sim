// One wind and one cloud layer for everything outdoors. Filled by sky.gd every frame.

// xy: direction the wind blows towards (world x, z), z: strength 0..1, w: metres it has travelled.
global uniform highp vec4 wind;
// Seamless noise, mostly between 0.25 and 0.75.
global uniform sampler2D cloud_noise : filter_linear_mipmap, repeat_enable;
// xy: offset of the cloud pattern, z: noise level where cloud begins, w: how much its shadow darkens.
global uniform highp vec4 cloud_field;
// Shift of a cloud's shadow on the ground, metres.
global uniform vec2 cloud_sun;

// Pattern repeats per metre, for clouds about 2 km up.
const float CLOUD_SCALE = 5.5e-5;
const float GUST_TILE = 210.0;

float cloud_cover(float shape) {
	return smoothstep(cloud_field.z, cloud_field.z + 0.22, shape);
}

// Brightness left under the clouds; multiply it into the albedo.
float cloud_light(vec2 at) {
	return 1.0 - cloud_field.w * cloud_cover(textureLod(cloud_noise, (at + cloud_sun) * CLOUD_SCALE + cloud_field.xy, 0.0).r);
}

// Strength of the wind at a place, 0..1: gusts a few dozen metres wide that travel with it.
float wind_gust(vec2 at) {
	float wave = textureLod(cloud_noise, (at - wind.xy * wind.w) / GUST_TILE, 0.0).r;
	return wind.z * (0.25 + 0.75 * smoothstep(0.35, 0.68, wave));
}
