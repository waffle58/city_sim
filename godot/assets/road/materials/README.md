# Road material catalogue

Shared visual resources live under this Godot project folder and are loaded through stable `res://assets/road/materials/...` paths.

## Layout
- `shared/`: shared road shader and detail-variation placeholder.
- `asphalt/default/`: default asphalt ShaderMaterial and placeholder PBR maps.
- `concrete/default/`: default concrete ShaderMaterial and placeholder PBR maps.
- `markings/masks/`: placeholder masks for future stop lines, crosswalks, and arrows.

## Map convention
- Albedo: sRGB base color.
- Normal: tangent-space OpenGL (+Y) normal.
- ORM: linear packed channels — R = AO, G = roughness, B = metallic.
- Detail variation: shared low-contrast grayscale modulation.

## Mapping
Road ribbon UVs are road-aligned: U follows centerline distance, V follows lateral distance across the cross-section. Both are measured in world units and scaled in the shared shader. This makes the texture rotate with curved roads and prevents width-dependent stretching. Junction patches temporarily use world-aligned UVs; proper junction mapping is deferred.

Road segment splits currently restart U at the new segment's beginning. Network-wide phase continuity is a separate follow-up and is not claimed by this implementation.

## Budget and replacement
Start with seamless 2048×2048 sourced maps, mipmaps, and GPU compression. Use shared imported resources; never allocate unique maps per road segment. The included SVG maps are lightweight placeholders for testing resource paths and shader inputs, not final art. Replace them with properly licensed maps and record attribution.

Texture mipmaps are not geometry LOD. The material interface is independent of mesh density so future chunking and geometry LOD can reuse these resources.
