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
The shared road shader uses world-XZ projection in metres. Road ribbons and junction patches therefore share one continuous coordinate space, without segment-local UV phase resets. This is intentionally world-aligned and best suited to isotropic materials such as asphalt; directional materials may need road-aligned coordinates.

## Budget and replacement
Use properly licensed seamless source maps with mipmaps and GPU compression. Reuse shared imported resources; never allocate unique maps per road segment. The asphalt and concrete albedo/ORM PNGs are the current source maps; the remaining SVGs are placeholders for shared detail variation and marking masks. Verify dimensions and import settings in Godot rather than assuming a fixed source resolution.

Texture mipmaps are not geometry LOD. The material interface is independent of mesh density so future chunking and geometry LOD can reuse these resources.


## Stochastic asphalt anti-tiling experiment

The default asphalt material enables stochastic hex tiling (Mikkelsen's contrast-ramp adaptation), adapted from the MIT-licensed Godot implementation by mmikk and noddingSloth (2022). It samples three randomized, rotated copies of the source tile and blends them over a virtual triangular grid. The same sample coordinates and blend weights are applied to albedo and ORM so color and surface response remain aligned. Explicit texture gradients preserve mip selection after UV rotation.

- The experiment uses the existing asphalt albedo.png and orm.png; no replacement texture or offline preprocessing is required for the shader technique itself.
- Source maps must be seamless/tileable and have stochastic, non-directional content. If the current maps have visible edge seams or directional features, replace those source maps with properly licensed seamless equivalents before judging the method.
- Concrete uses the stochastic sampler with reduced rotation/contrast so sidewalks and shoulders receive repetition breakup without copying asphalt's exact settings.
- Set use_stochastic_tiling to false on the asphalt ShaderMaterial to compare directly against the previous world-XZ single-sample mapping.
- Stochastic mode uses six material texture reads per fragment (three albedo plus three ORM), versus two in the baseline. It may improve repetition while increasing GPU cost; compare with Godot Visual Profiler under identical camera/viewport conditions.
- stochastic_rotation controls randomized rotation. Keep it low or zero for materials with directional grain or patterns. stochastic_contrast controls sharpness versus visible grid artifacts.
- This experiment does not change source texture dimensions, import settings, normal maps, lighting, or road geometry.


## Shared anti-tiling and material response

The stochastic hex-tiling sampler is enabled on both asphalt and concrete. Concrete uses a slightly reduced rotation/contrast setting, but the same sampling method, so sidewalks and shoulders receive the same repetition breakup as non-asphalt carriageways. Future non-asphalt catalogue entries should opt into this shared sampler unless their source maps are directional.

Concrete uses a stronger neutral lift and reduced desaturation to move sidewalks toward light poured concrete rather than a dark/brown cast. These are material parameters, not destructive edits to the source maps.

## Marking overlays and surface wear

Road paint is a separate geometry batch using the asphalt albedo/ORM maps and the shared road shader. The marking branch uses white/yellow paint tint, retains visible but restrained asphalt grain and normal response, and raises roughness to avoid a perfectly smooth decal. The first center divider is muted yellow; later marking categories can select white or yellow tints without requiring dedicated paint texture sets.

The shared shader also exposes an optional grayscale wear-mask texture and wear strength/tint controls. They are dormant by default and provide a future mask-driven path for cracks, patches, and edge wear without baking those effects into the base asphalt/concrete maps.

## Sidewalk and curb material sharing

Sidewalk tops and curb/shoulder concrete use the same concrete ShaderMaterial resource and the same source maps and material parameters. This keeps the sidewalk visually continuous with the curb and means replacing the concrete source textures updates both surfaces together. Sidewalk expansion joints use a lightly tinted duplicate of that material; vertical sidewalk end caps use a solid neutral material because world-XZ projection is unsuitable for vertical faces. The sidewalk's generated top mesh remains a separate surface batch for geometry and future independent profile selection, not a separate texture set.

## Sidewalk lighting isolation (PR 63)

The generated road mesh provides positions, normals, UVs, and indices, but does not provide tangent vectors. The shared shader samples a tangent-space normal map while projecting texture coordinates from world XZ, which is not the same basis as the mesh's road-distance/lateral UVs. Until a correct world-projected normal basis or matching tangent data is implemented, the sidewalk material disables normal mapping. It also disables the ORM ambient-occlusion channel while the placeholder packed map is audited. Roughness remains sourced from the ORM green channel. These independent switches are exposed by the shared shader so future materials can opt in only when their map conventions and mesh basis are validated.
