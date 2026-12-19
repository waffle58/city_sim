extends CanvasLayer

## Minimal HUD: sprinkle buttons + save.

@export var bridge_path: NodePath = "../CityBridge"
@export var sprinkle_count: int = 1

@onready var bridge: Node = get_node_or_null(bridge_path)

func _ready() -> void:
	var button := Button.new()
	button.text = "Sprinkle civ (%d)" % sprinkle_count
	button.position = Vector2(20, 20)
	button.size = Vector2(180, 40)
	button.pressed.connect(_on_sprinkle)
	add_child(button)

	var batch := Button.new()
	batch.text = "Sprinkle 10"
	batch.position = Vector2(20, 70)
	batch.size = Vector2(180, 40)
	batch.pressed.connect(func(): _on_sprinkle_n(10))
	add_child(batch)

	var save_btn := Button.new()
	save_btn.text = "Save"
	save_btn.position = Vector2(20, 120)
	save_btn.size = Vector2(180, 40)
	save_btn.pressed.connect(_on_save)
	add_child(save_btn)

func _on_sprinkle() -> void:
	_on_sprinkle_n(sprinkle_count)

func _on_sprinkle_n(n: int) -> void:
	if bridge == null:
		return
	var added: int = bridge.spawn_civs(n)
	print("sprinkled %d civ (total %d)" % [added, bridge.get_civ_count()])

func _on_save() -> void:
	if bridge == null:
		return
	var ok: bool = bridge.save_world()
	print("saved: ", ok)