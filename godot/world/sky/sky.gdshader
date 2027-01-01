shader_type sky;
// Gradient sky with sun, moon, stars and one drifting cloud layer.

#include "res://world/sky/weather.gdshaderinc"

global uniform highp vec4 terrain_view;
uniform vec3 sun_direction;
uniform vec3 top_color : source_color;
uniform vec3 horizon_color : source_color;
uniform vec3 ground_color : source_color;
uniform vec3 sun_color : source_color;
uniform vec3 cloud_lit : source_color;
uniform vec3 cloud_shade : source_color;
uniform float cover = 0.5;
uniform float night = 0.0;

float hash(vec3 p) {
	return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.5453);
}

void sky() {
	vec3 dir = EYEDIR;
	float up = max(dir.y, 0.0);
	vec3 colour = mix(horizon_color, top_color, 1.0 - pow(1.0 - up, 4.0));
	float facing = max(dot(dir, sun_direction), 0.0);
	colour += sun_color * pow(facing, 24.0) * 0.18 * (1.0 - cover * 0.7);

	vec2 uv = dir.xz / (up + 0.12) * 0.11 + cloud_field.xy + terrain_view.xy * CLOUD_SCALE;
	float shape = texture(cloud_noise, uv).r;
	if (!AT_CUBEMAP_PASS) {
		shape = shape * 0.72 + texture(cloud_noise, uv * 3.7 + cloud_field.xy * 2.0).r * 0.28;
	}
	// The noise sits mostly between 0.25 and 0.75.
	float edge = cloud_field.z;
	float cloud = smoothstep(edge, edge + 0.22, shape) * smoothstep(0.0, 0.07, up);

	// Sun and moon sit behind the clouds.
	float clear = (1.0 - cloud) * (1.0 - cover * cover);
	if (!AT_CUBEMAP_PASS) {
		colour += sun_color * smoothstep(0.99990, 0.99996, dot(dir, sun_direction)) * 12.0 * clear;
		float moon = smoothstep(0.99985, 0.99992, dot(dir, -sun_direction));
		colour += vec3(0.75, 0.8, 0.9) * moon * night * clear * (0.7 + 0.5 * texture(cloud_noise, dir.xy * 9.0).r);
		vec3 cell = floor(dir * 260.0);
		float star = step(0.9975, hash(cell)) * smoothstep(0.45, 0.1, length(fract(dir * 260.0) - 0.5));
		colour += vec3(star * hash(cell + 1.0) * 1.4) * night * clear * step(0.0, dir.y);
	}

	// Thick parts are darker underneath; thin edges near the sun light up.
	float thick = smoothstep(edge + 0.05, edge + 0.45, shape);
	vec3 clouds = mix(cloud_lit, cloud_shade, thick) + sun_color * pow(facing, 8.0) * (1.0 - thick) * 0.25;
	clouds = mix(horizon_color, clouds, smoothstep(0.0, 0.25, up));
	colour = mix(colour, clouds, cloud);

	COLOR = mix(colour, ground_color, smoothstep(0.0, -0.08, dir.y));
}
