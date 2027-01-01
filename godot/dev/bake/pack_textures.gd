extends SceneTree
## Compresses raw mip chains (tools/assets/mips.py) into texture arrays.
## Run: tools/dev.sh godot --script res://dev/bake/pack_textures.gd -- <raw file> <res path> <rgba|rgb|rg> [...]

func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	for i in range(0, args.size(), 3):
		pack(args[i], args[i + 1], args[i + 2])
	quit()


func pack(source: String, target: String, channels: String) -> void:
	var started := Time.get_ticks_msec()
	var file := FileAccess.open(source, FileAccess.READ)
	var width := file.get_32()
	var height := file.get_32()
	var layers := file.get_32()
	var size := Image.create_empty(width, height, true, Image.FORMAT_RGBA8).get_data().size()
	var used: Image.UsedChannels = {
		"rgba": Image.USED_CHANNELS_RGBA, "rgb": Image.USED_CHANNELS_RGB, "rg": Image.USED_CHANNELS_RG}[channels]
	var mode := Image.COMPRESS_S3TC if channels == "rg" else Image.COMPRESS_BPTC
	var images: Array[Image] = []
	for layer in layers:
		var image := Image.create_from_data(width, height, true, Image.FORMAT_RGBA8, file.get_buffer(size))
		var error := image.compress_from_channels(mode, used)
		assert(error == OK)
		images.append(image)
	var array := Texture2DArray.new()
	array.create_from_images(images)
	var saved := ResourceSaver.save(array, target, ResourceSaver.FLAG_COMPRESS)
	var bytes := images[0].get_data().size() * layers
	print("%s: %dx%dx%d format %d, %.1f MB in %d ms, error %d" % [
		target, width, height, layers, images[0].get_format(), bytes / 1048576.0, Time.get_ticks_msec() - started, saved])
