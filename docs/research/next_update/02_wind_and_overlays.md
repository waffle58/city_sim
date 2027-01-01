# Wind and map layers (info views)

**seen** = read on page or search snippet; **inferred** = unverified.

## Current game (read in repo)
- `godot/ui/views/wind_view.gd`: overlay "wind" draws arrows with one constant direction (`sky.WIND_TOWARD`), no speed, legend "Arrows point downwind" (seen). So even when working it carries little information (inferred).
- `godot/dev/tests/layout_test.gd` lists six overlays: topography, slope, road_grade, wind, water_flow, water_depth (seen). Whether "wind layers not working" means this view or foliage/water wind effects: unverified; ask the owner.

## Games
| Finding | Source | Mark |
|---|---|---|
| CS2 wind: direction and speed shown in Electricity and Air Pollution info views and when a turbine is selected | https://www.gameskinny.com/tips/cities-skylines-2-how-to-use-wind-turbines/ | seen (snippet) |
| CS2 turbine placement shows predicted output live under the cursor; low wind warns but does not block | https://www.paradoxinteractive.com/games/cities-skylines-ii/features/electricity-water | seen (snippet) |
| CS1 info views: recolour the map per topic with a side legend panel; opening a related tool opens its view | https://forum.paradoxplaza.com/forum/developer-diary/cities-skylines-dev-diary-9-info-views.833752/ ; https://www.gamepressure.com/citiesskylines/information-panel/za7595 | inferred (pages not read) |
| CS1/TM:PE traffic routes view: click a road or building to draw its routes, filter classes in the legend | https://github.com/krzychu124/Cities-Skylines-Traffic-Manager-President-Edition/wiki/Traffic-Routes-Info-View | seen (snippet) |
| CS dims the terrain to near monochrome under an info view so data colours read | memory | inferred, unverified |

## Fast ways to draw it
| Technique | Source | Mark |
|---|---|---|
| Wind-map method: velocity packed in an image (R=x, G=y); particles advected and drawn with fading trails; CPU version about 5k particles, GPU state-texture version up to 1M | https://blog.mapbox.com/how-i-built-a-wind-map-with-webgl-b63022b5537f | seen (snippet) |
| Flow maps for water direction: same velocity texture drives the water shader | https://advances.realtimerendering.com/s2010/Vlachos-Waterflow(SIGGRAPH%202010%20Advanced%20RealTime%20Rendering%20Course).pdf | seen (snippet) |
| Godot: keep one ImageTexture and call `update()`; recreate only if a consumer ignores it | https://forum.godotengine.org/t/setting-pixels-on-image-texture-at-runtime/63214 | seen (snippet) |

## Proposal for the roadmap (inferred)
- One overlay framework: a single low-res data texture over the map (e.g. 512x512) sampled by the terrain shader, plus a legend with min/max and units and a cursor readout. No per-overlay meshes.
- Wind: speed field from terrain (faster on ridges and open water, sheltered in valleys and behind forest), computed once per terrain edit off the main thread; streaks or animated arrows in one MultiMesh or GPUParticles, world-anchored, density by camera height, capped.
- Water flow: animated arrows/streaks only on water, length/colour by speed. Same draw path as wind.
- Gameplay wind: same field drives tree sway, water ripples, and later smoke and turbines.
- Done when: each overlay visibly changes the screen in a capture test (pixel difference against off), costs under 1 ms GPU and 0 ms main thread at steady state on the RX 580, survives new/load city, and switching off restores the frame exactly.
