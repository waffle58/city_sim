# Concrete PBR slot

This folder is the default concrete material source slot. The renderer currently uses the shared world-space shader with a subtle procedural fallback until texture maps are added.

Recommended files:
- `albedo.png`: seamless sRGB base-color map.
- `normal.png`: seamless OpenGL (+Y) tangent normal map, imported as a normal map.
- `orm.png`: packed linear map; R = ambient occlusion, G = roughness, B = metallic. Concrete should normally have metallic near zero.

Assign the imported textures to the matching uniforms in `material.tres`:
- `albedo_texture`
- `normal_texture`
- `orm_texture`

Target 2048×2048 initially. Use 4096×4096 only if close-up testing shows a visible benefit. Keep source maps seamless and authored for the same physical tile size. Do not create per-road or per-segment copies.

Record the source URL, creator, license, download date, and any modifications here before committing third-party maps. Prefer CC0 assets.
