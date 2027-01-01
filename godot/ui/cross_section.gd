extends Control
## Plan-view strip of a road type: sidewalks, asphalt and lane lines to scale.

const WIDEST := 30.0

var profile := {}
## Write each part's size along the bottom.
var labels := false


func _ready() -> void:
	mouse_filter = MOUSE_FILTER_IGNORE


func _draw() -> void:
	# The editor's drawing fills its width, so every part is big enough to label.
	var scale_x := size.x / (maxf(profile["width"], 10.0) if labels else WIDEST)
	# Very wide roads shrink to fit instead of spilling over.
	scale_x = minf(scale_x, size.x / profile["width"])
	var width: float = profile["width"] * scale_x
	var left := (size.x - width) * 0.5
	var tall := size.y - (22.0 if labels else 0.0)
	var concrete := Color(0.62, 0.63, 0.61)
	draw_rect(Rect2(left, 0, width, tall), concrete)
	var walk_left: float = (profile["left_sidewalk_width"]) * scale_x
	var walk_right: float = (profile["right_sidewalk_width"]) * scale_x
	var road := Rect2(left + walk_left, 0, width - walk_left - walk_right, tall)
	draw_rect(road, Color(0.20, 0.21, 0.22))
	var shoulder: float = profile["left_shoulder_width"] * scale_x
	var lane: float = profile["lane_width"] * scale_x
	var x := road.position.x + shoulder
	var lanes: int = profile["lanes"]
	var centre: int = profile["left_lanes"] if profile["direction"] == "two_way" else -1
	for index in range(1, lanes):
		x += lane
		if index == centre:
			var color := Color(0.95, 0.76, 0.25) if profile["center_marking_color"] == "yellow" else Color.WHITE
			draw_line(Vector2(x, 0), Vector2(x, tall), color, 2.0)
		else:
			draw_dashed_line(Vector2(x, 0), Vector2(x, tall), Color(1, 1, 1, 0.9), 1.5, 7.0)
	if labels:
		_draw_sizes(left, scale_x)


## Sidewalk, shoulder and lane sizes under their parts; parts too narrow stay bare.
func _draw_sizes(left: float, scale_x: float) -> void:
	var parts := [profile["left_sidewalk_width"], profile["left_shoulder_width"]]
	for index in int(profile["lanes"]):
		parts.append(profile["lane_width"])
	parts.append_array([profile["right_shoulder_width"], profile["right_sidewalk_width"]])
	var font := get_theme_default_font()
	var x := left
	for metres: float in parts:
		var span := metres * scale_x
		var text := String.num(metres, 2)
		if span >= font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, 15).x + 2.0:
			draw_string(font, Vector2(x, size.y - 4.0), text, HORIZONTAL_ALIGNMENT_CENTER, span, 15)
			draw_line(Vector2(x, size.y - 22.0), Vector2(x, size.y - 18.0), Color(1, 1, 1, 0.5), 1.0)
		x += span
