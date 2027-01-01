# UI role notes (2027-01-01)
Owns godot/ui, godot/app. Rules: docs/UI_DESIGN.md.

Done: menus, toolbar, full road type editor, statistics strip, overlay menu, camera frames the start area
(`main.gd` `_place_camera`, `bridge.get_start_area()`). menu, flow, layout tests passed at their last run.
Registry: godot/ui/ui_registry.gd (autoload), godot/app/modules.gd, godot/ui/overlay_menu.gd. Add features as modules.
Open: redo (no terrain redo in bridge), drag-resize cross-section, live road preview, favourites/recent,
settings-page registry, edge lines, median, views toolbar (topo, debug paths, wind, water flow),
lake tool button, road-tool modules (slope smoothing, roundabout, lane rules) once mechanics provides calls.
Pitfalls: a failed build from another lane leaves a stale DLL (e.g. get_lake_surface errors): rebuild.
menu_test failed two click checks once, then passed on reruns.
