extends RefCounted
## What the menu hands over to the game scene.

const SAVES_DIR := "res://../saves"
const PRESET_MAP := "res://../mapssources/presets/cape_flattery.csmap"

static var save_path := ""
## Tests point this at their own folder.
static var saves_root := absolute(SAVES_DIR)


static func absolute(path: String) -> String:
	# An exported game has no project folder; its data sits beside the program.
	if OS.has_feature("template") and path.begins_with("res://../"):
		return OS.get_executable_path().get_base_dir().path_join(path.trim_prefix("res://../")).simplify_path()
	return ProjectSettings.globalize_path(path).simplify_path()
