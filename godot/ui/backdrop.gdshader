shader_type canvas_item;
// Misty ridgelines behind the menu and the loading screen.

uniform float aspect = 1.78;

float hash(float n) {
	return fract(sin(n * 127.1) * 43758.5453);
}

float noise(float x) {
	float i = floor(x);
	float f = fract(x);
	return mix(hash(i), hash(i + 1.0), f * f * (3.0 - 2.0 * f));
}

float ridge(float x) {
	float sum = 0.0;
	float gain = 0.5;
	for (int octave = 0; octave < 5; octave++) {
		sum += noise(x) * gain;
		x = x * 2.03 + 17.0;
		gain *= 0.48;
	}
	return sum;
}

// Saw-toothed conifer tops for the nearest ridges.
float treeline(float x, float density) {
	float cell = x * density;
	float id = floor(cell);
	float peak = 1.0 - abs(fract(cell) - 0.5) * 2.0;
	return peak * (0.35 + 0.65 * hash(id));
}

void fragment() {
	vec2 p = vec2(UV.x * aspect, 1.0 - UV.y);
	vec3 sky = mix(vec3(0.70, 0.76, 0.78), vec3(0.24, 0.36, 0.45), smoothstep(0.35, 1.0, p.y));
	vec3 tint = sky + vec3(0.20, 0.13, 0.05) * exp(-6.0 * length(p - vec2(aspect * 0.72, 0.62)));
	for (int layer = 0; layer < 6; layer++) {
		float depth = float(layer) / 5.0;
		float x = p.x * mix(1.1, 1.7, depth) + float(layer) * 9.37 + TIME * 0.0015 * (1.0 + depth * 2.0);
		float height = mix(0.60, 0.02, depth) + (ridge(x * 1.4) - 0.5) * mix(0.22, 0.30, depth);
		height += treeline(x, mix(150.0, 34.0, depth)) * mix(0.0, 0.055, depth * depth);
		float inside = smoothstep(-0.0012, 0.0012, height - p.y);
		vec3 rock = mix(vec3(0.50, 0.60, 0.65), vec3(0.030, 0.070, 0.075), pow(depth, 0.75));
		float mist = smoothstep(0.0, 0.32, height - p.y) * (1.0 - depth * 0.75);
		tint = mix(tint, mix(rock, vec3(0.66, 0.73, 0.75), mist * 0.55), inside);
	}
	COLOR = vec4(tint, 1.0);
}
