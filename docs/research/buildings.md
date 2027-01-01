# Buildings: research (Block 2)

Rewritten 2027-01-01. Nothing was downloaded into the project. Tags: **[page]** = opened; **[search]** = search-result summary only; **unverified** = not checked.
Page answers came through a summarising fetch tool; read licence files before shipping. The design proposals below are ours, not sourced facts.

## Ranked recommendation

1. **Build our own generator in Rust, with presets saved like road profiles.** Footprint, floors, facade bays, roof, materials. No open project found that does this in Godot with a usable licence for all parts.
2. **Textures from ambientCG and Poly Haven (CC0)**, plus our own trim sheets for windows and doors.
3. **Named buildings: model our own generic versions** from public-domain drawings (HABS/HAER) and photos; rename and remove signage.
4. **Kits (Kenney, KayKit) only as blockout placeholders**; they are stylised.

## 1. Sources for named and notable buildings

- **HABS/HAER/HALS** (measured drawings, photos, histories; materials made for the programme are public domain) [page] https://www.nps.gov/subjects/heritagedocumentation/collection.htm . The Library of Congress notes that some items may be restricted, so check each record [search] https://www.loc.gov/collections/historic-american-buildings-landscapes-and-engineering-records/about-this-collection/
- Washington lighthouses: Point Wilson (1914) and Admiralty Head (1903); HAER WA-171 photos of Point Wilson [search] https://www.nps.gov/maritime/inventories/lights/wa.htm
- Gig Harbor net sheds: one-storey wood frame on pilings over water; Skansie shed dates to 1910; one shed listed at about 1,440 sq ft [search] https://gigharborwa.gov/407/Historic-Netsheds . HAER drawings reported commissioned, not seen (**unverified**).
- False-front main streets (La Conner, Coupeville), canneries (Anacortes), Craftsman bungalows [search] https://dahp.wa.gov/node/453 . The DAHP false-front page is under construction (1880 to 1910 only) [page] https://dahp.wa.gov/node/427
- Rights: US copyright does not stop pictures of a publicly visible building (17 U.S.C. 120(a)) [search] https://uscode.house.gov/us/usc/t17/s120/ . Whether that covers a 3D game model, and trademark or trade dress on business buildings, is **unverified**. Not legal advice.
- Footprints for real places: Microsoft US footprints and Overture buildings are ODbL (attribution and share-alike duties on the data) [search] https://github.com/microsoft/USBuildingFootprints , https://docs.overturemaps.org/guides/buildings

## 2. Textures

- ambientCG: all assets CC0, raw files may ship in a game [page] https://docs.ambientcg.com/license/
  - Wood siding 010, 011, 013 [search] https://ambientcg.com/view?id=WoodSiding010
  - Roofing tiles (013 A, 014 A, Substance 001) [search] https://ambientcg.com/view?id=RoofingTiles014A
  - Corrugated steel 001 to 008 [search] https://ambientcg.com/view?id=CorrugatedSteel005
  - Some asset pages say "Public Domain" instead of CC0; the site licence page says CC0.
- Poly Haven: CC0 [page] https://polyhaven.com/license . Weathered plank siding, weathered brown planks, corrugated iron [search] https://polyhaven.com/a/weathered_plank_siding
- Fake window interiors: interior-mapping shaders for Godot 4, some listed MIT [search] https://godotshaders.com/shader/interior-mapping-shader/ (licence per shader **unverified**). Room images must be our own or CC0.

## 3. Procedural buildings with player manipulation

### Libraries and tools

| What | Licence | Use |
|---|---|---|
| `geo-buffer` 0.2.0, straight skeleton buffering (Rust) | Apache-2.0 [page] https://docs.rs/crate/geo-buffer/latest | Candidate; last release 2023; roof faces support **unverified** |
| `straight-skeleton` 0.2.1 (Rust, has roofs) | **GPL-2.0-or-later** [page] https://docs.rs/crate/straight-skeleton/latest | Do not link unless the game is GPL |
| bpypolyskel (hipped roofs from footprints) | **GPL-3.0** [page] https://github.com/prochitecture/bpypolyskel | Reference only |
| building_tools (Blender: floors, windows, doors, roofs, stairs) | MIT, v1.0.13 [page] https://github.com/ranjian0/building_tools | Good feature checklist; offline kit authoring |
| Buildify (Blender geometry nodes) | free base version; terms **unverified** https://paveloliva.gumroad.com/l/buildify | Check before using output |
| WaveFunctionCollapse | MIT; sample tiles excluded [page] https://github.com/mxgmn/WaveFunctionCollapse | Facade detail variation |
| GodotInGameBuildingSystem | MIT [search] https://github.com/aurodev/GodotInGameBuildingSystem | Player placement and save example |
| ProtonGraph | MIT, experimental [search] https://github.com/belzecue/protongraph | Low priority |

Kits [page]: Kenney Building Kit, CC0, over 80 models, OBJ/FBX/glTF https://kenney-assets.itch.io/building-kit . KayKit City Builder Bits, CC0, 32+ free models, cartoon style https://kaylousberg.itch.io/city-builder-bits

### Player tools (proposal)

- Draw or drag a footprint on a lot, snapped to road frontage.
- Handles for floor count and bay width; per-face facade style; roof type and pitch.
- Add wing, porch, false front, dormer, piling base.
- Material swatches, reroll seed, copy style to neighbour, "save as preset".

### Generator shape (proposal)

Mass (footprint extruded, wings) -> faces -> floors -> bays -> parts -> roof. Deterministic from preset + footprint + seed, so only those are saved. Flat and gable roofs on rectangles first; skeleton hips later. Near: parts instanced; far: one box and roof with baked facade colours.

## 4. Research and open projects

- Müller et al. 2006, CGA shape grammar: the basis of split rules [search] https://course.khoury.northeastern.edu/cs5150f14/readings/muller_buildings.pdf
- Lipp, Wonka, Wimmer 2008: visual, direct editing of grammars; closest to player editing [search] https://cg.tuwien.ac.at/research/publications/2008/LIPP-2008-IEV
- Nishida et al. 2016: sketch to procedural building [search] https://cs.purdue.edu/cgvlab/www/publications/nishida2016interactive
- Vanegas et al. 2012: inverse design, set goals and solve parameters [search] https://www.cs.purdue.edu/homes/bbenes/papers/Vanegas12ToG.pdf
- Townscaper: player places blocks, wave function collapse fits parts [search] https://www.gamedeveloper.com/game-platforms/how-townscaper-works-a-story-four-games-in-the-making
- Infinigen: BSD-3, Blender; mainly interiors and nature for our purposes [search] https://infinigen.cs.princeton.edu/docs/latest/index.html
- Cities: Skylines II asset editor (December 2025): imported meshes on an 8 m cell grid, not procedural [search] https://www.pcgamer.com/games/city-builder/cities-skylines-2-finally-gets-its-asset-editor-in-a-parting-gift-from-the-series-original-developers/

## 5. Preset catalogue

Store like `RoadProfile` in `c:\Projects\city_sim\crates\sim\src\roads.rs`: a serde struct with `id`, `name`, `category`, serde defaults for older saves, and a list held by the simulation.

Fields: `footprint_min/max` (m), `floors_min/max`, `floor_height`, `ground_floor_height`, `roof` (flat, gable, hip, shed), `pitch`, `eave`, `false_front_height`, `bay_width`, `window_style`, `door_style`, `wall_material`, `roof_material`, `trim_colour`, `porch`, `foundation` (slab, plinth, pilings), `setback`, `use`.

Starter presets (sizes are our targets, not survey data):

| Preset | Footprint (m) | Floors | Roof | Look |
|---|---|---|---|---|
| Coastal cottage | 8 x 10 | 1 | gable | clapboard, porch |
| Craftsman bungalow | 9 x 13 | 1.5 | low gable | shingle, deep eaves |
| Foursquare house | 10 x 10 | 2 | hip | clapboard |
| False-front shop | 8 x 18 | 1 to 2 | gable behind parapet | shiplap |
| Brick main-street block | 15 x 25 | 2 to 3 | flat | brick, big ground windows |
| Net shed | 8 x 16 | 1 | gable | weathered planks, pilings |
| Cannery | 20 x 50 | 1 to 2 | gable | corrugated metal, pilings |
| Grange hall | 10 x 18 | 1 | gable | white clapboard |
| Schoolhouse | 14 x 20 | 2 | hip | clapboard or brick |
| Fire station | 16 x 20 | 2 | flat | brick, bay doors |
| Warehouse | 25 x 40 | 1 | shed or low gable | metal |
| Apartment block | 18 x 30 | 3 to 5 | flat | stucco or brick |

## Corrections to the previous pass

- Kit-based presets are no longer the recommendation.
- Named-building sources are now identified (HABS/HAER, local inventories).
- Avoid the GPL roof libraries.
