shader_type spatial;
render_mode specular_disabled;
// Inspection only: the canopy texture on a raised plane.
#include "res://assets/vegetation/materials/canopy.gdshaderinc"

uniform float raise = 40.0;
varying vec2 v_world;
varying float v_open;

void vertex() {
	v_world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
	VERTEX.y += raise * textureLod(canopy_albedo, vec3(v_world / 256.0, 0.0), 2.0).a;
}

void fragment() {
	Canopy c = canopy_sample(v_world, vec4(0.58, 0.69, 0.75, 0.0), 40.0, 0.5, 0.5);
	ALBEDO = c.albedo;
	NORMAL = normalize(mat3(VIEW_MATRIX) * c.normal);
	v_open = c.open;
	ROUGHNESS = 1.0;
}

void light() {
	DIFFUSE_LIGHT += canopy_diffuse(NORMAL, LIGHT, VIEW, v_open) * ATTENUATION * LIGHT_COLOR / PI;
}
