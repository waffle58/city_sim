# Wave 2 visual critique (stand-in for the owner)

Judged from still pictures only. C = confirmed in the picture, S = suspected. Movement (popping) has not been judged for any item.

## 1. Forest seam, `seam/step2_tone.png`: not accepted, better
1. C: near woods are speckled with bright yellow-green dots, the far skin is smooth and dark (row "over"). The change of texture now shows more than the tone. Put crown-sized light and dark into the skin, same scale as the trees, and calm the brightest near crowns (alder dots). Target: contrast 0.9 of the trees past 2600 m (now 0.6-0.9).
2. C: far woods still too dark at 14 h (0.79-0.86 of trees, `handover/foliage.md` step 2). Raise `SKIN_GAIN`, then `SUN_GAIN`, in `canopy.gdshader`; overcast first. Target 0.95-1.05. Leave `FOREST_GAIN`.
3. C: clearings are pale, hard-edged cut-outs. Add a ragged edge of small trees and brush, and a greener, darker ground tone at range.
4. C: thin white strip on the horizon (rows "ridge", "over"). Find out whether it is sea, fog or the map edge, and blend it into haze.

## 2. Ocean, `ocean/`: accepted for 14 h, 17 h and 19 h; 8 h not accepted
1. C: at 8 h clear, before and after look almost the same, still pale milky blue; 10 h is a little pale. Check the sky reflection and haze at low morning sun; aim for the 10-11 h depth of colour.
2. C: the 17 h sun path in `ocean_high` is a solid white block at the horizon. Cap it and break it into glints.
3. C: `neah_bay` has a straight pale line across the sea at all hours. S: mesh edge, depth step or mapped breakwater; find out, remove if false.
4. C: surf is an even white ribbon of one width. Vary width and gaps (later). Lakes still bright blue at 19 h beside the darker sea: match them.

## 3. Grass plains, `plains/`: clutter accepted; detail levels not yet
1. C: rocks and logs nearly gone at 14 h, dark tufts fixed. Keep.
2. C: `plains_low`, `plains_mid`: past the tufts the ground is smooth, pale and blurred, like sand. Give the ground a grass grain and patches of colour to about 600 m in `terrain.gdshader`, as `plains_far` has; use the shared `cover_soil()` and `cover_shade()` there.
3. C: `plains_low` at 18 h: tufts end in a visible arc, darker than the smooth ground. Match tone (`own`, root darkening in `meadow.gdshader`) and make the end irregular.
4. C: `plains_field`: grey-blue band behind the yellow grass, hard edge. Blend over 30-60 m. C: `plains_far`: repeated slanted streaks; break the tiling.

## 4. Sun bleed, `a14/before_after.png`: accepted
1. C: beams gone on felled ground, woods unchanged. C: rings in the sky round the sun. S: from the picture's reduced colours; check one full-colour capture, add dither if real.
2. C: felled ground is now flat dark brown; add stumps and slash there, not in fields. Check beams in an old wood.

Order for the next agent: 3.2 and 3.3, 1.1 and 1.2, 2.1, 1.3, 2.3, rest. Then a fly-over at 14 h and 18 h to judge popping.
