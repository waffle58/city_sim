shader_type canvas_item;
// Frosted panel: the blurred screen under a dark tint, with a soft lit edge.

uniform sampler2D screen : hint_screen_texture, filter_linear_mipmap;
uniform vec2 size = vec2(100.0);
uniform float radius = 14.0;
// Never below 0.65, so text stays readable over snow and sky.
uniform float tint : hint_range(0.65, 1.0) = 0.74;

varying vec2 local;

void vertex() {
	local = VERTEX;
}

void fragment() {
	vec2 half_size = size * 0.5;
	float r = min(radius, min(half_size.x, half_size.y));
	vec2 q = abs(local - half_size) - half_size + r;
	float edge = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
	vec2 step_uv = SCREEN_PIXEL_SIZE * 5.0;
	vec3 under = vec3(0.0);
	for (int corner = 0; corner < 4; corner++) {
		vec2 away = vec2(corner % 2 == 0 ? -1.0 : 1.0, corner < 2 ? -1.0 : 1.0);
		under += textureLod(screen, SCREEN_UV + away * step_uv, 3.0).rgb;
	}
	vec3 glass = mix(under * 0.25, vec3(0.085, 0.108, 0.128), tint);
	// Light from above: the rim is brightest along the top.
	float lit = mix(0.16, 0.035, clamp(local.y / max(size.y, 1.0), 0.0, 1.0));
	glass += lit * smoothstep(-1.8, -0.4, edge) + lit * 0.18 * smoothstep(-9.0, 0.0, edge);
	COLOR = vec4(glass, clamp(0.5 - edge, 0.0, 1.0) * COLOR.a);
}
