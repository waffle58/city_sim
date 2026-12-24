extends CanvasLayer

@export var bridge_path: NodePath = "../CityBridge"
@export var sprinkle_count: int = 1

@onready var bridge: Node = get_node_or_null(bridge_path)

var inspect_panel: PanelContainer
var inspect_label: Label
var fps_label: Label
var _fps_refresh_elapsed := 0.0
const FPS_REFRESH_INTERVAL := 0.25

func _ready() -> void:
	var button := Button.new()
	button.text = "Sprinkle civ (%d)" % sprinkle_count
	button.position = Vector2(20, 20)
	button.size = Vector2(220, 40)
	button.pressed.connect(_on_sprinkle)
	add_child(button)

	var batch := Button.new()
	batch.text = "Sprinkle 10"
	batch.position = Vector2(20, 70)
	batch.size = Vector2(220, 40)
	batch.pressed.connect(func(): _on_sprinkle_n(10))
	add_child(batch)

	var at_road := Button.new()
	at_road.text = "Sprinkle 10 at road"
	at_road.position = Vector2(20, 120)
	at_road.size = Vector2(220, 40)
	at_road.pressed.connect(_on_sprinkle_at_road)
	add_child(at_road)

	var save_btn := Button.new()
	save_btn.text = "Save (Ctrl+S)"
	save_btn.position = Vector2(20, 170)
	save_btn.size = Vector2(220, 40)
	save_btn.pressed.connect(_on_save)
	add_child(save_btn)

	inspect_panel = PanelContainer.new()
	inspect_panel.position = Vector2(20, 230)
	inspect_panel.size = Vector2(300, 160)
	inspect_panel.visible = false
	add_child(inspect_panel)

	inspect_label = Label.new()
	inspect_label.text = ""
	inspect_panel.add_child(inspect_label)

	fps_label = Label.new()
	fps_label.position = Vector2(20, 400)
	fps_label.text = "0 fps"
	add_child(fps_label)

func _process(delta: float) -> void:
	var profile_started := PerformanceMonitor.begin_scope("Godot/hud._process")
	_process_profiled(delta)
	PerformanceMonitor.end_scope("Godot/hud._process", profile_started)

func _process_profiled(delta: float) -> void:
	_fps_refresh_elapsed += delta
	if _fps_refresh_elapsed < FPS_REFRESH_INTERVAL:
		return
	_fps_refresh_elapsed = 0.0
	if fps_label:
		fps_label.text = "%d fps" % Engine.get_frames_per_second()

func _on_sprinkle() -> void:
	_on_sprinkle_n(sprinkle_count)

func _on_sprinkle_n(n: int) -> void:
	if bridge == null: return
	var added: int = bridge.spawn_civs(n)
	print("sprinkled %d civ (total %d)" % [added, bridge.get_civ_count()])

func _on_sprinkle_at_road() -> void:
	if bridge == null: return
	var added: int = bridge.spawn_civs_at_road(10)
	print("sprinkled %d at road (total %d)" % [added, bridge.get_civ_count()])

func _on_save() -> void:
	if bridge == null: return
	var ok: bool = bridge.save_world()
	print("saved: ", ok)

func show_inspect(info: Dictionary) -> void:
	if info.is_empty():
		inspect_panel.visible = false
		return
	inspect_panel.visible = true
	var id: int = info.get("id", 0)
	var gn: String = info.get("given_name", "?")
	var sn: String = info.get("surname", "?")
	var fe: bool = info.get("female", false)
	var nb: bool = info.get("native_born", false)
	var eq: float = info.get("eq", 0.0)
	var apt: float = info.get("aptitude", 0.0)
	var text := ""
	text += "ID %09d\n" % id
	text += "%s %s  (%s, %s)\n" % [gn, sn, "F" if fe else "M", "native" if nb else "immigrant"]
	text += "EQ %.2f   Apt %.2f\n" % [eq, apt]
	if info.has("death_tick"):
		text += "died at tick %d\n" % info.get("death_tick")
	inspect_label.text = text

func hide_inspect() -> void:
	inspect_panel.visible = false
