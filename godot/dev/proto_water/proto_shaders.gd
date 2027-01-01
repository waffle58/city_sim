extends RefCounted
## The game's own water shaders with a few lines changed, so that the prototype shows their real look.

const OPEN := "res://world/water/water_open.gdshader"
const RIVER := "res://world/water/water_river.gdshader"
const COMMON := ['#include "water_common.gdshaderinc"', '#include "res://world/water/water_common.gdshaderinc"']


static func _patch(path: String, changes: Array) -> Shader:
	var code: String = (load(path) as Shader).code
	for change: Array in [COMMON] + changes:
		if code.count(change[0]) != 1:
			push_error("prototype: %s no longer holds: %s" % [path, change[0]])
		code = code.replace(change[0], change[1])
	var shader := Shader.new()
	shader.code = code
	return shader


## A level sheet whose height moves, hidden where the water has not got to yet.
static func lake() -> Shader:
	return _patch(OPEN, [
		["const float CYCLE = 6.0;", """const float CYCLE = 6.0;
uniform sampler2D reach_map : filter_linear, repeat_disable;
uniform vec4 reach_box;
uniform float level_now = 0.0;
uniform float stirred = 0.0;
uniform float shown = 1.0;
// Where a fall comes in: x, z, strength.
uniform vec3 plunge = vec3(0.0);
"""],
		["	world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;", """	world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	world_position.y = level_now;
	VERTEX = (inverse(MODEL_MATRIX) * vec4(world_position, 1.0)).xyz;"""],
		["	// Three sizes of wave.", """	float behind = reach_box.z > 0.0 ? texture(reach_map, (at - reach_box.xy) * reach_box.zw).r : 0.0;
	if (world_position.y < terrain_height(at) || depth < behind) {
		discard;
	}
	// Three sizes of wave."""],
		["	vec3 body = water_body(depth);", """	vec3 body = water_body(depth);
	// Earth in the water while it moves, most at the edge.
	float clouds = broad_noise(at + TIME * 0.7, 260.0);
	body = mix(body, vec3(0.20, 0.21, 0.15), stirred * (0.08 + 0.42 * exp(-depth * 0.7)) * (0.5 + 0.7 * clouds));
	opacity = mix(opacity, 1.0 - exp(-depth * 1.6), stirred * 0.45);"""],
		["	float presence = smoothstep(0.0, 0.12, depth);", """	float presence = smoothstep(0.0, 0.12, depth) * (behind > 0.1 ? smoothstep(behind, behind + 0.25, depth) : 1.0) * shown;
	if (stirred > 0.0) {
		// A thin broken line of froth runs ahead with the edge.
		vec2 froth = foam_picture(lace_at * 1.7 + TIME * 0.02, near_shift, near_blend);
		float torn = broad_noise(at + TIME * 0.5, 90.0);
		float edge = smoothstep(0.0, 0.05, depth) * (1.0 - smoothstep(0.06, 0.35, depth));
		foam = max(foam, stirred * edge * smoothstep(0.35, 0.75, froth.r * 0.7 + torn * 0.5) * 0.6);
		float fall = plunge.z * (1.0 - smoothstep(4.0, 34.0, distance(at, plunge.xy) * (0.7 + 0.6 * torn)));
		foam = max(foam, fall * smoothstep(0.15, 0.6, froth.r * 0.6 + froth.g * 0.4 + fall * 0.35));
	}"""],
	])


## The sea, left out of the trench and the pit until they are full.
static func sea() -> Shader:
	return _patch(OPEN, [
		["const float CYCLE = 6.0;", """const float CYCLE = 6.0;
uniform vec4 dry_line;
uniform vec3 dry_pit;
uniform float dry = 1.0;
"""],
		["	// Three sizes of wave.", """	vec2 dry_way = dry_line.zw - dry_line.xy;
	vec2 dry_from = at - dry_line.xy;
	float dry_along = dot(dry_from, dry_way) / dot(dry_way, dry_way);
	bool kept_dry = distance(at, dry_pit.xy) < dry_pit.z
		|| (dry_along > 0.0 && dry_along < 1.0 && length(dry_from - dry_way * dry_along) < 32.0);
	if (kept_dry && dry >= 1.0) {
		discard;
	}
	// Three sizes of wave."""],
		["	float presence = smoothstep(0.0, 0.12, depth);", "	float presence = smoothstep(0.0, 0.12, depth) * (kept_dry ? 1.0 - dry : 1.0);"],
		["		foam = surf * surf_foam(", "		foam = (kept_dry ? 0.1 : surf) * surf_foam("],
	])


## A stream of water down the trench with a front. UV2 = bed here and 2 m further on.
static func ribbon() -> Shader:
	return _patch(RIVER, [
		["const float CYCLE = 5.0;", """const float CYCLE = 5.0;
uniform float front = 0.0;
uniform float lip = 100.0;
uniform float basin = 0.0;
uniform float sea = 500.0;
uniform float shown = 1.0;
uniform float run_speed = 5.0;
varying float drowned;

float surface(float d, float bed) {
	// Full at the sea, lower towards the edge of the pit, thin and fast down its side.
	float backed_up = smoothstep(sea - 3.2, sea, basin);
	float channel = sea - 1.3 * pow(clamp(d / lip, 0.0, 1.0), 2.0) * (1.0 - backed_up) - bed;
	float deep = mix(max(channel, 0.0), 0.8, smoothstep(lip - 4.0, lip + 8.0, d));
	deep *= sqrt(clamp((front - d) / 55.0, 0.0, 1.0));
	float y = d < front ? bed + deep : bed - 1.5;
	return d < lip + 2.0 && d < front ? max(y, basin) : y;
}
"""],
		["	world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;", """	VERTEX.y = surface(UV.y, UV2.x);
	drowned = smoothstep(sea - 3.2, sea - 0.2, basin);
	world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;"""],
		["	flow_direction = (MODEL_MATRIX * vec4(TANGENT, 0.0)).xyz;",
			"	flow_direction = (MODEL_MATRIX * vec4(TANGENT, 0.0)).xyz;\n	flow_direction.y = (min(UV2.y, UV2.x) - UV2.x) * 0.5 * smoothstep(lip - 8.0, lip, UV.y);"],
		["	float speed = COLOR.r * 4.0 * (1.0 - 0.7 * off * off);", "	float speed = run_speed * (1.0 - 0.7 * off * off) * (1.0 - drowned);"],
		["	float drift = speed * CYCLE;", "	float drift = run_speed * (1.0 - 0.7 * off * off) * CYCLE;"],
		["	float foam = rough_water * smoothstep(0.5 - 0.4 * rough_water, 0.8, lace) * 0.85;", """	float foam = rough_water * smoothstep(0.5 - 0.4 * rough_water, 0.8, lace) * 0.85;
	// The head of the front tumbles.
	float torn = broad_noise(world_position.xz + TIME * 3.0, 70.0);
	float head = 1.0 - smoothstep(2.0, 26.0, (front - UV.y) * (0.6 + 0.8 * torn));
	foam = max(foam, head * smoothstep(0.1, 0.55, lace * 0.7 + torn * 0.4));
	foam *= 1.0 - drowned;"""],
		["	float presence = smoothstep(0.0, 0.1, depth) * smoothstep(0.0, 0.25, bank);", "	float presence = smoothstep(0.0, 0.1, drawn) * smoothstep(0.0, 0.25, bank) * shown;"],
		["	ALBEDO = water_body(depth) * (1.0 - foam)", "	ALBEDO = mix(water_body(depth), vec3(0.20, 0.21, 0.15), 0.35 * (1.0 - drowned)) * (1.0 - foam)"],
	])


const TREES := "res://world/vegetation/"
const TREE_PARTS := "res://assets/vegetation/materials/"
const FLOOD := """
uniform sampler2D flood_map : filter_linear, repeat_disable;
uniform vec4 flood_box = vec4(0.0);
// The level now, at the end and at the start; no trees stand below the start.
uniform vec3 flood = vec3(-1.0e6, 0.0, -1.0e6);

// 0 for a tree on dry ground, 1 once the water is done with it.
float drowned(vec3 foot) {
	vec2 uv = (foot.xz - flood_box.xy) * flood_box.zw;
	if (flood_box.z <= 0.0 || foot.y >= flood.x || any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) {
		return 0.0;
	}
	float behind = textureLod(flood_map, uv, 0.0).r;
	if (foot.y + behind < flood.z) {
		return 1.0;
	}
	return clamp((flood.x - foot.y - behind) / clamp(flood.y - foot.y - behind, 0.1, 4.0), 0.0, 1.0);
}

// Falls sideways to the eye, each at its own moment, and then goes under.
vec3 topple(vec3 offset, vec3 foot, vec3 eye, float height, float gone) {
	if (gone <= 0.0) {
		return offset;
	}
	float own = fract(sin(dot(foot.xz, vec2(12.9898, 78.233))) * 43758.5453);
	float begin = 0.05 + 0.4 * own;
	float turned = smoothstep(begin, begin + 0.25, gone) * 1.45 * (own * 7.0 - floor(own * 7.0) < 0.5 ? -1.0 : 1.0);
	vec3 axis = normalize(vec3(foot.x - eye.x, 0.0, foot.z - eye.z + 0.001));
	offset = offset * cos(turned) + cross(axis, offset) * sin(turned) + axis * dot(axis, offset) * (1.0 - cos(turned));
	offset.y -= smoothstep(0.55, 0.95, gone) * height * 0.25;
	return offset;
}
"""


## The game's tree shaders, in which trees stand until the water reaches them.
static func tree(file: String) -> Shader:
	var changes := {
		"tree_near": ["tree_mesh", "		vec3 world = origin + offset;", "		vec3 world = origin + topple(offset, origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz, length(MODEL_MATRIX[1].xyz), gone);"],
		"tree_far": ["tree_impostor", "		vec3 world = centre + turn * (corner * scale);", "		vec3 world = origin + topple(centre - origin + turn * (corner * scale), origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz, height, gone);"],
	}
	changes["tree_near_shade"] = changes["tree_near"]
	var code: String = (load(TREES + file + ".gdshader") as Shader).code
	var steps: Array = []
	if changes.has(file):
		var change: Array = changes[file]
		var part: String = TREE_PARTS + change[0] + ".gdshaderinc"
		var text: String = (load(part) as ShaderInclude).code
		for near: String in ["foliage_common", "impostor_frames", "impostor_hull"]:
			text = text.replace('#include "%s.gdshaderinc"' % near, '#include "%s%s.gdshaderinc"' % [TREE_PARTS, near])
		steps = [
			['#include "%s"' % part, text],
			["void vertex() {", FLOOD + "\nvoid vertex() {"],
			["	if (v_fade.x <= 0.0 || v_fade.y <= 0.0) {" if file == "tree_far" else "	if (grown <= 0.0 || v_fade.x <= 0.0 || v_fade.y <= 0.0) {",
				"	float gone = drowned(origin);\n	if (gone >= 1.0 || v_fade.x <= 0.0 || v_fade.y <= 0.0) {"],
			[change[1], change[2]],
		]
	elif file == "tree_far_shade":
		steps = [["void vertex() {", FLOOD + "\nvoid vertex() {"], ["	if (spare || ", "	if (drowned(origin) > 0.5 || spare || "]]
	else:
		steps = [["void vertex() {", FLOOD + "\nvoid vertex() {"], ["	if (strength <= 0.0) {", "	if (strength <= 0.0 || drowned(origin) > 0.0) {"]]
	for step: Array in steps:
		if code.count(step[0]) != 1:
			push_error("prototype: %s no longer holds: %s" % [file, step[0]])
		code = code.replace(step[0], step[1])
	var shader := Shader.new()
	shader.code = code
	return shader
