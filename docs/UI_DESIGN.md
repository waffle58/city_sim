# UI design

Binding for everyone who touches `godot/ui/`, `godot/tools/` or `godot/app/`. Decided by the project owner on 2026-12-31.

The model is a city builder's interface: toolbars, menus and statistics that are one or two clicks away. Never "press this key to do that".

## Rules

1. **Everything works with the mouse alone.** Each action has a visible button, slider, tab or card. Shortcuts are a bonus and appear only in tooltips and in Settings > Controls.
2. **No key names in hints or section titles.** A hint says what to do next with the pointer ("Click to finish the curve"). If a hint needs a key to explain an action, that action is missing a control: add it.
3. **Two clicks at most** from the main screen to any tool, road type, map overlay or statistic.
4. **Show, do not describe.** Cards with pictures for anything placeable, icons with labels for categories, colours and a legend for overlays.
5. **Stay out of the way.** The centre of the screen belongs to the city. Panels open from the edges, one options panel at a time, and close with a visible X.
6. **Say why.** A blocked action names the reason and the limit at the pointer ("Too steep: 14%, limit 12%"), never only a red colour.
7. **Modular.** A feature adds its own button, panel, overlay or statistic without editing `game_ui.gd`.

## Screen layout

| Place | Contents |
|---|---|
| Left edge, centred | Slim vertical tool rail (44 px buttons with a small caption): build tools, bulldoze, photo camera, map views, menu. Dividers separate groups. The views list opens beside it |
| Top centre | City name, date and time, speed |
| Top right | Small figures box: population with its change today, money, demand (R, C, I). Dashes until simulated |
| Below the top bar | Undo and Redo bubble, shown only while a tool is open (anything but Select). Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z work at any time |
| Bottom, right of the rail | The active tool's options: mode, snapping, sliders, then cards grouped in tabs |
| Left, beside the rail | Side panels such as the road type editor |
| Right edge | Inspector for the selected thing, with its actions |
| At the pointer | Short readout while placing: length, angle, grade, height |

## Look

Decided 2027-01-01: calm, small, quiet.

* Panels are clear frosted glass (`Kit.glass`, `ui/glass.gdshader`): strong blur, very low tint, bright thin rim, top sheen, slight refraction at the edges, 14 px corners. The world must show through as soft shapes and colour; readability comes from dimming only bright ground and a soft dark outline on text, never from heavy tint. Glass goes on the outermost panel only and is never stacked; buttons and cards on it are plain fills. Pause menu and popups stay solid.
* One muted teal accent, slate surfaces, no saturated blue and no hard borders.
* Body text 14 px, captions 10 to 12 px, rail icons 22 px.
* No large counters. Icons are our own (`ui/icons/SOURCES.md`).

Developer tools stay in the developer overlay, opened from Settings > Developer as well as by its shortcut.

## Modules

`godot/ui/ui_registry.gd` (autoload `UiRegistry`) holds four lists. `game_ui.gd` only lays out what is registered and listens to `changed`.

```
add_tool(id, {icon, title, tooltip, order, group, options_panel, action})
add_overlay(id, {icon, title, legend: [[Color, text], ..], set_active: Callable, combines: bool})
add_stat(id, {icon, title, order, value: Callable -> String, trend: Callable -> float, widget: Callable -> Control})
add_settings_page(id, {title, order, panel})
```

Each feature registers itself from its own `*_module.gd`, listed once in `godot/app/modules.gd`. Removing a line there removes the feature cleanly. A test registers a dummy tool, overlay and statistic and checks that they appear, work by mouse, and disappear.

Statistics read cheap values about four times a second, never every frame. Nothing shows a made-up number: what the simulation does not provide shows a dash.

## Road types: the signature feature

Unmodded Cities games offer a fixed list of roads. Here every road is a cross-section the player can shape. The editor must never offer less than the bridge does:

* Create, **edit in place** (every road of that type updates), **duplicate**, rename, delete when unused. Saving a change to a type in use asks "update all roads" or "save as new".
* **Each side separately**: sidewalk, shoulder, lanes. A "mirror sides" switch is on by default, so simple roads stay simple.
* Lane width, direction, speed, category, surface, curb height and width, centre, lane and edge line style and colour, terrain blend width, height offset.
* A wide drawn cross-section is the main control: drag an edge to resize a part, click a part to edit it, with sizes written on it. Number fields mirror it.
* Live preview on a real stretch of road, and limits explained in words.
* Road types are grouped by category in tabs, with favourites and recently used first.

Next, once the road mesh supports them: an ordered list of strips (drive, bus, bike, parking, tram, median, planting, sidewalk) instead of fixed fields; sharing a road type as a small file; junction shape per corner.

## Checks before a UI change is done

* Driven by mouse events only, a test can reach every tool, road type field, overlay and statistic.
* A search finds no key names in hints, labels or section titles.
* Screenshots at 1280x720, 1920x1080, 3440x1440 and 3840x2160 show no overlap or cut-off text.
