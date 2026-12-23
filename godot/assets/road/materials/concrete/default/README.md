# Concrete PBR slot

This folder contains replaceable development maps for the default concrete material.

- `albedo.svg`: tileable placeholder base color.
- `normal.svg`: tangent-space +Y placeholder normal map.
- `orm.svg`: packed linear map; R = ambient occlusion, G = roughness, B = metallic.

The material resource references these maps directly. Replace the placeholder SVGs with sourced seamless PBR maps (preferably 2K) and update the resource paths if using different filenames. Record source URL, creator, license, download date, and modifications for third-party assets.

The current maps are deliberately simple visual stand-ins, not final-quality concrete.
