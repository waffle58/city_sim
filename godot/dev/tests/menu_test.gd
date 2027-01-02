extends "res://dev/tests/harness.gd"
## tools/dev.sh godot res://dev/tests/menu_test.tscn


func run() -> void:
	var city := "menu_test_%d" % Time.get_unix_time_from_system()
	get_tree().root.add_child.call_deferred(preload("res://app/menu.tscn").instantiate())
	await frames(4)
	var menu := get_tree().root.get_node("Menu")
	set_window(Vector2i(1920, 1080))
	await frames(4)
	await shot("menu_title")
	menu.show_new()
	await frames(3)
	await shot("menu_new")
	check(menu._name_input.text.begins_with("Cape Flattery"), "preset name is filled in")

	# Flat world, named by typing.
	await click(center_of(menu.page.get_child(0).get_child(1)))
	check(menu._terrain == 1, "flat card selects flat terrain")
	menu._playable.value = 4.0
	await click(center_of(menu._name_input))
	await type_text(city)
	check(menu._name_input.text == city, "typing fills the name")
	await shot("menu_flat")

	# Bad names never reach the disk.
	menu._name_input.text = "../escape"
	await menu.create_city()
	check(menu.status.text != "" and not DirAccess.dir_exists_absolute(Session.saves_root.path_join("../escape")), "bad name refused")
	menu._name_input.text = city

	# Heightmap page with a generated image.
	await click(center_of(menu.page.get_child(0).get_child(2)))
	var noise := FastNoiseLite.new()
	noise.frequency = 0.01
	var image := noise.get_image(256, 256)
	var file := Session.saves_root.path_join("menu_test_heightmap.png")
	image.save_png(file)
	await menu._heightmap.load_file(file)
	await frames(3)
	check(menu._heightmap.has_source(), "heightmap is read")
	await shot("menu_heightmap")
	menu._playable.value = 4.0
	DirAccess.remove_absolute(file)
	check(menu._heightmap.create_world(Session.saves_root.path_join(city)).get("error", "") == "", "heightmap world is created")

	# A save cut off between its renames leaves no folder under the city's own name.
	var saved_at := Session.saves_root.path_join(city)
	DirAccess.rename_absolute(saved_at, saved_at + ".bak")
	check(menu._free_name(city) != city, "a name is taken while its backup exists")
	var second: Control = preload("res://app/menu.tscn").instantiate()
	get_tree().root.add_child(second)
	check(DirAccess.dir_exists_absolute(saved_at), "opening the menu recovers the city")
	second.queue_free()
	if DirAccess.dir_exists_absolute(saved_at):
		DirAccess.rename_absolute(saved_at, saved_at + ".bak")
	for ending: String in [".bak", ".BAK", ".Tmp"]:
		check(not menu._usable_name("Town" + ending), "no city may be called Town" + ending)
	menu._name_input.text = city
	await menu.create_city()
	check(menu.status.text.begins_with("There is already") and DirAccess.dir_exists_absolute(saved_at),
			"a new city does not replace an interrupted save")

	test_rename(menu, city)
	test_leftovers(menu, city)
	menu.show_title()
	await frames(3)
	var buttons: Array = menu.page.get_children().filter(func(child: Node) -> bool: return child is Button)
	check(buttons[0].text == "Continue" and menu.page.get_child(2).text == menu.list_saves()[0]["name"],
			"the title screen offers the last saved city")
	await shot("menu_continue")

	menu.show_load()
	await frames(3)
	var names: Array = menu.list_saves().map(func(save: Dictionary) -> String: return save["name"])
	check(names.has(city), "new city is listed")
	await shot("menu_load")
	# A save cut off between its renames leaves only these two.
	# The new one was cut off in its last file, so the backup is the good copy.
	DirAccess.rename_absolute(saved_at, saved_at + ".bak")
	DirAccess.make_dir_recursive_absolute(saved_at + ".tmp/households")
	DirAccess.copy_absolute(saved_at + ".bak/meta.json", saved_at + ".tmp/meta.json")
	FileAccess.open(saved_at + ".tmp/households/data.json", FileAccess.WRITE).close()
	names = menu.list_saves().map(func(save: Dictionary) -> String: return save["name"])
	check(names.has(city), "an interrupted save is listed again")
	check(FileAccess.file_exists(saved_at + "/roads/data.json"), "a cut-off save is not preferred to the backup")
	# With its marker the new one is whole, and newer than the backup.
	DirAccess.rename_absolute(saved_at, saved_at + ".bak")
	FileAccess.open(saved_at + ".tmp/complete", FileAccess.WRITE).close()
	menu.recover_saves()
	check(FileAccess.file_exists(saved_at + "/complete") and DirAccess.dir_exists_absolute(saved_at + ".bak") \
			and not DirAccess.dir_exists_absolute(saved_at + ".tmp"), "a finished save is preferred to the backup")
	menu._selected_save = city
	# What a recovery or an unfinished save leaves beside the city.
	for suffix: String in [".bak", ".tmp", ".bak.tmp"]:
		DirAccess.make_dir_recursive_absolute(saved_at + suffix + "/households")
		for part: String in ["meta.json", "households/data.json"]:
			DirAccess.copy_absolute(saved_at.path_join(part), (saved_at + suffix).path_join(part))
	menu._confirm_delete(city)
	await frames(5)
	await shot("menu_delete")
	check(DirAccess.dir_exists_absolute(Session.saves_root.path_join(city)), "delete waits for confirmation")
	for child in menu.get_children():
		if child is ConfirmationDialog:
			child.get_ok_button().pressed.emit()
	await frames(3)
	check(not DirAccess.dir_exists_absolute(Session.saves_root.path_join(city)), "confirmed delete removes the city")
	names = menu.list_saves().map(func(save: Dictionary) -> String: return save["name"])
	check(not names.has(city), "a deleted city does not come back")
	check(not DirAccess.dir_exists_absolute(saved_at + ".bak") \
			and not DirAccess.dir_exists_absolute(saved_at + ".tmp") \
			and not DirAccess.dir_exists_absolute(saved_at + ".bak.tmp"), "its leftovers go with it")

	menu._confirm_delete("nothing") # Only to see that a dialog does not outlive its screen.
	for child in menu.get_children():
		if child is ConfirmationDialog:
			child.hide()
	menu.show_settings()
	await frames(3)
	await shot("menu_settings")
	for size: Vector2i in [Vector2i(1280, 720), Vector2i(2560, 1080)]:
		set_window(size)
		menu.show_title()
		await frames(6)
		await shot("menu_%dx%d" % [size.x, size.y])


func test_leftovers(menu: Control, city: String) -> void:
	var root := Session.saves_root
	var at := root.path_join(city)
	var to := at + "_moved"
	for device: String in ["con", "NUL", "com1", "Lpt9.x", "aux .b"]:
		check(not menu._usable_name(device), "no city may be called " + device)
	check(menu._usable_name("Console"), "a name may only start like a device")

	# A first save whose last rename failed leaves only a finished .tmp.
	DirAccess.rename_absolute(at, at + ".tmp")
	menu.recover_saves()
	check(DirAccess.dir_exists_absolute(at) and not DirAccess.dir_exists_absolute(at + ".tmp"),
			"a finished first save is recovered")

	var endings: Array[String] = ["", ".bak", ".tmp", ".bak.tmp"]
	var there := func(path: String) -> Array:
		return endings.filter(func(end: String) -> bool: return DirAccess.dir_exists_absolute(path + end))
	for end: String in endings.slice(1):
		DirAccess.make_dir_recursive_absolute(at + end)
		FileAccess.open(at + end + "/complete", FileAccess.WRITE).close()
	# An unfinished .tmp in the way of the third folder: the first two must come back.
	DirAccess.make_dir_recursive_absolute(to + ".tmp")
	FileAccess.open(to + ".tmp/junk", FileAccess.WRITE).close()
	menu.rename_save(city, city + "_moved")
	check(menu.status.text != "" and there.call(at) == endings and there.call(to) == [".tmp"],
			"a rename that fails part way moves nothing")
	DirAccess.remove_absolute(to + ".tmp/junk")
	DirAccess.remove_absolute(to + ".tmp")
	menu.rename_save(city, city + "_moved")
	check(there.call(to) == endings and there.call(at).is_empty() and menu._free_name(city) == city,
			"leftovers are renamed with the city")
	menu.rename_save(city + "_moved", city)
	check(there.call(at) == endings, "and back with it")
	for end: String in endings.slice(1):
		DirAccess.remove_absolute(at + end + "/complete")
		DirAccess.remove_absolute(at + end)


func test_rename(menu: Control, city: String) -> void:
	var root := Session.saves_root
	var other := city + "_other"
	var renamed := city + "_renamed"
	for folder: String in [other, renamed + "_b.bak"]:
		DirAccess.make_dir_recursive_absolute(root.path_join(folder))
		FileAccess.open(root.path_join(folder + "/meta.json"), FileAccess.WRITE).store_string(folder)
	DirAccess.make_dir_recursive_absolute(root.path_join(city + ".bak"))
	FileAccess.open(root.path_join(city + ".bak/old"), FileAccess.WRITE).close()
	for bad: String in [other, other.to_upper(), renamed + "_b", "", "../out", "x.bak", "x.TMP", "x."]:
		menu.rename_save(city, bad)
		check(menu.status.text != "" and DirAccess.dir_exists_absolute(root.path_join(city))
				and FileAccess.get_file_as_string(root.path_join(other + "/meta.json")) == other,
				"rename refused: '%s'" % bad)
	var has := func(folder: String) -> bool: return DirAccess.get_directories_at(root).has(folder)
	menu.rename_save(city, city.to_upper())
	check(menu.status.text == "" and has.call(city.to_upper()) and has.call(city.to_upper() + ".bak")
			and not has.call(city), "a rename may change only capitals")
	menu.rename_save(city.to_upper(), renamed)
	check(has.call(renamed) and has.call(renamed + ".bak") and FileAccess.file_exists(root.path_join(renamed + "/meta.json"))
			and FileAccess.file_exists(root.path_join(renamed + ".bak/old")), "the city and its backup are renamed")
	menu.recover_saves()
	check(not has.call(city) and not has.call(city.to_upper()), "the old name does not come back")
	menu.rename_save(renamed, city)
	check(menu.status.text == "" and has.call(city), "and back again")
	for folder: String in [other, renamed + "_b.bak", city + ".bak"]:
		for file in DirAccess.get_files_at(root.path_join(folder)):
			DirAccess.remove_absolute(root.path_join(folder).path_join(file))
		DirAccess.remove_absolute(root.path_join(folder))
