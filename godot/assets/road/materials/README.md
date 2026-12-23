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
The shared road shader uses world-XZ projection in metres. Road ribbons and junction patches therefore share one continuous coordinate space, without segment-local UV phase resets. This is intentionally world-aligned and best suited to isotropic materials such as asphalt; directional materials may need road-aligned coordinates.

## Budget and replacement
Start with seamless 2048×2048 sourced maps, mipmaps, and GPU compression. Use shared imported resources; never allocate unique maps per road segment. The included SVG maps are lightweight placeholders for testing resource paths and shader inputs, not final art. Replace them with properly licensed maps and record attribution.

Texture mipmaps are not geometry LOD. The material interface is independent of mesh density so future chunking and geometry LOD can reuse these resources.


## Stochastic asphalt anti-tiling experiment

The default asphalt material enables stochastic hex tiling (Mikkelsen's contrast-ramp adaptation). It samples three randomized, rotated copies of the source tile and blends them over a virtual triangular grid. The same sample coordinates and blend weights are applied to albedo and ORM so color and surface response remain aligned. Explicit texture gradients preserve mip selection after UV rotation.

- The experiment uses the existing asphalt albedo.png and orm.png; no replacement texture or offline preprocessing is required for the shader technique itself.
- Source maps must be seamless/tileable and have stochastic, non-directional content. If the current maps have visible edge seams or directional features, replace those source maps with properly licensed seamless equivalents before judging the method.
- Concrete keeps stochastic sampling disabled as a visual/performance control.
- Set use_stochastic_tiling to false on the asphalt ShaderMaterial to compare directly against the previous world-XZ single-sample mapping.
- Stochastic mode uses six material texture reads per fragment (three albedo plus three ORM), versus two in the baseline. It may improve repetition while increasing GPU cost; compare with Godot Visual Profiler under identical camera/viewport conditions.
- stochastic_rotation controls randomized rotation. Keep it low or zero for materials with directional grain or patterns. stochastic_contrast controls sharpness versus visible grid artifacts.
- This experiment does not change source texture dimensions, import settings, normal maps, lighting, or road geometry.
