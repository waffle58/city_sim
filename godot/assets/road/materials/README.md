# Road material catalogue

This folder contains reusable visual resources for road surfaces. It lives inside the Godot project root so resources can be imported through stable `res://assets/road/materials/...` paths.

## Layout

- `shared/`: shared shaders used by multiple road surface types.
- `asphalt/default/`: default asphalt material resource and its source-map slot.
- `concrete/default/`: default concrete material resource and its source-map slot.
- `markings/`: future localized marking masks and atlases.

## PBR map convention

Each surface uses three optional maps:
- Albedo/base color: sRGB.
- Normal: OpenGL (+Y) convention; use normal-map import detection.
- ORM: linear packed channels — R = ambient occlusion, G = roughness, B = metallic.

This packing avoids keeping separate AO, roughness, and metallic images. The shader samples the three maps in world-space X/Z coordinates, independent of the road mesh UVs.

## Initial asset budget

- Start with seamless 2048×2048 maps for close-up inspection.
- Only move to 4096×4096 when in-game close-up comparisons demonstrate a meaningful quality improvement.
- Enable mipmaps for 3D maps. They reduce distant aliasing and texture bandwidth at the cost of roughly one-third additional mip storage.
- Use VRAM-compressed imports for 3D textures. On desktop Forward+, high-quality compression uses BC7 for SDR maps; normal maps can use RGTC/BC5-style two-channel compression. Validate the selected settings on target hardware.
- Reuse one imported map set per material. Never allocate unique texture copies per road segment.

## Future rendering work

The current renderer intentionally keeps one batched mesh per surface type. Profile it before adding complexity. The next scalability step is spatially chunked road batches with dirty-region rebuilds; later geometry LOD can simplify distant meshes while sharing the same material resources. Texture mipmaps are not geometry LOD.
