# Road material catalogue

Shared visual resources live under this Godot project folder and are loaded through stable `res://assets/road/materials/...` paths.

## Layout
- `shared/`: shared road shader and detail-variation placeholder.
- `asphalt/default/`: default asphalt ShaderMaterial and current PNG PBR maps.
- `concrete/default/`: default concrete ShaderMaterial and current PNG PBR maps.
- `markings/masks/`: placeholder masks for future stop lines, crosswalks, and arrows.

## Map convention
- Albedo: sRGB base color.
- Normal: tangent-space OpenGL (+Y) normal.
- ORM: linear packed channels — R = AO, G = roughness, B = metallic.
- Detail variation: shared low-contrast grayscale modulation.

## Mapping
The shared shader supports two coordinate modes. Isotropic materials such as asphalt use continuous world-XZ projection in metres, avoiding segment-local phase resets. Directional materials such as brushed concrete use road-aligned mesh UVs measured in metres. The concrete material tiles at its source's physical 2 m × 2 m scale, with stochastic rotation disabled so the brush direction remains coherent. Sidewalk UVs place the texture's horizontal axis across the sidewalk width (perpendicular to pedestrian travel); curb and shoulder UVs keep that axis along the road.

## Budget and replacement
Use properly licensed seamless source maps with mipmaps and GPU compression. Reuse shared imported resources; never allocate unique maps per road segment. The asphalt and concrete albedo/ORM PNGs are the current source maps; the remaining SVGs are placeholders for shared detail variation and marking masks. Verify dimensions and import settings in Godot rather than assuming a fixed source resolution.

Texture mipmaps are not geometry LOD. The material interface is independent of mesh density so future chunking and geometry LOD can reuse these resources.


## Stochastic asphalt anti-tiling experiment

The default asphalt material enables stochastic hex tiling (Mikkelsen's contrast-ramp adaptation), adapted from the MIT-licensed Godot implementation by mmikk and noddingSloth (2022). It samples three randomized, rotated copies of the source tile and blends them over a virtual triangular grid. The same sample coordinates and blend weights are applied to albedo and ORM so color and surface response remain aligned. Explicit texture gradients preserve mip selection after UV rotation.

- The experiment uses the existing asphalt albedo.png and orm.png; no replacement texture or offline preprocessing is required for the shader technique itself.
- Source maps must be seamless/tileable and have stochastic, non-directional content. If the current maps have visible edge seams or directional features, replace those source maps with properly licensed seamless equivalents before judging the method.
- Concrete previously used stochastic rotation, but the brushed source texture is directional. The current concrete material disables stochastic tiling and uses road-aligned metric UVs so brush strokes do not randomly rotate or drift relative to the road.
- Set use_stochastic_tiling to false on the asphalt ShaderMaterial to compare directly against the previous world-XZ single-sample mapping.
- Stochastic mode uses six material texture reads per fragment (three albedo plus three ORM), versus two in the baseline. It may improve repetition while increasing GPU cost; compare with Godot Visual Profiler under identical camera/viewport conditions.
- stochastic_rotation controls randomized rotation. Keep it low or zero for materials with directional grain or patterns. stochastic_contrast controls sharpness versus visible grid artifacts.
- This experiment does not change source texture dimensions, import settings, normal maps, lighting, or road geometry.


## Shared anti-tiling and material response

The stochastic hex-tiling sampler is enabled on asphalt. Concrete uses a directional brushed source and therefore disables stochastic rotation/tiling; its UVs are road-aligned and measured in metres. Future non-asphalt materials should opt into stochastic tiling only when their source maps are isotropic.

Concrete uses a stronger neutral lift and reduced desaturation to move sidewalks toward light poured concrete rather than a dark/brown cast. These are material parameters, not destructive edits to the source maps.

## Marking overlays and surface wear

Road paint is a separate geometry batch using the asphalt albedo/ORM maps and the shared road shader. The marking branch uses white/yellow paint tint, retains visible but restrained asphalt grain and normal response, and raises roughness to avoid a perfectly smooth decal. The first center divider is muted yellow; later marking categories can select white or yellow tints without requiring dedicated paint texture sets.

The shared shader also exposes an optional grayscale wear-mask texture and wear strength/tint controls. They are dormant by default and provide a future mask-driven path for cracks, patches, and edge wear without baking those effects into the base asphalt/concrete maps.

## Sidewalk and curb material sharing

Sidewalk tops and curb/shoulder concrete use the same concrete ShaderMaterial resource and source maps. The sidewalk top remains a separate geometry batch, but not a separate texture/material set. Both use the 2 m × 2 m source scale. Sidewalk UV axes are rotated relative to the curb/shoulder UVs so the texture's horizontal brushed lines run across the sidewalk width, perpendicular to the direction of travel; curb and shoulder strokes follow the road. Generated sidewalk expansion joints use a 1.5 m physical spacing on straight approaches and curved intersection returns; they remain in the concrete sidewalk batch with road-aligned metric UVs, not in the asphalt batch. Vertical sidewalk end caps remain solid neutral because world-XZ projection is unsuitable for vertical faces.

## Sidewalk lighting isolation (PR 63)

The generated road mesh provides positions, normals, UVs, and indices, but does not provide tangent vectors. The shared shader exposes independent normal-map and AO controls; the current concrete material disables both while its normal-map basis and packed AO channel remain unverified. Roughness remains sourced from the ORM green channel. These switches are exposed so future materials can opt in only after their map conventions and mesh basis are validated.
