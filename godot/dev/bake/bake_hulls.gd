extends SceneTree
## Measures how wide the tree is at a few heights of every impostor frame, so the cards that draw it can
## follow its outline instead of filling the whole frame. Run again after baking the impostors. Needs a window.
## Writes impostor_hulls.res: a layer per atlas layer, two texels per frame, eight half widths from the
## bottom to the top of the card as shares of the frame's half width.
## Run: tools/dev.sh godot --script res://dev/bake/bake_hulls.gd

const Library := preload("res://assets/vegetation/library.gd")
## As in impostor_frames.gdshaderinc.
const GRID := 10
const HALF_HEIGHT := 0.56
const ROWS := 8
const MIP := 2
## Alpha that counts as tree (the shaders cut at 128), and the room left round it.
const SOLID := 64
const ROOM := 0.03


func _initialize() -> void:
	var atlas: Texture2DArray = load(Library.ROOT + "impostor_albedo.res")
	var images: Array[Image] = []
	images.resize(atlas.get_layers())
	for species: Dictionary in Library.SPECIES:
		for info: Dictionary in species["variants"]:
			var layer: int = info["impostor_layer"]
			images[layer] = _layer(atlas.get_layer_data(layer), Library.impostor_half_width(info), info["name"])
	var hulls := Texture2DArray.new()
	print("bake_hulls: create ", hulls.create_from_images(images), " save ",
		ResourceSaver.save(hulls, Library.IMPOSTOR_HULLS, ResourceSaver.FLAG_COMPRESS))
	quit()


func _layer(source: Image, half_width: float, label: String) -> Image:
	source.decompress()
	source.convert(Image.FORMAT_RGBA8)
	var side := source.get_width() >> MIP
	var data := source.get_data().slice(source.get_mipmap_offset(MIP))
	var out := Image.create_empty(GRID * 2, GRID, false, Image.FORMAT_RGBA8)
	var frame := float(side) / GRID
	var filled := 0.0
	var counted := 0
	for z in GRID:
		for x in GRID:
			var e := Vector2(x, z) / (GRID - 1.0) * 2.0 - Vector2.ONE
			var p := Vector2(e.x + e.y, e.x - e.y) * 0.5
			var facing := Vector3(p.x, 1.0 - absf(p.x) - absf(p.y), p.y).normalized()
			var reach := 0.5 * Vector2(facing.x, facing.z).length() + half_width * facing.y
			var widths := PackedFloat32Array()
			widths.resize(ROWS)
			for line in int(frame):
				# 0 at the bottom of the card, ROWS - 1 at its top.
				var up := (0.5 - (line + 0.5) / frame) * 2.0 * HALF_HEIGHT / reach
				var row := (clampf(up, -1.0, 1.0) * 0.5 + 0.5) * (ROWS - 1)
				var first := (int((z + 0.0) * frame) + line) * side + int(x * frame)
				var need := 0.0
				for column in int(frame):
					if data[(first + column) * 4 + 3] >= SOLID:
						need = maxf(need, absf((column + 0.5) / frame - 0.5) * 2.0 + 2.0 / frame)
				if need <= 0.0:
					continue
				var low := mini(int(row), ROWS - 2)
				var short := need + ROOM - lerpf(widths[low], widths[low + 1], row - low)
				if short > 0.0:
					# Raise the nearer row more, by just enough to take in this line.
					var t := row - low
					var share := short / ((1.0 - t) * (1.0 - t) + t * t)
					widths[low] += share * (1.0 - t)
					widths[low + 1] += share * t
			for k in ROWS:
				widths[k] = clampf(widths[k], 0.02, 1.0)
			if facing.y < 0.35:
				counted += 1
				for k in ROWS - 1:
					filled += (widths[k] + widths[k + 1]) * 0.5 / (ROWS - 1)
			for half in 2:
				out.set_pixel(x * 2 + half, z, Color(widths[half * 4], widths[half * 4 + 1], widths[half * 4 + 2], widths[half * 4 + 3]))
	print("bake_hulls: %-10s from the side fills %.0f%% of its frame" % [label, 100.0 * filled / maxi(counted, 1)])
	return out
