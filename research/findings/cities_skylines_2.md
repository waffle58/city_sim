# Cities: Skylines II

Each claim was collected from its source, then checked a second time by reopening the page. "What to do" is our own conclusion, not the source's.

## Checked claims

### 1
(a) Source: in Paavo Huhtala's RenderDoc capture (RTX 3080, game 1.0.11f1; he suspects the tool adds overhead) the frame took 87.8 ms. Cascaded shadows were about 40 ms and 4828 of 6705 draw calls (72%): four 2048x2048 cascades, with every 3D object casting regardless of size or distance. Independent settings tests agree that shadows are a top cost: shadows off gave +31% GPU-limited in PCGH's test (RTX 4090, 1440p, High), and shadow quality low/off gave about +37% on a GTX 1080 Ti in Gamers Nexus.

**What to do:** BEAT. Budget shadows separately and log draws and triangles per cascade. Inferred rules: cull any caster under about 2-3 shadow texels in that cascade; use a lower mesh LOD in cascades 2+; keep impostor trees out of the shadow maps and shade distant forest with baked canopy AO. Target shadow passes at under 35% of all draws.

Source: <https://blog.paavo.me/cities-skylines-2-performance/> (confirmed; check: supported)

### 2
(a) Source: that frame processed about 121 million input vertices and 36 million rasterised triangles over all passes. Huhtala's root cause is unnecessary geometry: many props have no LOD, and he found only frustum culling plus mild distance culling, with no occlusion culling. Examples: log pile over 100K vertices, parking booth over 40K, clothesline 25K, gas-tank pallet over 17K, while an average low-density house is under 10K.

**What to do:** AVOID. Make the asset importer fail any mesh over 500 triangles that lacks a reduced LOD and a cull distance. Inferred starting caps for an RX 580: 3-5 million triangles for all passes per frame, and no prop heavier than the building it decorates. Show both counts in the performance overlay.

Source: <https://blog.paavo.me/cities-skylines-2-performance/> (single-source; check: supported)

### 3
(a) Source: the teeth were real but a small part. Each character's mouth is 6108 vertices, 13 sets were drawn in the frame with no visible pixels, and a character is about 56K vertices before hair and clothes, with no LODs. The developer publicly denied that the teeth were affecting performance.

**What to do:** AVOID unedited character-middleware meshes. Inferred caps for citizens: about 1.5K triangles near, 300 mid, a billboard or nothing beyond about 150 m, and never any interior geometry (mouths, car engines, room contents).

Source: <https://blog.paavo.me/cities-skylines-2-performance/> (single-source; check: supported)

### 4
(a) Source: PCGH measured each setting against the High preset (RTX 4090, 1440p, GPU-limited, about 23 fps base). Gains: level of detail Medium +18.5%, Low +49%, Very Low +70%; shadows off +31%; depth of field off +16%; fog and volumetrics off +12.5%; lighting quality (GI) off +8%; reflections off +3.4%; AO off +3%; clouds off +1.7%; textures, terrain and water about 0-2%.

**What to do:** Spend optimisation effort in this order: geometry LOD, shadows, depth of field, volumetrics, GI. Ship with depth of field, motion blur, volumetric fog and screen-space GI off on the RX 580, and use analytic height fog instead. Do not cut texture or water quality first; in CS2 that bought almost nothing.

Source: <https://www.pcgameshardware.de/Cities-Skylines-2-Spiel-74219/Specials/Grafik-Einstellungen-PC-Performance-Guide-1432308/2/> (single-source; check: supported)

### 5
(a) Source: CS2's Medium and High shadow presets were identical because the shadow-map resolution setting was not connected to anything, and Low only removed terrain shadows. PCGH measured the same pattern: shadows Medium +1.3%, Low +2.2%, off +31%. In May 2026 patch 1.5.9f1 still had to fix a volumetrics quality setting that did nothing.

**What to do:** AVOID dead settings. Add a benchmark check that runs every quality option at each level and fails if neither frame time nor the image changes. Each shadow step should change resolution, distance or caster set by a measurable amount.

Source: <https://blog.paavo.me/cities-skylines-2-performance/> (confirmed; check: supported)

### 6
(a) Source: other pass costs in the capture: depth/normal pre-pass 8.2 ms, main pass 16.7 ms, GTAO 1.6 ms, SSR plus SSGI about 3 ms, deferred lighting 2.1 ms, water 1 ms, all compute simulation (water, snow, particles, skinning) about 1.5 ms, sky 0.65 ms regenerated every frame, post 1-2 ms. Resources loaded came to about 6.7 GB, including 2.3 GB of render targets, at up to 5120x1440.

**What to do:** CS2's water, sky and post were not the problem; geometry passes were. Inferred for us: refresh sky radiance only when the sun has moved noticeably or spread it over several frames; track render-target memory on its own line in the 3.5 GB VRAM budget; test whether a depth pre-pass pays off for alpha-tested trees instead of assuming it.

Source: <https://blog.paavo.me/cities-skylines-2-performance/> (single-source; check: supported)

### 7
(a) Source: virtual texturing covered all static objects except terrain (one tile atlas is 16368x8448). It cost little time (0.5 ms update), but had no anisotropic filtering, and high-resolution textures sometimes failed to load. Hotfix 1.0.12f1 then reduced cases where trees and alpha-clipped objects exhausted the virtual-texture space.

**What to do:** AVOID virtual texturing. Use shared BC-compressed texture arrays or atlases per asset family with full mip chains. Use 4x-8x anisotropic filtering on roads and terrain, which are mostly seen at grazing angles; this is a cheap way to look sharper than CS2 did.

Source: <https://blog.paavo.me/cities-skylines-2-performance/> (single-source; check: supported)

### 8
(a) Source: CS2 uses Unity DOTS with HDRP on Direct3D 11, but Entities Graphics lacked virtual texturing and had only experimental skinning and occlusion culling, so the studio wrote its own BatchRendererGroup renderer. Huhtala speculates that the immature DOTS/HDRP integration forced this. The CEO later said the studio 'completely overestimated' Unity and that the mistake was to bank on something not yet proven.

**What to do:** Rule: before any renderer depends on an engine feature (Godot MultiMesh culling, compositor effects, occlusion culling), prove it at full scale on the RX 580 in the benchmark scene. Keep a simple fallback for anything experimental.

Source: <https://www.pcgamer.com/games/sim/cities-skylines-2-boss-says-they-completely-overestimated-the-unity-engines-capabilities/> (confirmed; check: supported)

### 9
(a) Source: launch patches. 1.0.11f1 made LOD independent of render resolution and tuned depth of field, fog and GI. 1.0.12f1 culled irrelevant shadow casters earlier, preferred drawing small objects after large ones, optimised area lights and shrank oversized character textures. Gamers Nexus measured the update at 1080p Low: RTX 4090 +5.6%, RTX 3060 +11%, RX 6600 about +15%, GTX 970 about +18%.

**What to do:** COPY early: choose LOD from projected size against a fixed 1080p reference so higher resolutions do not add triangles; draw opaque objects large-to-small and near-to-far; cull shadow casters by projected size. The modest gains show that late tuning cannot replace LODs built in from the start.

Source: <https://shacknews.com/article/137653/cities-skylines-2-hotfix-1012f1-patch-notes> (confirmed; check: supported)

### 10
(a) Source: three years on, in September 2026, the new developer Iceflake still says there is room for improvement 'particularly on the GPU and rendering side' and that pathfinding remains one of the bigger CPU challenges. Patch 1.5.7f1 (April 2026) added a built-in benchmark and a -benchmark launch option, and turned off moon light and its shadows by day.

**What to do:** COPY the built-in benchmark and put it in the player menu with average, 1% low and resolution. Never render sun and moon shadow maps together. Keep pathfinding off the frame path with a fixed per-tick budget.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/news/collected-questions> (single-source; check: supported)

### 12
(a) Source: CheckFPS lists the RX 580 8GB at 1080p as 26 fps Ultra, 33 High, 44 Medium and 56 Low, but labels its figures as estimates built on a reference CPU.

**What to do:** Do NOT use these as a benchmark target. They put an RX 580 on Low (56) at nearly twice the RX 6600 that Gamers Nexus measured (29), which is not plausible for the version tested.

Source: <https://checkfps.io/en/fps-calculator/cities-skylines-ii/rx-580-8gb> (single-source; check: supported)

### 13
(a) Source: the CTO said the game was built around a 30 fps target and that 60 fps has no long-term benefit for a city builder. Launch coverage and the studio's own statements treated performance as the main problem.

**What to do:** BEAT. Keep 60 fps minimum and GPU at or under 14 ms as a release gate, and report 1% lows. Smooth camera motion is a visible advantage over CS2.

Source: <https://www.thefpsreview.com/2023/10/24/cities-skylines-ii-cto-confirms-30-fps-target-for-newly-released-city-builder-no-long-term-benefit-to-60-fps/> (single-source; check: supported)

### 14
(b) Source: CS2's tree LODs are not modelled by hand; they are built from 'a few pictures of the tree taken from various angles', because modelling branches would take thousands of triangles per tree. Growth stages now share one texture. Until the August-September 2026 work, distant trees could look as if they were missing branches or had floating leaves; the fix aimed for 'fuller and more lush' trees.

**What to do:** COPY the image-based tree LOD and share one atlas per species across ages. BEAT it with our octahedral impostors. Rule (inferred): measure alpha coverage of each impostor mip against the near mesh from the same angle and keep it within 5%, using coverage-preserving mipmaps, so crowns never thin out with distance.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/news/shaping-the-environment> (confirmed; check: supported)

### 15
(b) Source: trees animated in the vertex shader had broken motion vectors, which made TAA ghost; Huhtala calls TAA 'a bit broken' and the game hid it in advanced settings. Patch 1.5.7f1 later 'improved wind transitions for vegetation LOD changes', and 1.5.9f1 only slightly reduced tree-shadow flicker as the sun moves.

**What to do:** AVOID. Either use MSAA or FXAA plus alpha-to-coverage for trees, or prove correct motion vectors for wind before enabling TAA or FSR2. Fade wind amplitude to 0 before the mesh-to-impostor switch (for example 160-220 m). Move the sun in small steps with texel-snapped cascades to stop shadow shimmer.

Source: <https://blog.paavo.me/cities-skylines-2-performance/> (single-source; check: supported)

### 16
(b) Source: patch 1.6.0f1 (June 2026) overhauled the terrain: blending between materials now uses texture detail, rock uses projections from three axes instead of top-down only, tiling has three levels of detail instead of two, and a bug where terrain normals pointed too far upward and made land look flat was fixed. A mirror of City Corner #8 adds per-texture smoothness maps and says performance improved.

**What to do:** COPY all four from day one: height-based material blending, triplanar rock only where slope exceeds about 35 degrees, three tiling scales (inferred starting values 3 m, 24 m, 200 m) cross-faded by distance, and a smoothness channel per material. Add a test that compares shader normals with normals computed from the heightmap.

Source: <https://patchbot.io/games/cities-skylines-ii/articles/590-patch-160f1-summer-solstice> (confirmed; check: supported)

### 17
(b) Source: patch 1.5.4f1 (Feb 2026) fixed a visible material break between the playable area and surrounding terrain. Patch 1.6.0f1 fixed a shoreline misaligned with the water, shadow rings at some camera angles and poor low-sun shadows. Patch 1.5.9f1 fixed shadow distance jumping toward the horizon, shadows cut off close to the ground and uneven cascade distribution.

**What to do:** Use as our visual regression list. Fixed benchmark views: playable-area border, waterline at 50 m and 2 km, camera 2 m above ground, horizon tilt sweep, and sun at 5 degrees. Each must show no seam, gap, ring or cascade jump. Use one terrain shader inside and outside the playable square.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/news/patch-notes-morning-dew> (confirmed; check: supported)

### 18
(b) Source: a 2026 lighting pass brightened nights for usability, replaced the sky textures, made clear skies less frequent, tied fog to weather and cloudiness, set separate post-processing per climate and capped the sun's maximum height per map. It also turned global illumination post-processing off by default. Players had complained that the look with day/night off made everything flat.

**What to do:** COPY: default to a fixed raking sun, never near overhead. Inferred for 48.2 N: cap the sun near 45-50 degrees (true June noon is about 65) and start at 30-40. Use partly cloudy as the default sky, grade per climate (cool, slightly desaturated greens for Cascadia), keep night readable, and drive fog from a single cloudiness value.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/news/patch-notes-first-frost> (single-source; check: supported)

### 19
(b) Source: each CS2 map has a climate that sets seasons, temperature, day length and weather; a year is twelve in-game days. At launch most lot surfaces showed no snow even in heavy snowstorms. That was fixed in 2026, along with an option to hide snow visuals without changing the simulation.

**What to do:** If we add seasons, drive one global wetness/snow value that every surface shader reads (terrain, roads, roofs, trees, impostors), so nothing stays bare. For coastal Cascadia do rain and wetness first: darken albedo and lower roughness. Season colour should change only red alder and grass; conifers stay green.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/features/climate-seasons> (confirmed; check: supported)

### 20
(b) Source: CS2 simulates water on the GPU, and compute work including water, snow, particles and skinning took only about 1.5 ms, with water shading about 1 ms. Editor sources are constant rate, constant level, border river and border sea; higher simulation speed costs performance, and authors are told to let water settle before saving. A 2025 rework covers new cities only, to avoid sudden floods in existing ones.

**What to do:** AVOID a full-map fluid simulation for now; our splined rivers and fixed lake levels never need settling and never flood by accident. BEAT on looks: flow-aligned ripples, depth-based colour, foam where speed or slope is high, wet banks. If dynamic water comes later, limit it to a local patch and version it per save.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/modding/dev-diary-2-map-editor> (single-source; check: supported)

### 21
(b) Source: the Water Features mod adds in-game placement of streams, lakes, rivers and seas, seasonal stream flow driven by rain and snowmelt, and optional waves and tides generated at the map edge. Its notes warn that shallow seas need small waves, or large areas of seabed are exposed.

**What to do:** The mod marks a gap in the base game. Inferred cheap version for us: scale river width, foam and speed by one season value, and add a slow visual tide of about +/-1 m that moves a wet-sand band on beaches, done in the shader with no simulation.

Source: <https://github.com/yenyang/Water_Features> (single-source; check: supported)

### 22
(b) Source: CS2 terrain uses a 4096x4096 16-bit heightmap for the playable area plus an optional same-size world map. Community figures put the playable side at 14,336 m, so 3.5 m per pixel, and about 14 m per pixel outside. Paradox gives 159 km2 and 441 tiles.

**What to do:** BEAT on area: our 40 km square is 1600 km2, about ten times larger. Our 8 m source is coarser than 3.5 m, so the synthetic detail below 8 m is essential near the camera; judge it in close views against CS2, and make sure it produces gullies and ledges and not noise bumps.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/modding/dev-diary-2-map-editor> (confirmed; check: supported)

### 23
(c) Source: CS2's road modes include grid (three clicks: corner, width, length, with the layout previewed before the last click), parallel (two roads at an adjustable distance, usable with the other modes) and Replace (change type or add trees, grass, wide sidewalks, sound barriers in place). Roundabouts come in four sizes and adapt the connecting lanes. Right-click cancels one step.

**What to do:** COPY: straight, curve, grid and replace as modes, with parallel as a toggle on top of any mode plus a spacing stepper. Always preview the full result including earthworks before the final click. Right-click steps back once; Esc leaves the tool.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/features/road-tools> (single-source; check: supported)

### 24
(c) Source: the road guide shows a number for slope steepness from the segment start to the endpoint. The first negative elevations make a cut road, then a tunnel; positive values make raised roads. 'Slope Too Steep' is a common enough error to have its own guides, whose advice is to landscape first or switch to a curve.

**What to do:** BEAT. Show live grade in % at the cursor and colour the preview along its length by local grade. Inferred bands: green under 6%, amber 6-10%, red above the class limit. Also show cut/fill depth. Instead of only refusing, offer one-key 'smooth grade' that reshapes the ground, or point to where the limit is exceeded.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/features/road-tools> (confirmed; check: supported)

### 27
(c) Source: contour lines were reported missing before launch. Later they appeared in the landscaping tools, and a Steam player found they vanished when switching tools until they noticed the road tool's own toggle. Patch 1.6.0f1 (June 2026) added a contour-line visibility toggle with a keybind, unbound by default.

**What to do:** BEAT. One global contour toggle with a key bound by default (for example C) that persists across all tools. Draw in the terrain shader with screen-space width of about 1-1.5 px. Inferred interval: 5 m when zoomed in, 10 or 25 m when out, every fifth line heavier and labelled. Turn on automatically for road and terrain tools.

Source: <https://patchbot.io/games/cities-skylines-ii/articles/590-patch-160f1-summer-solstice> (confirmed; check: supported)

### 28
(c) Source: CS2 terrain tools are shift, level, soften and slope, with right-click setting the target height and a brush size from 10 to 1,000. Later patches made the default elevation presets 'more precise and less aggressive', added presets per mode (1.5.4f1) and improved how strength scales with brush size (1.6.0f1).

**What to do:** COPY the four tools and right-click sampling. Start with a gentle default and store size and strength per tool. Inferred rule: define strength in metres per second at the brush centre, scaled by radius so the edge slope stays constant, and show target height and height change at the cursor. Add a soft falloff ring to the brush outline.

Source: <https://thenerdstash.com/how-to-use-the-landscaping-tools-in-cities-skylines-2/> (single-source; check: supported)

### 29
(c) Source: retaining walls and quays were missing at launch, so players faked them with roads. The June 2025 quays detect slight height changes and build a retaining wall on the lower side, but they push terrain down on that side, so terraces need at least 10 m of height difference.

**What to do:** BEAT on hillsides, which matter for this map. Generate road edges automatically from cut/fill depth. Inferred rule: under 2 m a graded bank at 1:2 (rise:run), 2-4 m a steeper bank with rock, over 4 m or beside water a retaining wall. Support steps as small as 2 m, not 10 m.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/news/quays-and-piers-patch> (confirmed; check: supported)

### 30
(c) Source: UI opinions are split. TechRadar called the UI 'fantastic' and praised its charts; other launch coverage called it 'clunky' and the information display 'visual noise'. Iceflake redesigned the toolbar for readability in 2026, gave demand bars more focus, made icons clearer, and added toolbar-size, transparency and zone-grid colour and opacity settings.

**What to do:** COPY the adjustable toolbar size, panel opacity and zone-grid opacity. For infoviews (inferred): desaturate the world to about 20% and darken slightly, show one data layer at a time with one 5-step colour-blind-safe ramp and a legend, and keep terrain shading visible so the player does not lose their place.

Source: <https://techradar.com/gaming/consoles-pc/cities-skylines-2-review-road-to-success> (confirmed; check: supported)

### 31
(b)/(c) Source: reviewers said the lowest LOD setting, needed for acceptable frame rates, caused jarring pop-in on all the map's vegetation. Patch 1.5.7f1 was still adjusting an LOD distance on Low and Medium to stop 'premature visual downgrade' of one building.

**What to do:** AVOID hard LOD switches at every quality level. Keep dithered cross-fades on Low as well, and make Low shorten the full-mesh range (for example 70 to 40 m) but never the impostor and canopy range, so forests never disappear. Add a slow zoom-out video to the benchmark to catch popping.

Source: <https://www.paradoxinteractive.com/games/cities-skylines-ii/news/patch-notes-spring-cleaning> (confirmed; check: supported)

## Failed or incomplete checks: read the note before using

### 11
(a) Source: no measured RX 580 result was found. Nearest measurements (Gamers Nexus, late 2023, 1080p, 100K-population city): RX 6600 29 fps Low after the patch, GTX 1060 below 30 fps Low, GTX 970 13.8 Low and 28 Very Low, GTX 1080 Ti about 32 Low and 72 Very Low. PCGH had a GTX 1080 at about 16 fps on High. The official minimum is a GTX 970 or RX 480 8 GB.

**What to do:** Inference: an RX 580 is slower than an RX 6600, so it likely ran launch-era CS2 Low in a big city below 29 fps. Our 60 fps target is therefore about twice CS2's Low on this card. State the comparison as 'inferred, launch version' unless CS2 is benchmarked on the actual machine.

Source: <https://gamersnexus.net/game-benchmarks-graphics-guides/terrible-optimization-cities-skylines-2-gpu-benchmarks-graphics> (single-source; check: wrong)

Check note: The cited figures are right, but 'no measured RX 580 result was found' is wrong. A crowdsourced sheet lists an RX 580 with a Ryzen 5 2600X, 16 GB, 1080p, 100k city: Low 21.5 fps average on 1.0.6f1 and 30.8 (1% low 20.2) on 1.1.0f1; Very Low 50.6 (1% low 34.7) on 1.1.0f1; High 8.6 on 1.0.6f1. Source: https://docs.google.com/spreadsheets/d/177iBJn2gpQ5m1X27HPOkv7ZJBfdYl0rS/edit. It is self-reported, with no stated method. This supports '60 fps is about twice CS2 Low', but the margin over Very Low is only about 20%. Nothing found measures a 2026 build. Also, only the RX 6600 and GTX 970 Low figures are post-patch; the GTX 1060, 1080 Ti and Very Low numbers are pre-patch. PCGH's GTX 1080 reached nearly 60 on Low in its own scene, so city size matters greatly.

### 25
(c) Source: players list snaps for existing geometry, zoning cell length, 90-degree angles, building sides, zone grid and guide lines, each switchable. Experienced players advise using as few as possible; they say guide lines cause problems and that the 90-degree snap is 'not very snappy' and needs a lock. Quays later added 'snap to shoreline'.

**What to do:** COPY the toggles but default to three: existing roads, 90 degrees, cell length. Apply a fixed priority (node, then road edge, then angle, then length, then guide) with only one winner shown by icon and highlight. BEAT: hold Shift to lock the angle and Alt to suspend all snapping. Measure snap radius in screen pixels (about 12-16).

Source: <https://steamcommunity.com/app/949230/discussions/0/4030224296642027359> (confirmed; check: unsupported)

Check note: The cited thread has only two replies. It supports 'not very snappy', the wish for a lock button, and 'don't use all snaps at the same time'. It names four snaps: 90 degree, existing geometry, grid alignment and zoning cell length. It does not list building sides or guide lines, and it says nothing about guide lines causing trouble. That advice is in another thread, https://steamcommunity.com/app/949230/discussions/0/3951406749566911211, where players say to keep guideline snapping off. Shoreline snap is confirmed in the quays post. These are a few players in 2023-24, so 'confirmed' is too strong. The three-snap default agrees with the cited advice.

### 26
(c) Source: the popular Anarchy mod adds keys to change the elevation step (Shift+E) and reset elevation to 0 (Shift+R), and suppresses tool errors such as steep slope and clearance. Patch 1.5.9f1 later made values such as road elevation carry over between related tools.

**What to do:** COPY: step and reset keys, and keep elevation when switching tools. Inferred steps: 10, 5, 2.5 and 1.25 m. Make soft rules (grade, tight radius) warnings the player can override, and block only what breaks the simulation. Show the current elevation and step next to the cursor.

Source: <https://github.com/yenyang/Anarchy> (single-source; check: unsupported)

Check note: The keys exist, but the README describes them as relative elevation for the object tool and line tool, for 'props, trees, and plants', not roads. It gives no evidence about road elevation steps. Error suppression, including Steep Slope, Tight Curve and network clearance, is confirmed. The 1.5.9f1 carry-over of road elevation is confirmed in the Morning Dew notes. Treat step and reset keys for roads as our own design choice. The quays post mentions 'selected elevation steps' without values, and I did not confirm the 10/5/2.5/1.25 m steps.

## Not found

- RX 580: no measured Cities: Skylines II benchmark on this card was found for any version. The DSOGaming analysis, which may include one, returned 403. The best fix is to run CS2's built-in benchmark on the target PC, if the user owns the game.
- Most benchmark figures date from October-November 2023. No independent benchmark of a 2026 version was found, so CS2's present speed is unknown. One unverified forum comment claimed a 5-11% GPU gain from the June 2026 patch.
- Pages were read through a summarising fetch tool, so short quotes should be checked against the page before being reused publicly. Findings marked inferred inside the action text are my design suggestions, not sourced values.
- Patch 1.6.0f1 details come from PatchBot, Simulation Daily and an unofficial mirror of City Corner #8; the official page was not located.
- Paradox forum pages (full road-tools diary thread, patch 1.1.2f1 notes, quay feedback) and SteamDB returned errors. Not confirmed: the full official snapping list, default elevation steps, maximum grades per road type, and the DLSS/TAA changes in 1.1.2f1 (May 2024).
- Whether later patches gave characters and props their missing LODs, or added occlusion culling, was not confirmed. I found no patch note saying so.
- The 2025 water simulation rework was announced in August 2025, but I did not find the release version, grid cell size, or any details on waves, foam or cost.
- No technical source was found for zoom-dependent detail such as the distances at which citizens, cars, props or road markings fade, or for exact colours and exposure values used in CS2. Screenshots would need to be measured directly.
- Infoview criticism is thin: two launch reviews and no systematic usability source. Exact infoview colours and legends were not documented in anything I read.
- PC Gamer's terrain-quirks article, its review and its settings guide were truncated, so their specific complaints are not used.
- CS1 with mods was not covered here; this topic was CS2 only.

## Still missing, according to the checker

- Measured RX 580 data exists and should replace the inference. Crowdsourced sheet, RX 580 + Ryzen 5 2600X, 1080p, 100k city: build 1.1.0f1 Low 30.8 fps (1% low 20.2), Very Low 50.6 (1% low 34.7); build 1.0.6f1 Low 21.5, High 8.6. https://docs.google.com/spreadsheets/d/177iBJn2gpQ5m1X27HPOkv7ZJBfdYl0rS/edit. Self-reported. Action: state the 60 fps goal as about 2x CS2 Low and about 1.2x CS2 Very Low on this card in an early-2024 build, and benchmark the current build locally if the game is owned.
- City size is the largest variable in any CS2 comparison. Gamers Nexus measured an RTX 4090 at 1080p Medium at 115 fps in a 1K city, 62% faster than in the 100K city (https://gamersnexus.net/game-benchmarks-graphics-guides/terrible-optimization-cities-skylines-2-gpu-benchmarks-graphics). Action: benchmark our empty map and a dense built-up scene separately, and never compare our empty map with a CS2 100K result.
- The September-December 2026 patches are mostly absent from the findings. 1.6.2f1: better tree LODs, smarter LOD selection, cheaper wind simulation, surface normals that follow terrain lighting, and corrected water-flow visuals (https://patchbot.io/games/cities-skylines-ii/articles/1441-patch-162f1-autumn-breeze). 1.7.0f1: optimised distant LODs for all base-game buildings and faster rendering from turning off decals on vegetation, water, pipelines and parts of characters (https://patchbot.io/games/cities-skylines-ii/articles/2472-patch-170f1-park-adventures-free-update). Action: exclude trees and water from decals, and compare our screenshots with 1.7.0f1, not launch.
- Road-to-terrain blending is a major visual gap. 1.7.0f1 added procedural dirt and wear along the edges of roads, paths and railways, with an option to turn it off, plus new road textures, meshes and wear decals. Action: blend a noisy dirt or gravel band into the terrain shader using distance to the road spline (inferred start: 0.5-2 m wide), so roads never end in a hard line on grass.
- Upscaling is missing. 1.6.4f1 lists DLSS 4.5 and FSR 3 (https://patchbot.io/games/cities-skylines-ii/articles/2178-patch-164f1-seasonal-shift), and 1.7.0f1 makes FSR 3 the default over XeSS 3 where both work. GN found the launch FSR 1 dynamic scaling caused flicker and polka-dot patterns. Action: compare native resolution only, record the upscaler in every benchmark, and avoid spatial-only upscaling of foliage.
- Frame-time spikes need their own target. GN recorded several stutters over 100 ms, one of 322 ms, on an RX 7800 XT at Low after the first patch, and the CTO said avoiding stutters matters more than high fps. Action: fail the benchmark on any frame over 50 ms (inferred limit) during pans, zooms and terrain or tree streaming.
- Hidden scenes can cost a full frame. Huhtala found the main menu rendered a complete 3D scene behind an opaque UI (about 400 draws, 745k triangles), and 1.5.7f1 capped the menu at 120 fps to reduce GPU stress. Action: stop 3D rendering when a full-screen panel covers it, and cap the menu frame rate.
- Shadow filtering and cascade transitions were not covered as an image-quality fault. Huhtala describes constant flicker when the sun or foliage moves and a very noticeable quality jump between cascades. Action: blend cascades over a band (inferred 10-15% of each cascade) and add a screenshot test across each boundary.
- Most CS2 cost and LOD claims rest on one 2023 RenderDoc capture of a 1000-person town on an RTX 3080. No independent capture of a 2026 build was found. Action: label these figures 'launch version' in our documents and do not present them as how CS2 performs today.
