# Comforts: saves, camera, keys, UI scaling

**seen** = page or search snippet or repo file; **inferred** = unverified.

## Editor Game view (owner's "UI drawn outside the screen")
| Finding | Source | Mark |
|---|---|---|
| Embedded sizes: Fixed Size (default, uses window_width/height_override if set), Keep Aspect Ratio, Stretch to Fit; floating window is the default embedding; window mode changes (fullscreen etc.) not supported when embedded | https://docs.godotengine.org/en/4.7/tutorials/editor/game_embedding.html | seen |
| Open bug: setting get_window().size while embedded half-works, cropped or empty space; reporter works around with Engine.is_embedded_in_editor() | https://github.com/godotengine/godot/issues/105349 | seen |
| Project: 1920x1080 base with override 1920x1080, no stretch mode set, Godot 4.7; UI scale is `content_scale_factor` from window size (`godot/app/quality.gd` `_apply_ui_scale`); `apply_window()` sets window mode | repo | seen |
| Likely cause: Fixed Size renders 1920x1080 in a smaller panel/screen (also with Windows 125-150% scaling), so the game never learns the visible size and the layout test, which resizes real windows, passes | - | inferred; reproduce first |
| Fix candidates: remove the window override or lower it; `is_embedded_in_editor()` guard around window mode; compare `DisplayServer.screen_get_usable_rect()` and shrink; add "Stretch to Fit" note for the editor. Godot suggests Canvas Items + Expand for games (would change the current scaling code) | https://docs.godotengine.org/en/stable/tutorials/rendering/multiple_resolutions.html | docs seen, fix inferred |
| Test sizes: 960x540, 1152x648, 1280x720, 1366x768, 1600x900, 1920x1009 (maximised), 2560x1080, 1000x900; UI size 75-150%; every menu, panel, popup, load screen | - | inferred |

## Saves
| Finding | Source | Mark |
|---|---|---|
| CS2: autosave off by default, set interval and number kept; named manual saves, cloud or local | https://www.gameskinny.com/tips/cities-skylines-2-how-to-enable-auto-saves/ , https://twinfinite.net/guides/how-to-save-cities-skylines-2/ | seen (snippet) |
| Expected: save as, rename, delete with confirm, thumbnails, date/version/play time, sort, rolling autosaves, continue last, "unsaved changes" marker, Ctrl+S, no hitch | - | inferred |

## Camera and keys
| Finding | Source | Mark |
|---|---|---|
| Xbox guideline: every control remappable in game, sensitivity adjustable, axis inversion, single-press menu use | https://learn.microsoft.com/en-us/gaming/accessibility/xbox-accessibility-guidelines/107 | seen (snippet) |
| CS2 PC defaults (WASD move, Esc back, right click secondary) | https://shacknews.com/article/137454/pc-buttons-controls-cities-skylines-2 | seen (snippet) |
| Expected: WASD/arrows, middle or right drag rotate, wheel zoom to cursor, edge scroll toggle and speed, pan speed scales with height, collision with terrain, reset north, go-to/home, follow | - | inferred |
| Rebinding: list per action, press to bind, conflict warning, reset defaults, persisted; UI shows no key hints (owner's style) | - | inferred |
