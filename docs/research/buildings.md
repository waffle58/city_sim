# Buildings: research (Block 2)

Clock: block start 2027-01-01 11:56:34 CST. Search-result pages only; nothing downloaded into the project. Items marked **unverified** were not checked on the source page.

## Ranked recommendations

1. **Build the preset catalogue on Kenney modular packs (CC0).** Modular Buildings (90+ models, CC0, OBJ/FBX/glTF) for houses; Building Kit (80+ models, walls, doors, windows); City Kit (Commercial) for shops. Same family as the vehicle/civ baseline, so scale and style match. Sources: https://kenney-assets.itch.io/modular-buildings ; https://kenney-assets.itch.io/building-kit ; https://kenney.nl/assets/city-kit-commercial
2. **Player-editable procedural buildings: split-grammar model.** The Müller et al. CGA shape grammar idea (split a footprint into floors/facades, then apply rules) is the standard. Implement a small Rust or GDScript rule set, not a full CGA engine. Reference implementation: a university "Procedural Building Generator" (Müller-based, incomplete): https://cs.utexas.edu/~fussell/courses/cs384g-fall2011/projects/final/artifacts/alim/graphics.htm (licence: **unverified**).
3. **Textures: CC0 PBR sets.** 3dtextures.me brick sets (CC0, seamless PBR, Godot-compatible): https://3dtextures.me/2026/04/29/wall-brick-028-free-seamless-pbr-texture/ . Meshy texture library (listed CC0, sourced from ambientCG): https://www.meshy.ai/textures/red-brick . Check each download page for the CC0 tag before shipping.
4. **Named-building sourcing:** not resolved in this pass. Named or landmark buildings (e.g. a lighthouse, a harbour shed) need their own search; **unverified**.

## (a) Sourcing for named/notable building types

- Kenney Modular Buildings: townhouse and house modules, CC0. https://kenney.nl/assets/modular-buildings
- Kenney City Kit (Commercial): commercial and skyscraper pieces, CC0, compatible with City Kit (Roads). https://kenney.nl/assets/city-kit-commercial
- City Kit (Suburban): 35 to 40 models, CC0, OBJ/FBX/DAE/STL/glTF. https://www.kenney.nl/assets/city-kit-suburban
- Loafbrr Building Kit 1: CC0 per listing, includes Godot files. https://loafbrr.itch.io/building-kit-1 (licence: **verify**)
- Lighthouse, harbour, cannery, church, school: **unverified**, no results.
- Poly counts for all packs: **unverified**.

## (b) Building textures and licences

- 3dtextures.me: CC0, commercial use, no attribution; brick and wall sets. https://3dtextures.me/tag/brick/
- Meshy texture library: red brick sets, listed CC0, 1K to 4K PBR (base colour, normal, roughness); Meshy credits ambientCG. https://www.meshy.ai/textures/red-brick
- OpenGameArt seamless brick sets: CC0 listed, 512 px, low res for facades. https://opengameart.org/content/seamless-brick-textures
- Texture Box: 600+ free PBR sets, mixed licences; check each. https://www.cgchannel.com/2020/02/get-over-100-sets-of-free-pbr-textures-from-texture-box/
- CGTrader "Royalty Free License" textures are not CC0 by default: do not ship without reading the terms.

## (c) Procedural buildings with player editing tools

- Split grammar / CGA: Müller et al. (ACM, 2006), DOI https://www.doi.org/10.1145/1141911.1141931 (paper; licence n/a).
- Commercial reference: CityEngine uses CGA rules (proprietary): https://doc.arcgis.com/en/cityengine/2021.0/get-started/get-started-about-cityengine.htm
- Unity paid: Genustruct, building generator with "re-roll or bulldoze" buildings in a city mode; price/licence **unverified**: https://www.fab.com/listings/adacc9d7-b7be-40a2-8810-425db7f8bca0 (listing not opened; **unverified**).
- Recommended player tools: footprint draw, floor count slider, facade style picker, re-roll seed, "bulldoze and rebuild" action.

## (d) Existing research and open projects

- godot-watabou-city (Godot 4 importer for Watabou city JSON, MIT): https://godotengine.org/asset-library/asset/edit/7288 (licence from listing, **verify**).
- t-mw/citygen and t-mw/citygen-godot (Godot 3 GDScript port): https://github.com/t-mw/citygen-godot ; licence **unverified**.
- thomthom/citygen (SketchUp city generator): https://github.com/thomthom/citygen ; licence **unverified**.
- CityCrafter3D for Godot 4: https://immaculate-lift-studio.itch.io/citycrafter3d-for-godot-4 ; licence **unverified**.
- Kenney Starter Kit City Builder (Godot store): https://store.godotengine.org/asset/kenney/starter-kit-city-builder/ ; licence **unverified** (likely CC0).
- Note: no search result showed a Cities: Skylines building editor with CGA-style rules; **unverified**.

## (e) Preset catalogue (profile format, like road profiles)

Save as `docs/research` catalogue, one row per preset. Proposed fields:

- `id` (string), `name` (generic, e.g. "Harbour shed"), `category` (house, shop, civic, industrial, harbour)
- `footprint_m` (w, d), `floors` (min, max), `height_m`, `roof` (gable, hip, flat, shed)
- `facade_style` (brick, clapboard, shingle, concrete), `texture_set` (id)
- `kit_base` (Kenney module list), `lod_far` (impostor id), `cost_budget` (draw calls)
- `tags` (coastal, rain, wood), `license` (CC0 source), `source_url`

Example presets (generic names, no real sites): Coastal cottage, Main-street shop, Harbour shed, Two-storey boarding house, Cannery annex, Fire station. Each is a profile; no real building copied.

## Trademark and design risk

- Named or branded buildings (real businesses, landmarks with trademarked signage) need debranding. Keep facades generic and avoid logos, exact colours of brands.
- Kenney, Quaternius, 3dtextures.me and Meshy are CC0 or similar; the risk is low, but check each download page.

## Caveats

- Search snippets only; no page fetched in full.
- Poly counts, exact licences for open projects, and named-building sources are **unverified**.

## Realistic coastal building sourcing (ranked, checked 2027-01-01)

Named coastal types (lighthouse, cannery, harbour shed, church, school) had no verified realistic pack in this pass; treat as **unverified** until pages are opened.

1. **Kenney City Kit Suburban** (CC0 1.0, no attribution required; 35 to 40 models, OBJ/FBX/DAE/STL/glTF): https://www.kenney.nl/assets/city-kit-suburban and https://opengameart.org/content/city-kit-suburban. Stylised, but one family with City Kit Roads and City Kit Commercial (https://kenney.nl/assets/city-kit-commercial) and Industrial.
2. **Make-our-own, Blender scripts**: script licence depends on author; Blender itself is GPL. No specific script verified: **unverified**.
3. **Meshy** for facade or prop concepts only: free-plan output CC BY 4.0 with attribution (https://intercom.help/meshy/en/articles/16102098-can-i-use-meshy-assets-commercially). Not a consistent family source.
4. **Texture sources** for realistic facades (brick, clapboard, shingle): not checked in this pass; **unverified**.

Note: a named building (real cannery, lighthouse) needs debranding and a generic preset, not a copied model. Licence of any real-building mesh: **unverified**.
