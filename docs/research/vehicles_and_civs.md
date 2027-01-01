# Vehicles and civilians: research (Block 1)

Rewritten 2027-01-01. Nothing was downloaded into the project. Tags:
**[page]** = the page was opened; **[search]** = search-result summary only; **unverified** = not checked.
Page answers came through a summarising fetch tool, so read the licence file itself before shipping.
kenney.nl, opengameart.org and superhivemarket.com refused fetches (403) in this pass.

## Ranked recommendation

1. **Vehicles: make our own.** One parametric body generator (side and plan profiles lofted into a shell, shared wheels, shared material slots), saved as presets like road profiles. This is our recommendation, not a sourced fact: no realistic, consistent, unbranded, CC0 vehicle family was found. Use Kenney Car Kit as a stylised placeholder only.
2. **Civilians: Microsoft Rocketbox** (MIT, 115 realistic rigged avatars, four levels of detail, one family). Bake to vertex animation textures for crowds.
3. **Animation: one skeleton for every civilian.** Rocketbox's own clips first; retarget anything else in Godot.
4. **Pathfinding: our own lane graph in the Rust sim**, IDM car following plus MOBIL lane changes, then a contraction-hierarchy crate when graph size demands it. Do not use engine agents for city-scale traffic.

## 1. Vehicle analogs (design proposal, ours)

Fake names are not checked for trademark clashes (**unverified**). Sizes are our targets, rounded, not sourced.

| Preset (fake maker + model) | Reads as | L x W x H (m) |
|---|---|---|
| Kestrel Marten | compact hatchback | 4.3 x 1.8 x 1.5 |
| Halvard Sound | mid-size sedan | 4.8 x 1.85 x 1.45 |
| Halvard Cascade | all-wheel-drive wagon | 4.8 x 1.85 x 1.65 |
| Orrin Bitterroot | full-size pickup | 5.8 x 2.05 x 1.95 |
| Orrin Carrier | delivery van | 5.9 x 2.05 x 2.6 |
| Brannock T7 | box truck | 9 x 2.5 x 3.5 |
| Brannock Timberline | log truck with trailer | 20 x 2.6 x 4 |
| Penrose Metro 40 | city transit bus | 12.2 x 2.6 x 3.2 |
| Penrose Scholar | school bus | 12 x 2.5 x 3.1 |
| Dunmore Pumper | fire engine | 9.5 x 2.55 x 3.1 |
| Dunmore Responder | ambulance | 6.7 x 2.4 x 2.8 |
| Brannock Hauler | refuse truck | 10 x 2.55 x 3.5 |

Road-design envelopes to check lane and turn geometry against (AASHTO values reproduced by the National Academies, [search], table garbled, check the original): passenger car class about 19 x 7 x 4.25 ft; single-unit truck 30 ft long, 8 ft wide; city bus 40 x 8.5 x 10.5 ft; WB-67 semitrailer about 74 to 75 ft long. https://nap.nationalacademies.org/read/23379/chapter/16

### Debranding limits (not legal advice)

- A fake name and no badge is not automatically enough: vehicle shape can be claimed as trade dress. In the US trade commission case on the Mahindra Roxor, the first design was found to infringe Jeep trade dress and a redesigned one was not [search]. https://jalopnik.com/1828088396 and https://dirtlegal.squarespace.com/blog/2018/10/8/fca-mahindra-lawsuit (low-grade sources; check the records).
- AM General v. Activision (2020): Humvees in Call of Duty were held protected expression [search]. https://www.finnegan.com/en/insights/blogs/incontestable/in-legal-warfare-over-humvee-trademarks-the-first-amendment-goes-beyond-the-call-of-duty-in-dismissing-am-generals-claims.html
- Jack Daniel's v. VIP Products (2023) narrowed that test where a mark is used to identify the user's own goods; it did not decide the game case [search]. https://www.dwt.com/insights/2023/06/scotus-jack-daniels-trademark-rogers-test
- Rule for us: copy the class, not one model. Blend at least two real references per preset; no grilles, lamp signatures or badges from any single maker.

## 2. Vehicle sourcing

### Make our own (recommended)

- Output made with Blender is ours; the GPL covers the program, and scripts using Blender's Python API are GPL if published [search]. https://www.blender.org/support/faq/ . A generator written in our own Rust or GDScript avoids the script question.
- Reference design: three.js `CarGenerator` (lofted low-poly sedan and SUV, instanced, paint, glass, tyres and lamps picked by part id) [page]. https://threejs.org/docs/pages/CarGenerator.html.md ; source https://github.com/mrdoob/three.js/blob/master/examples/jsm/generators/city/CarGenerator.js ; three.js is MIT [page] https://raw.githubusercontent.com/mrdoob/three.js/master/LICENSE
- Method to copy [page, source file]: body cross-sections at profile stations (z, half-width, shoulder, deck), five points per side, mirrored and capped; extra stations around each axle cut circular wheel arches; lathed wheels; a per-vertex part id drives paint, glass, tyre, trim and lamp materials. A preset is then just a station table plus wheel data.
- Paid Blender generators: Vehicle Forge (listed GPL, low poly) and Cargen (commercial) [search]. https://superhivemarket.com/products/vehicle-forge/docs , https://superhivemarket.com/products/cargen-car-generator-for-blender

### Ready-made

| Source | Licence | Verdict |
|---|---|---|
| Kenney Car Kit | CC0, "over 40 models", OBJ/FBX/glTF [page] https://kenney-assets.itch.io/car-kit | Consistent, stylised. Placeholder. |
| Mint CC0 library | page says CC0; 48 car models, textured GLB, 1,952 to 19,998 triangles [page] https://mint.gg/free-3d-car-models | Possibly realistic. Authorship per model not stated, and the site sells AI generation. Needs per-model inspection. |
| Quaternius Cars / Public Transport | CC0; 8 cars, 12 transport models, untextured [page] https://quaternius.com/packs/cars.html , https://quaternius.com/packs/publictransport.html | Small, stylised. |
| RgsDev vehicles pack (39.6k triangles total) | **Conflicting**: Sketchfab field says CC BY 4.0, description says CC0 [page] https://sketchfab.com/3d-models/free-low-poly-vehicles-pack-cb7640039e7a40679a53be705ebff50e | Treat as CC BY until the author says otherwise. |
| Carla simulator assets | CC BY (code MIT) [page] https://raw.githubusercontent.com/carla-simulator/carla/master/README.md | Realistic; we have not checked for real brands, poly cost or export effort. |
| Synty | paid; any engine; bans AI use and sharing sources [page] https://syntystore.com/pages/end-user-licence-agreement | Stylised. |
| Objaverse | per object: mostly CC BY, some non-commercial [search] https://huggingface.co/datasets/allenai/objaverse | Provenance risk; avoid. |
| ShapeNet | non-commercial research only [search] https://huggingface.co/datasets/ShapeNet/ShapeNetCore | Do not use. |

No open-licensed ferry or log truck found [search]; both matter for a Washington coast, so make them.

## 3. Civilian sourcing

1. **Microsoft Rocketbox** https://github.com/microsoft/Microsoft-Rocketbox
   - MIT, copyright Microsoft 2020; keep the notice [page] https://raw.githubusercontent.com/microsoft/Microsoft-Rocketbox/master/LICENSE.md
   - 115 avatars, FBX with textures, 417 compatible animations, repository archived [page].
   - LODs about 10,000 / 5,000 / 2,500 / 500 triangles, textures usually 2048 px (head and body), about 53 to 56 body bones plus facial bones [page] https://www.frontiersin.org/journals/virtual-reality/articles/10.3389/frvir.2020.561558/full
   - To check by opening files: clothing suited to a rainy coast, age range, Godot import, whether every avatar ships all four LODs. **unverified**
2. **MakeHuman / MPFB2**: core assets CC0, no attribution; MPFB code GPL, MakeHuman AGPL [page] https://static.makehumancommunity.org/about/license.html . Lower-resolution proxies exist on export [search] https://static.makehumancommunity.org/mpfb/docs/exporting.html . Check third-party clothes one by one. Best route if we need our own wardrobe (rain gear, work wear).
3. **Quaternius Universal Base Characters**: CC0, 11.5k triangles, humanoid rig [page] https://quaternius.itch.io/universal-base-characters . Needs our own LODs and clothes.
4. **Kenney Mini Characters**: stylised; does not match realistic vehicles. https://kenney.nl/assets/mini-characters (licence not re-opened: **unverified**).
- Mixamo: royalty free in games, raw files must not be redistributed [search] https://community.adobe.com/questions-696/mixamo-faq-licensing-royalties-ownership-eula-and-tos-589400 . Keep out of an open repository.

### Animation

- Universal Animation Library: CC0, 120+ clips, FBX/GLB/Blend [page] https://quaternius.com/packs/universalanimationlibrary.html
- CMU motion capture: usable commercially, no reselling the data itself; converted copies can carry other licences [search] https://paperswithcode.com/dataset/cmu-motion-capture
- Godot retargets through `BoneMap` and `SkeletonProfileHumanoid` [page] https://docs.godotengine.org/en/stable/tutorials/assets_pipeline/retargeting_3d_skeletons.html
- Crowds: Godot VAT plugin, MIT, Godot 4.5+, mesh under 8192 vertices, under 8192 frames, no blending between clips [page] https://github.com/antzGames/godot_vertex_animation_textures_plugin . Rocketbox's 2,500 and 500 triangle levels should fit (inference).

## 4. Consistency rules (ours)

- Metres, one forward axis, origin on the ground at centre. Every import passes a size check against the preset table and a 1.75 m reference adult.
- Vehicles: one generator, one topology, fixed slots (paint, glass, tyre, rim, lamp, trim), named wheel nodes, LOD set at fixed triangle budgets (for example 5,000 / 1,200 / 300).
- Civilians: one family, one skeleton, one texture layout, the same LOD tiers. Do not mix families on screen at close range.
- One material shader for each group, so weather wetness and night lighting behave alike.

## 5. Pathfinding

### Vehicles

- Graph from our road profiles: one node and edge set per lane, connectors through junctions, turn rules baked into connectors.
- Route cost from several terms. Cities: Skylines II uses time, comfort, behaviour and money; the first game chose by straight-line proximity [search] https://admin-forum.paradoxplaza.com/forum/developer-diary/development-diary-2-traffic-ai.1591141/latest . Its developers later tied large-city CPU cost to pathfinding frequency [search], so budget and cache routes from the start.
- Car following: Intelligent Driver Model, Treiber, Hennecke, Helbing 2000 [search] https://arxiv.org/abs/cond-mat/0002177 . Lane changes: MOBIL [search] https://fis.tu-dresden.de/portal/en/publications/modeling-lanechanging-decisions-with-mobil(ba8d3782-d462-4da9-90c8-da96007748f4).html
- `pathfinding` 4.18.2, Apache-2.0/MIT (A*) [page] https://docs.rs/crate/pathfinding/latest
- `fast_paths`, Apache-2.0/MIT, contraction hierarchies; any graph or weight change needs preparing again (faster with a saved node order); turn restrictions not mentioned [page] https://raw.githubusercontent.com/easbar/fast_paths/master/README.md . A city being edited should start with plain A*.

### Pedestrians

- Sidewalk and crossing graph from the same road profiles; navmesh only for plazas and parks.
- `landmass` (navmesh, A*, local avoidance), Apache-2.0/MIT [page] https://docs.rs/crate/landmass/latest
- `polyanya` (any-angle navmesh paths, layers), MIT/Apache-2.0 [page] https://docs.rs/crate/polyanya/latest
- RVO2 (reciprocal avoidance), Apache-2.0 [page] https://gamma.cs.unc.edu/RVO2/
- Godot `NavigationAgent3D` avoidance does not affect pathfinding and assumes cooperative agents [page] https://docs.godotengine.org/en/stable/tutorials/navigation/navigation_using_navigationagents.html
- Transit trips: RAPTOR crates `vulture`, `solari` (Apache-2.0), `blaise` (MIT) [search] https://docs.rs/crate/vulture/latest

### Reference projects

- A/B Street: Apache-2.0 traffic simulator with editable streets [page] https://github.com/a-b-street/abstreet
- SUMO: EPL-2.0 (GPL secondary) [search] https://sumo.dlr.de/docs/Libraries_Licenses.html . Study it; do not link it.

## Next actions

1. Open a few Rocketbox avatars and test one through Godot import and VAT.
2. Prototype the vehicle generator with sedan, pickup and bus; review silhouettes.
3. Write the size table into one data file used by both generator and road geometry.

## Corrections to the previous pass

- Car Kit plus Mini Characters is no longer the recommendation: both are stylised.
- Quaternius Universal Base Characters page was opened; triangle count is 11.5k.
- The RgsDev pack licence conflicts between listings; it is not safely CC0.
