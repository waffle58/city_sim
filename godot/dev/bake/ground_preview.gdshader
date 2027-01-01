shader_type spatial;
// Inspection only: one layer of a ground array on a flat square.
uniform sampler2DArray surface : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2DArray detail : filter_linear_mipmap_anisotropic, repeat_enable;
uniform int layer;
uniform float tile = 4.0;
varying vec2 v_world;

void vertex() {
	v_world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

void fragment() {
	vec3 at = vec3(v_world / tile, float(layer));
	vec4 d = texture(detail, at);
	vec2 n = d.rg * 2.0 - 1.0;
	ALBEDO = texture(surface, at).rgb;
	NORMAL = normalize(mat3(VIEW_MATRIX) * vec3(n.x, sqrt(max(1.0 - dot(n, n), 0.0)), -n.y));
	ROUGHNESS = d.b;
	AO = d.a;
}
