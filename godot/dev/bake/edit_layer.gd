extends SceneTree
## Takes layers out of a texture array as PNGs, or puts a raw mip chain (tools/assets/mips.py) in place of one.
## The other layers keep their compressed bytes. Needs a window: a headless run has no textures.
## Run: tools/dev.sh godot --script res://dev/bake/edit_layer.gd -- out <array.res> <png prefix> <layer> [...]
##      tools/dev.sh godot --script res://dev/bake/edit_layer.gd -- in <array.res> <raw file> <layer>

func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	var array: Texture2DArray = load(args[1])
	if args[0] == "out":
		for layer in args.slice(3):
			var image := array.get_layer_data(layer.to_int())
			image.decompress()
			image.clear_mipmaps()
			image.save_png("%s%s.png" % [args[2], layer])
	else:
		var images: Array[Image] = []
		for layer in array.get_layers():
			images.append(array.get_layer_data(layer))
		var file := FileAccess.open(args[2], FileAccess.READ)
		var side := file.get_32()
		file.seek(12)
		var image := Image.create_from_data(side, side, true, Image.FORMAT_RGBA8, file.get_buffer(file.get_length() - 12))
		image.compress_from_channels(Image.COMPRESS_BPTC, Image.USED_CHANNELS_RGBA)
		images[args[3].to_int()] = image
		var edited := Texture2DArray.new()
		print("edit_layer: create ", edited.create_from_images(images), " save ", ResourceSaver.save(edited, args[1], ResourceSaver.FLAG_COMPRESS))
	quit()
