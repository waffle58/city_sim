# Road material catalogue

Shared visual resources live under this Godot project folder and use stable `res://assets/road/materials/...` paths.

## Layout
- `shared/`: shared road shader and optional detail placeholder.
- `asphalt/default/` and `concrete/default/`: shared ShaderMaterials and replaceable PBR map slots.
- `markings/masks/`: placeholder masks for future stop lines, crosswalks, and arrows.

## Map convention
- Albedo: sRGB base color.
- Normal: tangent-space OpenGL (+Y) normal.
- ORM: linear packed channels — R = AO, G = roughness, B = metallic.
- Detail variation: optional low-contrast grayscale modulation.

## Physical scale and tiling
Ribbon UVs are world metres (U follows centreline distance; V follows lateral distance). Junction UVs currently use world X/Z metres. Each material exposes `physical_tile_size_m` (metres represented by one repeat) and an independent `texture_scale_multiplier` (1.0 preserves the physical size; larger values repeat more often). Defaults are 3.5 m for asphalt and 4.0 m for concrete.

Choose tile size to match the source texture's intended real-world coverage. Do not use image resolution as a tiling control: a 2048×2048 map can represent 3 m or 4 m. Prefer the source's intended scale to avoid excessive repeats on long roads.

## Budget and replacement
Use seamless 2048×2048 maps as the initial target, with mipmaps and GPU-compressed imports. Included SVGs are lightweight development placeholders, not final art or 2K bitmaps. Replace them in-place or update the material resource paths. Keep maps shared per material, never unique per road segment. Record source URL, creator, license, download date, and modifications for sourced assets.

Normal mapping and optional detail modulation start disabled. Re-enable them conservatively after real maps are installed and close/overview aliasing is checked. Broad procedural colour noise is intentionally absent because it created visible waves unrelated to the material.

Texture mipmaps are not geometry LOD. The material interface remains independent of mesh density.

## Known mapping limitation
Segment strips restart longitudinal UV distance at each segment start, so phase can jump at connected/split segments. Junction patches use world-aligned UVs while ribbons use road-aligned UVs. This pass does not claim network-wide phase continuity or seamless junction transitions.
