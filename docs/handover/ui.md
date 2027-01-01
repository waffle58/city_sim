# UI role notes (2027-01-01)
Owns godot/ui, godot/app. Rules: docs/UI_DESIGN.md.

Done: menus, toolbar, full road type editor, statistics strip, overlay menu, camera frames the start area
(`main.gd` `_place_camera`, `bridge.get_start_area()`). menu, flow, layout tests passed at their last run.
Registry: godot/ui/ui_registry.gd (autoload), godot/app/modules.gd, godot/ui/overlay_menu.gd. Add features as modules.
Done 2027-01-01: toolbar, Undo and Views buttons have captions; map views are modules in godot/ui/views
(topography, contours, slope, wind, water flow; arrows via arrow_field.gd); pointer readout hides over buttons.
ground_overlay marches the terrain heightmap for contours, topography and slope, so plants do not bend them.
layout_test covers the lake panel and each view.
Open: redo (no terrain redo in bridge), drag-resize cross-section, live road preview, favourites/recent,
settings-page registry, edge lines, median, debug paths, close X on tool panels,
road-tool modules (slope smoothing, roundabout, lane rules) once mechanics provides calls.
Pitfalls: a failed build from another lane leaves a stale DLL (e.g. get_lake_surface errors): rebuild.
menu_test failed two click checks once, then passed on reruns.
Done later 2027-01-01: "Sun shafts" toggle (Quality.god_rays) in settings; road grade and water depth views
(views/road_grade_view.gd, water_depth_view.gd), from the terrain heightmap. Road grade is drawn once on
toggle (roads built while it is on need a re-toggle) and reads bridges and tunnels as ground grade.
Water depth dots are not yet seen over water (the test world is dry). layout_test passed, no flaky clicks.

Photo camera (toolbar "Photo"): ui/photo/photo_mode.gd, tools/free_camera.gd; toolbar entries may now have an
"action" instead of a tool. Changes only camera, Environment, `main.fixed_hour` and `Quality.weather` (unsaved);
all restored on leaving. Covered by layout_test (`_check_photo`). Pictures go to user://screenshots.
Underwater view not yet seen (test world is dry). Active map views stay visible in photo mode.
Wanted from graphics (photo mode does not touch their files):
* Darker nights only lowers ambient and exposure, so moon and lamps dim with it: a sky.gd night factor for
  moonlight and night sky, separate from street lamps, would give true dark nights.
* It reads `sky._to_sun`: please keep it or give a `night_amount()` method.
* Optional: cloud cover and wind values settable apart from the three weather presets.

Redesign 2027-01-01 (docs/UI_DESIGN.md "Look"): left tool rail, glass panels, figures box, undo/redo bubble.
Redo lives in tools/tool_manager.gd: road edits from a snapshot taken at undo; terrain repaints recorded
slices; lakes pass their own redo. Another road graph change voids road redo. No Rust change needed.
Replaces the notes above about a bottom toolbar and missing redo. Unmeasured: glass GPU cost.
