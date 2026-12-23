# Road marking assets

Continuous lane separators remain separate road geometry. Store future localized paint assets here, such as arrow masks, stop bars, crosswalks, and symbols.

Prefer grayscale masks or an atlas over unique combined textures per road segment. White pixels indicate paint coverage; black pixels preserve the underlying road material. Keep mask coordinates continuous and defined in world or junction-local space.

Localized markings should be added as a separate overlay/decal pass or a dedicated mask-capable road shader path. They should not be baked into the source asphalt or concrete maps.
