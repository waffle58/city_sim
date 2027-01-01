# Sources: vegetation

Downloads are CC0 1.0. Pages: `https://ambientcg.com/view?id=<asset>` and `https://polyhaven.com/a/<asset>`.

| Asset | Kind | Made from |
|---|---|---|
| Needle and twig cards (`foliage_*.res`) | combined | Composed by `tools/assets/boughs.py`; LeafSet019 (ambientCG) among the inputs |
| Alder leaf cards | combined | LeafSet024 (ambientCG), `boughs.py` |
| Bark layers: spruce, hemlock, Douglas-fir, alder, snag | combined | Bark004, Bark014, Bark001, Bark006, Bark002 (ambientCG), recoloured by `boughs.py` |
| Tree meshes, `tree_table.gd` | created | `tools/assets/trees.py`, `godot/dev/bake/bake_meshes.gd` |
| Impostor and canopy textures | created | Baked from the tree meshes: `bake_impostors.gd`, `bake_canopy.gd`, `pack_impostors.py`, `pack_canopy.py` |
| Impostor outlines (`impostor_hulls.res`) | created | Measured from the impostor atlas by `godot/dev/bake/bake_hulls.gd` |
| Fern | downloaded, recoloured | fern_02 (Poly Haven); meshes by `tools/assets/undergrowth.py` |
| Grass and flower cards (`meadow_albedo.res`) | created | Drawn by `tools/assets/meadow.py`, packed by `pack_textures.gd`; no photo or scan |
| Salal | combined | LeafSet022 (ambientCG), `undergrowth.py` |
| Driftwood, log, boulders, stump | downloaded, simplified | dead_tree_trunk_02, dead_tree_trunk, rock_moss_set_02, tree_stump_01 (Poly Haven); `undergrowth.py`, `bake_scans.gd` |
| Undergrowth textures (`undergrowth_albedo.res`, `undergrowth_normal.res`) | combined | From the fern, salal, driftwood, log, boulder and stump sources above, packed by `pack_textures.gd` |
| Needle litter scatter (no file) | created | Drawn at run time by `world/vegetation/scatter.gd` |
| Conifer needle card inputs (`fir_tree_01_twig_*`, used in `foliage_*.res`) | downloaded | fir_tree_01 (Poly Haven, confirmed by the user 2027-01-01), read by `boughs.py` from `resourcetemp/textures` |
| Grass layer of `undergrowth_albedo.res`, `undergrowth_normal.res` (`grass_medium_02_*`) | downloaded | grass_medium_02 (Poly Haven, confirmed by the user 2027-01-01), read by `undergrowth.py` from `resourcetemp/textures` |
