# Roads and junctions

**seen** = read on page or search snippet; **inferred** = unverified (memory or reasoning).

## Games and mods
| Finding | Source | Mark |
|---|---|---|
| CS2: grid mode in three clicks (corner, width, length); parallel mode at set offset works with other modes; replace tool; snapping options; slope readout on guides | https://www.paradoxinteractive.com/games/cities-skylines-ii/features/road-tools | seen |
| CS2: junctions form automatically; premade intersections and highway transition pieces drop onto empty land or existing roads; roundabouts placed on an intersection, 4 sizes, adapt to lanes | same | seen |
| CS2 tool set also has straight, simple curve, complex curve, continuous modes, and toggleable snaps (geometry, cell length, 90 degree, guidelines, building sides, zone grid) | snap names: https://steamcommunity.com/app/949230/discussions/0/4328601129273074437 and sibling threads; mode names memory | snaps seen (snippet), modes inferred |
| Complaints: grids fracture when snapping is off-axis; players turn individual snaps off; highway premades hard to align (2023-24 threads) | https://steamcommunity.com/app/949230/discussions/0/3937895062998876459 | seen (snippet, thread mapping unverified) |
| Node Controller Renewal: sloped junctions, offset joins, crosswalk and U-turn control, bigger junction at sharp angles | https://steamcommunity.com/sharedfiles/filedetails/comments/2560782729 ; https://www.pcgamer.com/perfect-your-cities-skylines-roads-with-the-node-controller-mod/ | seen (snippet) |
| Roundabout Builder: one click on a node, clears and snaps roads, any radius, reverse direction | https://steamcommunity.com/sharedfiles/filedetails/?id=1625704117 (id inferred) | seen (snippet) |
| Intersection Marking Tool: editable lines, styles, presets, copy/paste between junctions | https://steamcommunity.com/sharedfiles/filedetails/changelog/2140418403 | seen (snippet) |
| Traffic mod (CS2 successor to TM:PE): lane connector, click source then target lane circle | https://github.com/krzychu124/Traffic | seen (snippet) |
| Move It (drag any node/segment), Network Multitool (add/remove nodes), Precision Engineering (angles, distances) | https://steamcommunity.com/sharedfiles/filedetails/?id=1999726060 | seen (snippet) |

## US rural and small-town standards
| Rule | Value | Source | Mark |
|---|---|---|---|
| Single-lane roundabout inscribed diameter | 90-180 ft (27-55 m) | https://webarchive.library.unt.edu/web/20161101102720/http://safety.fhwa.dot.gov/intersection/roundabouts/fhwasa10007/fhwasa10007.pdf | seen (snippet) |
| Lane width, two-lane rural state highway | 12 ft (3.6 m); shoulder reducible to 4 ft (1.2 m), below that needs analysis | https://wsdot.wa.gov/publications/manuals/fulltext/M22-01/1230.pdf (exact chapter unverified) | seen (snippet) |
| Local rural roads (county) | 10-11 ft lanes, 2-4 ft gravel shoulders | https://wsdot.wa.gov/publications/manuals/fulltext/M36-63/Lag42.pdf | inferred, PDF not read |
| Centre line | yellow; dashed where passing allowed, double solid where not; single solid yellow not permitted on two-way | https://mutcd.fhwa.dot.gov/pdfs/11th_Edition/part3.pdf | first and last seen (snippet), rest inferred |
| Marking widths | normal line 4-6 in; wide at least double; edge lines white | https://www.txdot.gov/content/dam/docs/division/trf/tmutcd/part-3-markings.pdf | widths seen (snippet) |
| Stop line | 12-24 in wide, at least 4 ft before crosswalk; else 4-30 ft from cross road (2003 edition) | https://mutcd.fhwa.dot.gov/HTM/2003/part3/part3-toc.htm | seen (snippet) |
| Max grade / min radius | local rural about 8-12% grade; radius about 60 m at 25-30 mph, 130 m at 40, 300 m at 55 | AASHTO Green Book | inferred, unverified |
| Small town main street | 2 lanes 11 ft, parallel parking 8 ft, sidewalks 5-10 ft | - | inferred |
| Rural Road preset | 2 x 11 ft, 3 ft gravel shoulders, grass ditches, dashed yellow, no sidewalk, utility poles later | - | inferred |

## Acceptance list (inferred)
- Modes: straight, curve, continuous (tangent), grid, parallel, replace/upgrade, split/add node, drag node.
- Each snap is its own toggle button; guide shows length, angle, grade %, radius; red with reason when refused.
- Junctions: any two types join; corner radius by class; stop line/crosswalk only where control exists; right-of-way choice (none, stop, yield); lane arrows; lane connector later.
- Roundabout: click a node, size slider, yield lines, splitter islands, refusal reason if approach too steep or short.
- Outside connections: map highways are real editable segments ending at the map edge, marked with an icon; cannot be orphaned silently (warn).
- Slope smoothing: drag a selection, grade capped per road class, terrain follows.
