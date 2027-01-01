extends RefCounted
## Deletes generated worlds, and refuses to touch anything outside their folder.

const Session := preload("res://app/session.gd")


static func remove(path: String) -> void:
	var root := Session.absolute("res://../target/test_worlds") + "/"
	path = path.simplify_path()
	if not path.begins_with(root) or path.length() <= root.length():
		push_error("Not a test world: " + path)
		return
	for suffix: String in ["", ".bak", ".tmp", ".bak.tmp"]:
		if DirAccess.dir_exists_absolute(path + suffix):
			_remove_tree(path + suffix)


static func _remove_tree(path: String) -> void:
	for folder in DirAccess.get_directories_at(path):
		_remove_tree(path.path_join(folder))
	for file in DirAccess.get_files_at(path):
		DirAccess.remove_absolute(path.path_join(file))
	DirAccess.remove_absolute(path)
