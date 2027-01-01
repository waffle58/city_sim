# Road editors compared

Collected 2026-12-31. Every tool found where a user can set a road cross-section or shape a junction.
"Not stated" means the source does not say. It does not mean "no".

## Cross-sections

| Tool | What can be edited | Per-side control | Live update | Sharing | Limits |
|---|---|---|---|---|---|
| **BeamNG Road Architect** ([docs](https://documentation.beamng.com/world_editor/tools/road_architect/profile_editing)) | Lane type (drive, shoulder, sidewalk, island), width, height | Yes. Separate left and right lists. | Yes, on a sample road | Save and load as `.json` | One profile per road; the lane count cannot change along it. City roads: no shoulders or islands. Highways: no sidewalks, middle island required. [Edit and render are separate modes](https://documentation.beamng.com/world_editor/tools/road_architect/introduction). |
| **CityEngine Street Designer** ([edit lanes](https://doc.arcgis.com/en/cityengine/latest/help/street-designer-edit-lanes.htm), [lane settings](https://doc.arcgis.com/en/cityengine/2025.1/help/street-lane-parameters.htm), [saved streets](https://doc.arcgis.com/en/cityengine/latest/help/street-designer-street-configuration.htm)) | Add, remove, move, copy lanes; width; direction; roadbed or sidewalk | Yes. Lanes can be dropped on either side. Sidewalks carry a left or right tag. | Dragged on the street itself | Gallery of saved streets inside the scene. Sharing is not covered on that page. | Professional tool, not a game. Detail comes from rule files. |
| **Junxions** ([80 Level](https://80.lv/articles/use-real-world-maps-in-this-city-builder-about-traffic-engineering), [store](https://store.steampowered.com/app/1447250/)) | Surfaces, width, direction, props, speed limit, vehicle limits, painted lines | Not stated | Not stated | Not stated | Not released; the store says 2027 |
| **Skylines 2 Road Builder mod** ([PCGamesN](https://www.pcgamesn.com/cities-skylines-2/road-builder); [Nexus page](https://nexusmods.com/citiesskylines2/mods/146), from search summary only) | Assemble roads from existing lane and transit parts | Not stated | PCGamesN says designs are made in real time in the game | Others can load a save with custom roads if they have the mod | Uses existing lanes; the page says less freedom than the Skylines 1 version |
| **Skylines 2 without mods** ([Detailer's Patch 2](https://www.paradoxinteractive.com/games/cities-skylines-ii/news/detailers-patch-2)) | Choose from ready-made roads. Five uneven ones were added in December 2024. | Only as the ready-made uneven roads | Not applicable | Not applicable | No cross-section editor found |
| **Skylines 1 Road Editor** ([wiki copy](https://wiki.biligame.com/csl/Road_Editor)) | Lane position, width, height, speed, direction, type; props; models; each height level on its own | Yes, by lane position | Not stated | Not covered on that page | Made for asset authors. Widths under 8 cause trouble. Five height versions are edited separately. Page checked only to version 1.12. |
| **SimCity 4 NAM** ([widening](https://www.sc4nam.com/docs/feature-guides/network-widening-mod/), [highways](https://www.sc4nam.com/docs/feature-guides/realhighway/)) | Choose among 13 city road types and highways of 2 to 12 lanes | One uneven city road (ARD-3). Uneven highways can be pieced together. | Not applicable | The mod itself | Fixed types on a tile grid |
| **Transport Fever 3** ([developer blog](https://www.transportfever3.com/news/dev-blog-episode-3-infrastructure/)) | Lanes split and merge along a road; bus and tram lanes in the centre, one side or apart; trees and noise walls | Yes, for transit lanes | Previews while building | Mods can add scripted lanes | No strip-by-strip section editor found. Sources are mostly the developer. |
| **Streetmix** ([change log](https://docs.streetmix.net/user-guide/changelog)) | Strips in any order, width down to 0.05 m steps, some kerb heights | Yes, it is one ordered list | Yes, as a drawing (our reading) | Share menu; export to 3DStreet | Flat drawing of one section, not a road on land |
| **RoadRunner** ([junction tutorial](https://au.mathworks.com/solutions/automated-driving/roadrunner-tutorial/creating-junctions.html), from search summary) | Road section in a 2D editor; lane type and direction; ready-made road styles | Not confirmed | Not confirmed | Not found | Professional driving-simulation tool |

## Junctions

| Tool | What can be shaped | Limits |
|---|---|---|
| **BeamNG** ([docs](https://documentation.beamng.com/world_editor/tools/road_architect/junction_editing)) | Crossroads, T, Y and roundabout templates; lanes, crossing width, corner radius, tapers, slip roads, sidewalk dips | Cannot be joined to roads until finished, and cannot be edited the same way after. Y angle is within 30 degrees. All roundabout exits share lane count and width. |
| **Junxions** ([80 Level](https://80.lv/articles/use-real-world-maps-in-this-city-builder-about-traffic-engineering)) | Made by the program or by hand: islands, kerbs, crossings, signal phases, right of way, railings, noise walls | Not released |
| **Transport Fever 3** ([blog](https://www.transportfever3.com/news/dev-blog-episode-3-infrastructure/)) | Off-centre roads in any number; lane connections; crossings; turn lanes; signal phases | Corner shape control not mentioned |
| **Node Controller, Skylines 1 mod** ([PC Gamer](https://www.pcgamer.com/perfect-your-cities-skylines-roads-with-the-node-controller-mod/)) | Off-centre entry, sloped junctions, wider transitions, U-turn space, crosswalks | Mod only |
| **Traffic, Skylines 2 mod** ([GitHub](https://github.com/krzychu124/Traffic)) | Lane connections and priorities | Custom connections can be lost when a road changes. Picking a Road Builder road resets them. No roundabout support. |
| **SimCity 4 NAM** ([turn lanes](https://www.sc4nam.com/docs/feature-guides/turning-lanes/)) | Turn lanes, slip lanes, signals by dragging | Right angles only. The page lists 15 unsupported cases. |
| **RoadRunner** ([tutorial](https://au.mathworks.com/solutions/automated-driving/roadrunner-tutorial/creating-junctions.html), from search summary) | Corner radius (5 m by default), corner material | Professional tool |

## Where we stand

Checked in `crates/sim/src/roads.rs` on 2026-12-31. `RoadProfile` already has:
- separate left and right lane counts, sidewalk widths and shoulder widths
- median width, kerb height and width, speed limit, surface, and marking styles and colours

It does not have an order of strips, a width per lane, or bus, bike, parking, tram or planting strips.
So per-side control alone is not unique: BeamNG, CityEngine, Streetmix and the Skylines 1 editor have it too.

**No source here shows a released city builder that does all of these together. That is our opening:**

1. Strips in any order on each side, each with its own width.
2. Edited by dragging on the real road, on real slopes, with undo.
3. A profile that can change along one road, with the taper made for us. BeamNG cannot do this.
4. Junctions made from the lane data, which stay editable. BeamNG locks them. The Skylines 2 mod can lose player settings.
5. Small files for sharing. BeamNG's `.json` shows this is enough.
6. Player settings that survive later edits. Store each against a strip's own id, not its position.

Transport Fever 3 is the closest rival on points 3 and 4. Play it before fixing our junction design.

## Diagrams to look at

The picture folder reached its limit before these were saved. Links only; the first in each row was checked and opens.

| Tool | Links |
|---|---|
| BeamNG | [lane list](https://documentation.beamng.com/world_editor/tools/road_architect/profile_editing/profileEditWindow.png), [preview](https://documentation.beamng.com/world_editor/tools/road_architect/profile_editing/auditionView.png), [crossroads](https://documentation.beamng.com/world_editor/tools/road_architect/junction_editing/crossRoads.png), [roundabout](https://documentation.beamng.com/world_editor/tools/road_architect/junction_editing/roundabout.png), [merge](https://documentation.beamng.com/world_editor/tools/road_architect/junction_editing/urbanMerge.png) |
| CityEngine | [width drag](https://doc.arcgis.com/en/cityengine/latest/help/GUID-1D435A32-11A8-4D0B-8E28-0F487CC4BF04-web.png), [edge handles](https://doc.arcgis.com/en/cityengine/latest/help/GUID-201EF740-CDB9-4D13-9FD1-4BF929ED039C-web.png), [moving a lane](https://doc.arcgis.com/en/cityengine/latest/help/GUID-72862EAA-3C23-482A-8FD6-F8908A92DF78-web.png), [saved streets](https://doc.arcgis.com/en/cityengine/latest/help/GUID-D2ED7E2A-320E-4881-BDC8-DAE8AEEEF57D-web.png) |
| Transport Fever 3 | [junction picture](https://www.transportfever3.com/wp-content/uploads/2026/01/devBlog_3_crossing_lanes_v02.jpg) |
| NAM | [road width family](https://www.sc4nam.com/docs/feature-guides/network-widening-mod/images/nwm-tla-networks.jpg), [slip lanes](https://www.sc4nam.com/docs/feature-guides/turning-lanes/images/ftl-sliplanes.jpg) |
