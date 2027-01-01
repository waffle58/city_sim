# Water tools and water behaviour

Marks: **seen** = read on the page (or in a search summary of it, noted "snippet"); **inferred** = our reasoning or general knowledge, unverified. No pictures were downloaded or saved; all links only, licences not checked (unverified).

## The bar set by Cities: Skylines (1, 2, mods)

| Capability | Source | Mark |
|---|---|---|
| CS2 editor has 4 source types: constant rate (river/stream head), constant level (lake), border river (flow in/out at edge), border sea | https://www.paradoxinteractive.com/games/cities-skylines-ii/modding/dev-diary-2-map-editor | seen |
| A source is edited in the world: drag top/bottom edge for height, sides for size; water sim speed is separate from game speed | same | seen |
| Water Features mod brings sources into play: left-click place, right-click remove; modes Place / Elevation (drag out raises, in lowers) / Move / Radius; right-click cancels | https://github.com/yenyang/Water_Features | seen |
| Same mod: source types Stream (constant or seasonal), River, Lake, Sea, Detention basin (rises with rain, drains), Retention basin (min and max level); seasonal streams, tides/waves, evaporation rate, "clean up" (temporary high evaporation to remove stray water) | same | seen |
| Lake source with target below ground can drain faster than evaporation | same | seen |
| CS1 1.4 added Water Structures: floodwalls, quays, canals; canals built at three depths, upgradeable | search snippet incl. https://pcinvasion.com/cities-skylines-patch-1-4-adds-canals-landscaping (page itself 403) and https://admin-forum.paradoxplaza.com/forum/developer-diary/co-word-of-the-week-3-11-2016.913753/post-20812076 | seen (snippet) |
| CS2 added quays and pedestrian piers (patch 1.3.3f1, June 2025); quays can be built away from water | https://www.paradoxinteractive.com/games/cities-skylines-ii/news/quays-and-piers-patch , https://www.pcgamer.com/games/city-builder/cities-skylines-2s-latest-patch-has-introduced-quays-and-piers-after-seeing-players-using-makeshift-substitutes-we-know-how-challenging-they-can-be-to-build/ | seen (snippet) |
| CS2 dams are power buildings placed on fast water with a height drop; size sets cost and output | https://colossalorder.fi/news/development-diary-6-electricity-water/ | seen (snippet) |
| CO announced a reworked water sim (Aug 2025), new cities only. Which patch shipped it: unverified | https://www.paradoxinteractive.com/games/cities-skylines-ii/news/work-in-motion | seen |

### What players feel that a static-water game lacks (the likely meaning of "not as good as CS")
All **inferred**; confirm with the owner.
1. Water **moves and responds**: dig a trench and water visibly advances into it; dam a river and the reservoir fills over seconds; overflow spills over.
2. Everything is a **handle in the world**: pick up a source/lake, drag its level, move it, resize it, with live result.
3. **One click to remove** (right-click) on hover.
4. Shore structures (quay, floodwall, canal) that stay dry on the land side.
5. Things CS does badly, do not copy: flooding surprises, floating or leftover water after terraforming, slow fill. Complaints: https://steamcommunity.com/app/949230/discussions/0/3877096256097986168 and other threads in that forum (seen, snippet, thread-to-claim mapping unverified); dams flawed in CS1, check terrain height first: https://steamcommunity.com/app/255710/discussions/0/1693797713971389890 (snippet).

### Checkable acceptance list proposed (inferred)
- Hover any water body: outline, name/type, level readout, drag handle for level, right-click remove, Delete key same, all undoable.
- Level drag previews the new shoreline every frame before release.
- After dig/dam, the shoreline **animates** from old to new level (0.5-3 s, cosmetic lerp; no sim).
- River: drag control points, width and depth handles, flow arrows while tool active, "reverse" refused or automatic (runs downhill).
- Dam tool: two clicks across a valley; preview the flooded area and what gets drowned (roads, trees) with count; spillway with foam.
- Pond one-click; canal with straight/level/walled banks; shore brush (beach, gravel bar, riprap, quay).
- Nothing floats: water never above its bank; no water in unconnected low ground (see docs/WATER_TOOLS.md phase 2a).

## Other games
| Finding | Source | Mark |
|---|---|---|
| Timberborn: grid water sheet over terrain; dam holds to 0.65 block and spills, levee never spills, floodgates adjust in 0.5 steps | https://timberborn.wiki.gg/wiki/Water/Flowing , https://timberborn.org/articles/water-physics-fluids-guide (unofficial) | seen (snippet) |
| Timberborn players report sloshing with cascaded dams and surges below floodgates | https://timberborn.featureupvote.com/suggestions/215343/comment/454502 | seen (snippet) |
| Planet Coaster: pick water type, click in a pit; preview blue = allowed, red = not | https://cms.zaonce.net/en-GB/node/6210 | seen (snippet) |
| Planet Coaster 2 pools: line, freeform draw, or stamp, then edit shape | https://gamedeveloper.com/programming/deep-dive-crafting-detailed-and-dynamic-water-in-planet-coaster-2 , https://www.planetcoaster.com/player-guides/pool-flume-building | seen (snippet) |

## Real life (western Washington)
| Fact | Source | Mark |
|---|---|---|
| Unarmoured Cedar River banks migrated up to about 8 m/yr (1936-2011): expect abandoned channels, bare bars | https://www.usgs.gov/node/85852 | seen (snippet) |
| Quinault/Queets: wide floodplains, many gravel bars, log jams drive bar growth and cutoffs | https://www.usgs.gov/publications/flood-plain-and-channel-dynamics-quinault-and-queets-rivers-washington-usa | seen (snippet) |
| Forest creeks (Chico Creek, Kitsap) are mostly wood-forced pool-riffle | https://digital.lib.washington.edu/bitstreams/dc54528d-e826-4b8f-9447-f1f8fd522789/download | seen (snippet) |
| Wetland emergents: cattail, bulrush, reed canary grass; shallow edges have water lilies, duckweed | https://www.fws.gov/sites/default/files/documents/National-Water-Summary-Wetland-Resources-washington.pdf | seen (snippet) |
| Ecology rates western WA wetlands in four categories | https://ecology.wa.gov/water-shorelines/wetlands/tools-resources/rating-systems | seen (snippet) |
| On bends: gravel point bar inside, steep cut bank outside, pool outside, riffle between bends; pool spacing about 5-7 channel widths | general geomorphology | inferred |
| Pond/wetland bands outward: open water, floating leaves, emergents, wet sedge meadow, willow/alder shrub | general | inferred |
| Coast: driftwood logs at the high-tide line, cobble/sand beaches under eroding bluffs | general | inferred, unverified |
| Dams: concrete gravity/spillway in valleys, earth embankments with grassed faces for ponds | general | inferred |

## Cheap ways to fake it
| Technique | Source | Mark |
|---|---|---|
| Flow maps: distort normal map along a low-res 2D flow texture with two phase-offset layers; extra cost about 2 texture fetches | https://advances.realtimerendering.com/s2010/Vlachos-Waterflow(SIGGRAPH%202010%20Advanced%20RealTime%20Rendering%20Course).pdf | seen (snippet) |
| Godot Waterways add-on bakes flow and foam maps for bezier rivers (MIT licence and Godot 4 support unverified) | https://github.com/Arnklit/Waterways | seen (snippet) |
| Foam and shore fade from water depth (baked per vertex, not depth-buffer reads) | - | inferred |
| Fake filling: animate the surface level and reveal the new mask by distance from the entry point | - | inferred |
| Level-pool "connected flood fill" on a coarse grid, run off the main thread, replaces fluid sim for lakes, dams and dry-pit mask | docs/WATER_TOOLS.md | inferred |
| Reduce river cost: rebuild only the edited river's chunk, cap uploads per frame, merge meshes per chunk, no per-frame CPU work; profile first (owner reports "river layers lagging") | - | inferred |

Picture references (links only, licence unverified): https://www.paradoxinteractive.com/games/cities-skylines-ii/modding/dev-diary-2-map-editor ; https://github.com/yenyang/Water_Features ; https://www.usgs.gov/centers/washington-water-science-center
