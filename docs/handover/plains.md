# Grass plains: softer detail levels, less clutter

**Done (uncommitted):**

* `scatter.gd`: `RULES` have a `field` density. Fields get almost no logs or stumps, few ferns and salal; boulders only in
  groups, in 3 % of the 32 m cells (`group`). `_logged()` tells a clearcut from a field by how green the map picture is
  (`LOGGED_GREEN`): about 82 % at `clearcut_ground`, 5 to 24 % at the field views. Felled ground keeps its stumps. Flat low
  river banks count as field, not beach. The order of random calls is unchanged.
* `meadow.gdshader`: the backs of cards were lit from below, which made half the tufts dark; fixed. Tufts take the ground's
  colour with distance. They thin out over 7-32 m and 24-115 m (`FIELDS` in `meadow.gd`) and dissolve instead of a hard cut.
* `terrain_cover.gdshaderinc`: `cover_soil()` and `cover_shade()`, the ground's colour rules.
* Sheets in `docs/planning/plains/`: `after_14h.jpg` (before and after), `after_18h.jpg` (after only: plains_low,
  plains_field, beach_hobuck, forest_floor).

GPU ms at 14:00, before -> after: eye 5.86 -> 6.91, low 6.45 -> 7.47, mid 6.82 -> 7.76, field 5.90 -> 6.48, far 6.96 -> 6.88,
clearcut_ground 5.17 -> 6.01. Lowest 107 fps.

**Next:**

1. `terrain.gdshader` still has its own copy of `cover_soil()` and `cover_shade()`; call them there once its other edits land.
2. Forest debris is not checked: the `forest_floor` view now looks at a meadow. Beach drift still shows, but there is no
   before picture to compare.
3. About a quarter of `plains_field` still counts as logged, so an odd log or stump can appear. Tune `LOGGED_GREEN`.
4. Near tufts are a little yellower than the ground at 14:00 and darker at 18:00 (`plains_low`); `own` and the root
   darkening in `meadow.gdshader` set it.

**Check:** `DEV_TIMEOUT=400 tools/dev.sh godot res://dev/bench.tscn -- --label=plains_after --no-fly --seconds=2
--weather=clear --time=14 --views=plains_eye,plains_low,plains_mid,plains_field,plains_far,clearcut_ground`
