# Sources: road textures

`tools/assets/ground.py` recolours the downloaded surfaces below (mean colour, saturation, contrast, roughness), makes them tile, and `godot/dev/bake/pack_textures.gd` packs them into `road_surface.res` and `road_detail.res` (3 layers, 2048 px). `road_table.gd` is written by the same script.

The script reads all three from its Poly Haven folder. Poly Haven publishes under CC0 1.0. Pages: `https://polyhaven.com/a/<asset>`.

| Asset | Kind | Made from |
|---|---|---|
| asphalt_fresh layer | downloaded, recoloured | clean_asphalt (Poly Haven) |
| asphalt_worn layer | downloaded, recoloured | asphalt_01 (Poly Haven) |
| concrete layer | downloaded, recoloured | brushed_concrete (Poly Haven) |
| Markings (`markings.res`) | created | Drawn by `ground.py` (`markings()`) from shapes and seeded noise; no outside material |
