# Terrain material placeholders

`default/material.tres` uses shared world-XZ metre coordinates and blends
grass, soil, and rock PBR maps by terrain slope. The current PNGs are generated
placeholders, not final art; replace each material's `albedo.png`, `normal.png`,
and `orm.png` with licensed seamless maps. Keep the existing file names and
map channel conventions, or update the material resource and shader together.

- Albedo: sRGB base color.
- Normal: tangent-space OpenGL (+Y) normal.
- ORM: linear packed channels — R = AO, G = roughness, B = metallic.

The default texture scale is 8 m per tile and the normal response is restrained
to avoid exaggerating low-relief terrain. Material changes should be checked
under both direct sun and the project's PSSM shadows.
