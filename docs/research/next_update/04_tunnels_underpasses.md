# Tunnels and underpasses without voxels

**seen** = page or search snippet; **inferred** = unverified.

| Finding | Source | Mark |
|---|---|---|
| Unity terrain holes are a mask texture (heightmap resolution minus 1); shader clips; collider excludes holes; jagged edges hidden with meshes; caves modelled separately | https://docs.unity3d.com/Manual/terrain-PaintHoles.html | seen (snippet) |
| Godot HTerrain plugin does the same: hole mask, ground shader discards | https://hterrain-plugin.readthedocs.io/ | seen (snippet) |
| CS2: road becomes fully underground around -12.5 m; shallower leaves it open-roofed | https://buzzaria.pages.dev/posts/how-to-build-tunnels-in-cities-skylines-2 (low-grade guide) | seen (snippet), unverified |
| CS players set both ends underground then use constant slope (via Anarchy mod) for long level tunnels | https://steamcommunity.com/app/949230/discussions/0/601891576389664934 | seen (snippet, mapping unverified) |
| CS1: placing tunnels needs the underground view; confusing to players. Some build the buried part first to stop it popping up | https://steamcommunity.com/app/255710/discussions/0/355043117525858258 | seen (snippet, mapping unverified) |
| CS2 reports: underwater tunnel filled with water; yellow-screen tunnel pass on integrated GPUs | https://steamcommunity.com/app/949230/discussions/0/3937895474112647793 | seen (snippet, mapping unverified) |

## Design implications (inferred)
- No underground view: elevation keys (PgUp/PgDn) show a depth readout and a ghost of the buried part drawn through terrain (depth test off, dashed).
- Auto-structure by cover depth: cut (shallow) -> retaining walls -> covered tunnel once cover is at least clearance (about 4.9 m / 16 ft) plus roof (about 1 m). Show which applies at the cursor.
- Hole: mask texture covering only the portal mouths (not the whole bore); tunnel interior is a closed inward-facing mesh; portal headwall and wing walls overlap the hole edge by at least one terrain cell to hide aliasing. Also apply the mask to ground cover, trees, terrain shadow and far LODs.
- Hole must follow terrain LOD: snap hole edges to coarsest-LOD vertices or keep portal chunks at full detail.
- Arched underpass: embankment raised over the road plus an arch barrel; no hole needed when the upper road sits on fill.
- Refuse, with a reason: tunnel below water table/sea level or under a lake or river with too little cover; portal on too-flat ground.
- Edits above a tunnel must not breach it (min cover constraint on terrain brushes).
- Done when: capture from 8 angles shows no sky or underworld through the portal, night/shadow inside is dark with emissive lamps, save/load/undo restore the hole, bulldoze closes it.
