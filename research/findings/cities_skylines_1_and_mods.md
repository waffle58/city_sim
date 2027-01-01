# Cities: Skylines 1 and its mods

Each claim was collected from its source, then checked a second time by reopening the page. "What to do" is our own conclusion, not the source's.

## Checked claims

### 1
The ULOD source gives these vanilla CS1 distances: tree LOD 425 m, prop 1000 m, decal fade 1000 m, building 1000 m, network 1000 m, vehicle LOD 400 m, vehicle render cutoff 2000 m, shadow distance 4000 m. The mod's own defaults change only two of these: trees 750 m and shadows 10000 m.

**What to do:** Trees and shadows are the two distances the mod raises by default. Inferred targets to match modded CS1: real tree geometry or a parallax-correct impostor to at least 750 m, and terrain/forest shadowing to several km, using a cheap far-shadow method (baked or heightfield) rather than more cascades. Use 425 m and 750 m as the A/B comparison distances in benchmark screenshots.

Source: <https://github.com/boformer/UltimateLevelOfDetail/blob/master/TrueLodToggler/TrueLodTogglerConfiguration.cs> (confirmed; check: supported)

### 2
The ULOD page (365,845 subscribers when fetched) says its screenshot mode pushes distances to 100 km but caps trees at 2.5 km 'to prevent visual glitches'. It recommends Random Tree Rotation so trees do not 'jump' at the LOD switch, and Dynamic Resolution because the game's poor anti-aliasing makes buildings and trees look noisy.

**What to do:** Impostors must honour each tree's yaw and tint so the swap does not jump. Cross-fade with dither. Treat foliage noise as a top realism defect: use TAA or MSAA alpha-to-coverage, alpha-preserving mips, and offer supersampling in photo mode.

Source: <https://steamcommunity.com/sharedfiles/filedetails/?id=1680642819> (single-source; check: supported)

### 3
Tree Control sizes the shared render texture that CS1 uses for tree LODs at 512 (its Low setting) up to 1024, 2048, 4096 or 8192. Its comments say 8192 is only slightly better than 4096 at 4x the texture size. The diffuse and XYCA textures have mips; the shadow texture does not.

**What to do:** The code supports one small atlas shared by all species as a cause of poor CS1 distant trees (inferred). Budget a 4096 impostor atlas for our six species and do not go to 8192. Bake mips with coverage preserved, and give the shadow/depth atlas mips too.

Source: <https://github.com/algernon-A/TreeControl/blob/master/Code/TreeLODControl.cs> (confirmed; check: supported)

### 4
Adaptive Prop Visibility Distance replaces flat distances with a size-based rule: distance = sqrt(triangle area) * LOD factor * 200 + 100 m, and the switch to LOD happens at 0.25 of that. In its comments the vanilla cap is 1000 m.

**What to do:** Pick LODs by projected size, not one distance per category. Start with cull distance = k * bounding size + 100 m and mesh-to-LOD switch at about 25% of cull distance, then tune k by screen-space error. Tall conifers then outlast shrubs automatically.

Source: <https://github.com/bloodypenguin/Skylines-AdaptivePropVisibilityDistance/blob/master/AdaptivePropVisibilityDistance/Options.cs> (confirmed; check: supported)

### 5
The vanilla tree cap is 262,144. Tree Anarchy was written to go past it with a slider, and the performance guide says its tree renderer is faster than vanilla even at the original limit.

**What to do:** Inferred: 262,144 trees over the roughly 17.3 km square CS1 map (map size from general knowledge, not checked) is under 1,000 trees/km2, far below a closed conifer forest. Do not store one global tree list. Generate trees per chunk from the density mask and use the shaded canopy layer beyond the impostor range.

Source: <https://steamcommunity.com/sharedfiles/filedetails/?id=2527486462> (confirmed; check: supported)

### 6
CS1 rebuilds tree render data on a 45x45 grid of render groups, as Tree Control's code loops over them. The ULOD source shows that changing a LOD distance marks every group dirty and rebuilds its mesh data.

**What to do:** Inferred group size is about 384 m. Our 256 m chunks are finer, which is good for culling. Keep LOD choice in shader uniforms and visibility ranges so a quality change never triggers a rebuild, and dirty only the chunks an edit touches.

Source: <https://github.com/algernon-A/TreeControl/blob/master/Code/Patches/TreeInstancePatches.cs> (confirmed; check: supported)

### 7
Tree Anarchy's author says older random-rotation mods compute Euler rotation per tree inside the render call, costing roughly 0.03 ms per tree on their machine. The rewrite uses precomputed rotations.

**What to do:** Never do per-tree CPU work per frame. Bake yaw, scale and tint into MultiMesh buffers at chunk build time. Random yaw and scale are mandatory for realism and should cost nothing at draw time.

Source: <https://github.com/Quistar-LAB/TreeAnarchy/blob/master/README.md> (single-source; check: supported)

### 8
A long-running CS1 performance guide says the main bottleneck is the primary CPU core, that gaming rigs struggle to exceed 40 fps as cities grow, and that GPUs above a GTX 1060 usually do not improve frame rate much. It says a mod that only speeds up mouse-position raycasting gives 5-15% fps.

**What to do:** On the Ryzen 5 3600, protect the main thread: run simulation and chunk building in Rust worker threads, limit per-frame uploads, and do one terrain pick per frame against the heightfield (not physics). Benchmark with a large city as well as an empty map, and beat 40 fps there.

Source: <https://steamcommunity.com/sharedfiles/filedetails/?id=465790009> (single-source; check: supported)

### 9
The same guide warns that many different tree and prop types cost more than many copies of one type. About 50 tree types painted across mountain ranges caused a big fps drop. For weak GPUs it suggests trees 300 m, props 750 m, decals 750 m and networks 750 m, plus reduced shadows.

**What to do:** Get variety cheaply: about 6 species with 2-4 meshes each in shared atlases, plus per-instance tint, scale, yaw and age. Use 300/750/750/750 m as the starting point for the Low preset.

Source: <https://steamcommunity.com/sharedfiles/filedetails/?id=465790009> (single-source; check: supported)

### 10
The LOD atlas is limited to 4096x4096, and oversized LOD textures degrade every other LOD in it, according to Workshop discussions seen only as search summaries. The thread URL cited here is the likeliest source, but I did not open it.

**What to do:** Set a fixed texel budget per asset class in the far atlas and have the import tool reject oversize entries, so one asset cannot blur the rest.

Source: <https://steamcommunity.com/workshop/filedetails/discussion/667342976/1639789306562181099> (single-source; check: supported)

### 11
A CS1 asset optimisation guide says each mesh and each material costs its own draw call, so one 100,000-triangle mesh is easier to render than 100 meshes of 1,000. Most assets need no more than 2048 textures, and a thin triangle touching one pixel wastes 75% of its 2x2 shading block.

**What to do:** Use one material per building and per tree where possible, instance everything, and cap textures at 2048. Fit leaf cards tightly to the leaves to cut overdraw, and remove sliver triangles from far LODs.

Source: <https://comradeintense.github.io/assetoptimization> (single-source; check: supported)

### 12
Relight (417,876 subscribers) says shadow strength must be at maximum, or the sun appears to leak through objects. To soften shadows it says to lower sun intensity and raise ambient. It is balanced for global light 5.0 and ambient 1.0, and it conflicts with the Softer Shadows mod.

**What to do:** Keep shadow opacity at 1.0 always. Control contrast only through the sun-to-sky energy ratio, and never expose or use a shadow-opacity fade as a look control.

Source: <https://steamcommunity.com/sharedfiles/filedetails/?id=1209581656> (single-source; check: supported)

### 13
Relight's source builds noon light from a warm sun and a blue sky, strongest from above: multipliers sky 0.95, sides 0.85, ground 0.65. My calculation from its formulas at neutral settings gives sun RGB about (0.50, 0.475, 0.45), sky (0.97, 1.08, 1.19), sides (0.88, 0.97, 1.05) and ground (0.68, 0.74, 0.80), before intensity.

**What to do:** Starting noon look: sun red/blue ratio about 1.1, sky-fill blue/red ratio about 1.2, and ambient from below about 70% of ambient from above. Cool shadows against a slightly warm sun are the target. Avoid flat white ambient.

Source: <https://gist.github.com/ronyx69/a75400389e7561164bacabadf0095a2b> (inferred; check: supported)

### 14
The same author's earlier Lighting Rebalance script uses these sRGB keys. Sun: noon (175,170,162), near sunrise (159,125,99), near sunset (190,150,109). Noon ambient: sky (200,203,207), sides (160,163,167), ground (130,132,136). It sets sun size 0.02, Mie 3, Rayleigh 1.3, and was tuned for the vanilla temperate theme with a high-contrast LUT.

**What to do:** Use these as first time-of-day gradient keys at day fractions 0.27, 0.40, 0.60 and 0.74. Hold the noon colour from 0.40 to 0.60 and keep the warm shift to the low-sun hours.

Source: <https://gist.github.com/ronyx69/68361dbe11877773b4378597f9ba5437> (confirmed; check: supported)

### 15
Relight uses a filmic curve with A-F and W parameters. At neutral contrast the code gives A 0.50, B 0.25, C 0.10, D 0.70, E 0.01, F 0.25, W 11.2. Raising contrast raises A and D and lowers B and F. The earlier script used A 0.60, B 0.20, C 0.10, D 0.75, E 0.01, F 0.35, W 11.2.

**What to do:** Tonemap with a filmic shoulder and a high white point (about 11), not a linear or clipped curve. Offer a single Contrast slider that moves toe and shoulder together, as Relight does.

Source: <https://gist.github.com/ronyx69/a75400389e7561164bacabadf0095a2b> (confirmed; check: supported)

### 16
The Render It! author gives a recipe for the Daylight Classic look: midday sun colour white (255,255,255), sun and moon intensity 3.3, sky exposure 1, all three sky wavelengths 680, and sky tint (104,166,211). For Softer Shadows: midday side-ambient set to white.

**What to do:** Use (104,166,211) as a reference clear-sky tint for an optional Classic profile. For the default, keep the slightly warm sun instead of pure white.

Source: <https://steamcommunity.com/workshop/filedetails/discussion/1794015399/3768982992507729034> (single-source; check: supported)

### 17
Render It! (385,209 subscribers) adds FXAA/TAA, ambient occlusion, bloom, colour grading, anisotropy, mip bias, fog and timed light colours, saved in shareable profiles. Source defaults: AO intensity 1, radius 0.3, 10 samples, downsampled; bloom intensity 0.5, threshold 1.1; TAA jitter 0.75, stationary blend 0.95, motion blend 0.85, sharpen 0.3. AO, bloom and grading are off by default, with saturation and contrast at 1.0.

**What to do:** Ship these as built-in settings. Start with half-resolution AO, bloom threshold above 1.0 so only true highlights glow, and light post-TAA sharpening near 0.3. Save the whole look as one named, exportable profile.

Source: <https://github.com/keallu/CSL-RenderIt/blob/master/RenderIt/Profile.cs> (confirmed; check: supported)

### 18
Theme Mixer's code shows what realism players retune: 8 ground diffuse textures (grass, ruined, pavement, gravel, cliff, sand, oil, ore), a shared cliff/sand normal map, road textures, four grass colour offsets (pollution, field, fertility, forest), water clean/dirty/under colours, foam and normal maps, sky tint, Rayleigh, Mie, exposure, sun size and latitude/longitude.

**What to do:** Put exactly these in one data-driven theme file with live reload. Copy the forest offset idea: tint the ground under tree cover darker and browner from the mask so forest floor and canopy blend at distance. Latitude should set the sun path (about 45-49 N for Cascadia, inferred).

Source: <https://github.com/NyokoDev/ThemeMixer2.5/tree/master/ThemeMixer/Themes/Enums> (confirmed; check: supported)

### 21
Intersection Marking Tool (1,684,497 subscribers) draws lines, stop lines, crosswalks and fillers that follow when a junction moves. Source defaults: marking colour (136,136,136) at alpha 224, line width 0.15 m, dash 1.5 m and gap 1.5 m, crosswalk depth 2 m with 0.4 m bars and 0.6 m gaps. Each marking also has texture, cracks and voids wear controls.

**What to do:** Paint should be mid-grey and slightly see-through, never pure white: start at sRGB 136 and alpha 0.88. Give the road shader paint wear and crack masks. Generate junction markings automatically from lane data. Use US MUTCD sizes for dashes rather than these defaults.

Source: <https://github.com/MacSergey/NodeMarkup/blob/master/IMT/MarkingItems/Style.cs> (confirmed; check: supported)

### 22
Subscriber counts when fetched: Move It 3,559,468; TM:PE 3,512,561; Network Anarchy 1,704,046; Intersection Marking Tool 1,684,497; Node Controller Renewal 1,497,482; Network Multitool 1,365,177; Find It! 2 1,171,189. The look mods are far lower: Relight 417,876, Render It! 385,209, ULOD 365,845, Theme Mixer 2 355,593.

**What to do:** Build order by demand: (1) move/rotate/align anything after placement, (2) lane arrows, lane connections, priority and lights, (3) free placement override, (4) junction shaping and markings, (5) curve tools, (6) asset search. Good visuals must be the default, since only about a tenth as many players install the look mods. Each count is on that mod's own Workshop page.

Source: <https://steamcommunity.com/sharedfiles/filedetails/?id=1619685021> (confirmed; check: supported)

### 23
Node Controller Renewal lets players change node type, slope a junction, and offset, shift, rotate, twist, slope and stretch each road end, plus add crosswalks and U-turns. PC Gamer notes vanilla does not allow sloped intersections.

**What to do:** Build junction meshes that follow a tilted plane from the start, which Cascadia's hills need. Store per-arm corner offset, setback and twist in the road data, with good automatic values and optional handles.

Source: <https://steamcommunity.com/sharedfiles/filedetails/?id=2472062376> (confirmed; check: supported)

### 24
Network Multitool's modes: add, remove, union and split nodes; intersect segments; invert; arrange in a line or circle; even out slope; create loop; create connection; create curve; parallel road. Network Anarchy adds elevation steps of 1-12 m and a maximum segment length (default 96 m), for example 48 m for realistic bridge pillar spacing.

**What to do:** Include even-slope, parallel, smooth curve, ramp loop and split/join in the base road tool. Make elevation step adjustable from 1 to 12 m, and set bridge pier spacing by bridge type rather than by segment length. Network Anarchy details are at Workshop id 2862881785.

Source: <https://steamcommunity.com/sharedfiles/filedetails/?id=2560782729> (confirmed; check: supported)

### 25
Precision Engineering shows angle, distance and height while drawing. CTRL snaps to 5-degree steps, ALT snaps to guidelines, SHIFT shows extra information such as height difference.

**What to do:** Always show length, angle and grade (%) beside the cursor while building roads. Snap to 5 degrees with a modifier key, and draw guide lines extending from nearby roads.

Source: <https://www.github.com/Simie/PrecisionEngineering> (confirmed; check: supported)

### 26
Paradox's road tools page for Cities: Skylines II lists built-in parallel mode with adjustable spacing, grid mode, guides that show slope as a number, a replace tool for adding trees, grass, wide sidewalks or sound barriers, and roundabouts in 4 sizes placed on existing intersections.

**What to do:** Several CS1 mod features are now standard in the genre (inferred). Treat parallel, grid, slope readout, in-place upgrade and drop-on roundabouts as the minimum road toolset.

Source: <https://paradoxinteractive.com/games/cities-skylines-ii/features/road-tools> (single-source; check: supported)

### 27
The guide calls Loading Screen Mod a must-have: with 2,500 assets and 110 mods, loading fell from 10 to 2 minutes on a new PC, saving about 15 GB of RAM, largely by sharing duplicate textures, meshes and materials and loading only used assets. The author rates load time as a bigger quality-of-life gain than fps.

**What to do:** Deduplicate textures and materials by content hash at import, load only assets in use, and stream the rest. Track load time in the automatic benchmark beside fps, and set a limit for it.

Source: <https://steamcommunity.com/sharedfiles/filedetails/?id=465790009> (single-source; check: supported)

## Failed or incomplete checks: read the note before using

### 19
Workshop comment threads, seen only through search summaries, repeatedly fault grass tiling and low-quality cliff textures in realistic themes. One user found the Evergreen LUT's green overbearing, and another LUT author toned down greens as too intense. A LUT author says the screenshots came from the LUT combined with matching map themes, not the LUT alone.

**What to do:** Fix albedo first and grade last. Keep vegetation darker and less saturated than feels natural, check it against the satellite colour layer, break tiling with macro variation and two-scale blending, and use triplanar cliffs. Do not rely on a LUT to rescue wrong base colours.

Source: <https://steamcommunity.com/sharedfiles/filedetails/comments/629040688> (inferred; check: unsupported)

Check note: The cited page (Realistic V1.5.5 Temperate comments) supports only the cliff part: 'cliff textures still look like crap' and 'blurry'. Its author says realistic cliff textures blur close up and repeat when zoomed out. The visible comments contain nothing on grass tiling, Evergreen or toned-down greens. A search summary did mention one Evergreen commenter finding the green too strong and some grass tiling complaints on other pages, but Steam rate-limited me (429), so those remain unconfirmed. The LUT-author statements were not found. The design advice is sensible but rests on inference.

### 20
Forest Brush Revisited's defaults show how players paint natural forest: 150 m brush, 20% strength, automatic density, slope limit 40%. Automatic spacing tests a box with half-width 0.6 x the tree's width, a 0.5 Perlin noise threshold makes clumps, each species has a weight, and scale is random between the asset's min and max.

**What to do:** Use the same rules for our placement and tree brush: spacing proportional to crown width (start at 0.6), noise-driven gaps, weighted species mixes, and a slope cutoff. For Cascadia raise the 40% cutoff (inferred), since conifers hold much steeper ground, and let the rock mask decide instead.

Source: <https://github.com/Sleepy334/ForestBrushRevisited/blob/master/ForestBrushRevisited%201.4/SelectionTool/ForestTool.cs> (confirmed; check: wrong)

Check note: The numbers are right: 150 m, 20%, auto density, slope 40% (SelectionTool/Brush.cs), spacing 0.6 x width, threshold 0.5, random scale between min and max. The clumping claim is wrong. The code calls PerlinNoise(x * n, height * n) with n drawn at random from 0-15 for every candidate tree, and uses height instead of z. That acts as a random rejection, not coherent clumps. Do not copy it. Use fixed-frequency world XZ noise for gaps, for example 30-150 m features (my suggestion). The 40% slope limit is about 22 degrees and is tested per axis, so diagonal slopes can exceed it.

## Not found

- No sourced values found for the sun elevation or time of day used in realistic screenshots. Low sun angle as a cause of realism is unconfirmed here.
- No numeric vanilla or modded fog values (density, start, distance) found. Render It! reads them from the running game, so they are not in its source. Derive fog from real visibility data instead.
- No measured colour values for desaturated greens or for any specific LUT. LUT and theme evidence came from search summaries of Workshop comments; Steam returned HTTP 429 for the Realistic LUT and theme pages. Sampling colours from the satellite layer or real photos would be stronger.
- Road wear and decal packs: no Workshop page for crack, patch or tire-mark decals was reached. Only the ULOD page's mention of tire-mark decals and the marking tool's wear controls support this topic.
- No source ties specific techniques (density, variety, LUT, fog, wear) to how real a screenshot looks. The ranking implied here is inferred from what mods change and what users complain about.
- No measured draw-call counts or frame timings for CS1 found. A PC Games Hardware CPU test confirms a CPU-heavy limit, but its fps figures are in images that could not be read.
- Vanilla tree triangle counts appeared only as a commenter's estimate (about 300-1000) in a search summary, so they were left out of the findings.
- Not opened: Forest Brush Revisited, FPS Booster, Precision Engineering and Lumina Workshop pages, and a Reddit guide on matching popular screenshots (fetch failed). No dedicated realistic water mods were researched beyond Theme Mixer's water parameters.
- Subscriber counts are cumulative current subscriptions on Steam, not active users, and may include old installs.

## Still missing, according to the checker

- Lumina (Workshop id 2983036781) is missing. Relight's own page says it replaces Relight and includes its features and more. Its documentation (https://skylinx.gitbook.io/lumina-for-cs1) describes lighting, fog, shadow and colour-grading control, per a search summary. Use it, not the 2017-18 Relight, as the current modded CS1 look reference. I did not confirm its default values.
- Shadow bias is missing. Relight's page describes a trade-off between shadow acne and detached shadows, and its code varies bias with camera height and sun angle (https://steamcommunity.com/sharedfiles/filedetails/?id=1209581656). Action: scale shadow bias with camera height and sun angle, and add a low-sun, high-zoom benchmark view that checks for both acne and detached contact shadows.
- Vanilla triangle budgets are missing. The performance guide quotes buildings from under 1,000 to about 5,000 triangles (a few at 10-15k), vehicles 500-1,000, and trees from a few hundred to about 2,000 (https://steamcommunity.com/sharedfiles/filedetails/?id=465790009). Action: use these as the CS1 baseline when setting near-mesh budgets. They do not cover LOD meshes.
- A per-asset far-texture number is missing. The Loading Screen Mod developer accepts at most a 512x512 LOD texture per asset in a 4096x4096 atlas (https://steamcommunity.com/workshop/filedetails/discussion/667342976/1639789306562181099). At 512 each, one atlas holds only 64 assets. Action: cap at 512 and default to 64-256 by asset size.
- Cliff texture scale is missing as its own finding. A realistic-theme author says detailed cliff textures blur close up and repeat when zoomed out (https://steamcommunity.com/sharedfiles/filedetails/comments/629040688). Action: blend at least two cliff texture scales by camera distance and check both a close and a far benchmark view.
- Hide It! and Smooth Camera are missing. The guide says the biggest gains from hiding come from very common objects such as roadside props, and that Smooth Camera cuts shadows and props while the camera moves (https://steamcommunity.com/sharedfiles/filedetails/?id=465790009). Action: cull small roadside props early, add a clutter-density setting, and if fps drops while moving, reduce prop and shadow detail only during motion.
- There is no evidence on how modded CS1 looks at a glance: no reference screenshots, forest views, water, rivers, shorelines or distant haze. Fog and water are among the largest parts of a Cascadia view, yet the findings give no numbers for fog start, density or water colour. Gather reference images and sample colours before tuning.
- There are no measured CS1 frame times for a known GPU, resolution and city size. The 40 fps figure is one guide author's opinion. Label the 'beat CS1' target as unmeasured, or test CS1 on the target RX 580 if the user owns it.
- Tree placement density needs a real-forest source. The CS1 cap works out at about 878 trees per km2 over the 17.28 km map, but no finding gives stems per hectare for Cascadian conifer forest. Get that from a forestry agency before fixing per-chunk tree counts.
