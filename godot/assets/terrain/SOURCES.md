# Sources: ground textures

Combined, not hand painted. `tools/assets/ground.py` recolours the downloaded scans below (mean colour, saturation, contrast, roughness), makes them tile, and `godot/dev/bake/pack_textures.gd` packs them into `ground_surface.res` and `ground_detail.res` (12 layers, 2048 px, BC7). `ground_table.gd` is written by the same script.

Both libraries publish under CC0 1.0. Pages: `https://ambientcg.com/view?id=<asset>` and `https://polyhaven.com/a/<asset>`.

| Layer | Made from | Library |
|---|---|---|
| coastal_grass, dry_grass | Grass004 | ambientCG |
| conifer_floor | brown_mud_03 with needles and twigs drawn over it by `tools/assets/forest_floor.py` | Poly Haven, created |
| mossy_floor | The conifer floor above with moss cushions shaped by Moss001, `forest_floor.py` | ambientCG, created |
| slash | Ground071, with extra debris added by the script | ambientCG |
| river_gravel | ganges_river_pebbles | Poly Haven |
| sand, wet_sand | Ground080 | ambientCG |
| cliff | Rock030 | ambientCG |
| mossy_rock | aerial_rocks_04 | Poly Haven |
| dirt_track | rocky_trail | Poly Haven |
| mud | brown_mud_03 | Poly Haven |

Created at run time, no file: the breakup noise in `world/terrain/terrain_renderer.gd` (FastNoiseLite).
Ground colour and tree cover come from the map file; `tools/mapbake/fetch.py` names where it downloads them.
