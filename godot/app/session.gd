extends RefCounted
## What the menu hands over to the game scene.

const SAVES_DIR := "res://../saves"
const PRESET_MAP := "res://../mapssources/presets/cape_flattery.csmap"

static var save_path := ""
## Tests point this at their own folder.
static var saves_root := absolute(SAVES_DIR)


static func absolute(path: String) -> String:
	return ProjectSettings.globalize_path(path).simplify_path()
