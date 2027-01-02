extends RefCounted
## Names of saved cities and renaming them. A city is a folder in Session.saves_root;
## beside it a save leaves .bak and .tmp folders that a city can be recovered from.

const Session := preload("res://app/session.gd")


static func usable_name(city: String) -> bool:
	return not city.is_empty() and city.is_valid_filename() and not city.begins_with(".") \
		and not city.ends_with(".") and not is_leftover(city) and not is_device(city)


## Windows keeps these names for devices, whatever follows a dot.
static func is_device(city: String) -> bool:
	var stem := city.get_slice(".", 0).strip_edges().to_lower()
	return stem in ["con", "prn", "aux", "nul"] \
		or (stem.length() == 4 and stem.left(3) in ["com", "lpt"] and stem[3] >= "1" and stem[3] <= "9")


## The folders a save leaves beside a city. Windows ignores case in folder names.
static func is_leftover(folder: String) -> bool:
	return folder.to_lower().ends_with(".tmp") or folder.to_lower().ends_with(".bak")


## A city, or anything one could be recovered from, already goes by this name.
static func name_taken(city: String) -> bool:
	var path := Session.saves_root.path_join(city)
	return DirAccess.dir_exists_absolute(path) or FileAccess.file_exists(path) \
		or DirAccess.dir_exists_absolute(path + ".bak") or DirAccess.dir_exists_absolute(path + ".bak.tmp") \
		or FileAccess.file_exists(path + ".tmp/complete")


## Why `city` cannot be given to another city, or "".
static func refusal(city: String) -> String:
	if not usable_name(city):
		return "Enter a name that can also be a folder name."
	if name_taken(city):
		return "There is already a city called \"%s\"." % city
	return ""


## Renames a saved city with what it could be recovered from, which would otherwise
## keep the old name taken or come back under it. Returns why it could not, or "". Nothing is ever removed or replaced.
static func rename(old: String, city: String) -> String:
	if city == old:
		return ""
	# The same folder to Windows, so only the letters change.
	var why := "" if city.to_lower() == old.to_lower() and usable_name(city) else refusal(city)
	if why != "":
		return why
	var from := Session.saves_root.path_join(old)
	var to := Session.saves_root.path_join(city)
	var failed := "\"%s\" could not be renamed. Another program may have its files open." % old
	if not usable_name(old) or not DirAccess.dir_exists_absolute(from):
		return failed
	# The city goes last, so that a rename cut off early leaves it where it was.
	var moved: Array[String] = []
	for end: String in [".bak", ".bak.tmp", ".tmp", ""]:
		# An unfinished .tmp holds no name and the next save clears it.
		if not DirAccess.dir_exists_absolute(from + end) \
				or (end == ".tmp" and not FileAccess.file_exists(from + ".tmp/complete")):
			continue
		if DirAccess.rename_absolute(from + end, to + end) == OK:
			moved.append(end)
			continue
		for done: String in moved:
			if DirAccess.rename_absolute(to + done, from + done) != OK:
				return "\"%s\" was only partly renamed. Some of its backups are now under \"%s\"." % [old, city]
		return failed
	return ""
