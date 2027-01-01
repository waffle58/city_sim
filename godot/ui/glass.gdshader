shader_type canvas_item;
// Frosted panel: the blurred screen under a dark tint, with a soft lit edge.

uniform sampler2D screen : hint_screen_texture, filter_linear_mipmap;
uniform vec2 size = vec2(100.0);
uniform float radius = 14.0;
// Low on purpose: the world shows through. Bright ground is dimmed below instead.
uniform float tint : hint_range(0.0, 1.0) = 0.14;

varying vec2 local;

void vertex() {
	local = VERTEX;
}

void fragment() {
	vec2 half_size = size * 0.5;
	float r = min(radius, min(half_size.x, half_size.y));
	vec2 from_centre = local - half_size;
	vec2 q = abs(from_centre) - half_size + r;
	float edge = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
	// The outline bends what is behind it, like the rim of a lens.
	vec2 out_of = q.x > q.y ? vec2(sign(from_centre.x), 0.0) : vec2(0.0, sign(from_centre.y));
	if (min(q.x, q.y) > 0.0) {
		out_of = normalize(q) * sign(from_centre);
	}
	float band = smoothstep(-12.0, 0.0, edge);
	vec2 uv = SCREEN_UV - out_of * band * band * 16.0 * SCREEN_PIXEL_SIZE;
	// A spiral of taps on a small mip: soft enough to frost, tight enough that
	// shapes behind still show.
	vec3 under = vec3(0.0);
	for (int i = 0; i < 16; i++) {
		float angle = float(i) * 2.399963;
		float reach = 15.0 * sqrt((float(i) + 0.5) / 16.0);
		under += textureLod(screen, uv + vec2(cos(angle), sin(angle)) * reach * SCREEN_PIXEL_SIZE, 2.2).rgb;
	}
	under /= 16.0;
	float lum = dot(under, vec3(0.299, 0.587, 0.114));
	vec3 glass = max(mix(vec3(lum), under, 1.35), 0.0);
	// White text must stay readable: dim only what is bright, lift what is dark.
	glass *= mix(1.0, 0.56, smoothstep(0.32, 0.85, lum));
	glass = mix(glass, vec3(0.10, 0.15, 0.20), tint);
	glass += 0.055 * (1.0 - smoothstep(0.1, 0.5, lum));
	float down = clamp(local.y / max(size.y, 1.0), 0.0, 1.0);
	// Sheen from above, a thin bright rim and a faint glow inside it.
	glass += 0.07 * (1.0 - smoothstep(0.0, 0.35, down));
	float rim = smoothstep(-2.0, -0.6, edge);
	glass = mix(glass, vec3(0.94, 0.97, 1.0), rim * mix(0.62, 0.26, down));
	glass += 0.05 * band * band;
	COLOR = vec4(glass, clamp(0.5 - edge, 0.0, 1.0) * COLOR.a);
}
