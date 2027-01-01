extends RefCounted
## Paved surfaces and painted markings. SURFACE and DETAIL use the same channels as the ground arrays.

const ROAD_TABLE := preload("res://assets/roads/road_table.gd")
const LAYERS := ROAD_TABLE.LAYERS
const SURFACE := "res://assets/roads/road_surface.res"
const DETAIL := "res://assets/roads/road_detail.res"

enum {ASPHALT_FRESH, ASPHALT_WORN, CONCRETE}

## Red channel is paint coverage with wear. Arrows point towards v = 0. CROSSWALK repeats along u every 4 bars.
## Plain lines are better drawn from road UVs; use STOP_LINE for its wear pattern.
const MARKINGS := "res://assets/roads/markings.res"
enum {ARROW_AHEAD, ARROW_LEFT, ARROW_RIGHT, ARROW_AHEAD_LEFT, ARROW_AHEAD_RIGHT, CROSSWALK, STOP_LINE, YIELD_LINE}
