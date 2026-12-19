extends Node3D

## Minimal road placement tool.
##   R          toggle road mode on/off (roads get placed only while on)
##   C          toggle curve mode (only while road mode is on)
##   Left-click place: in straight mode, first click starts chain (node),
##              each subsequent click adds a segment from the last node.
##              In curve mode, 4 clicks: A, B, ctrl_a, ctrl_b -> curved seg.
##	 N		    Toggle node snapping (only while road mode is on)
##   Right-click end the current chain (keeps placed roads)
##   Escape     reset chain, exit curve mode

@export var bridge_path: NodePath = "../CityBridge"
@onready var bridge: Node = get_node_or_null(bridge_path)

var road_mode := false
var curve_mode := false
var snap_nodes_enabled := true

const NODE_SNAP_RADIUS := 8.0

# Straight chain state.
var last_node := -1


# Curve state machine. 0=idle, 1=have A, 2=have A+B, 3=have A+B+ctrl_a.
var curve_state := 0
var curve_a := -1
var curve_b := -1
var curve_ctrl_a := Vector2.ZERO

func _input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed:
		_handle_key(event)
		return
	if event is InputEventMouseButton and event.pressed:
		if road_mode:
			_handle_mouse(event)
			get_viewport().set_input_as_handled()

func _handle_key(event: InputEventKey) -> void:
	match event.keycode:
		KEY_R:
			road_mode = not road_mode
			curve_mode = false
			_reset_chain()
			print("road mode: ", road_mode)
			get_viewport().set_input_as_handled()
		KEY_C:
			if road_mode:
				curve_mode = not curve_mode
				_reset_chain()
				print("curve mode: ", curve_mode)
				get_viewport().set_input_as_handled()
		KEY_ESCAPE:
			if road_mode:
				_reset_chain()
				curve_mode = false
				print("chain reset")
				get_viewport().set_input_as_handled()
		KEY_N:
			if road_mode:
				snap_nodes_enabled = not snap_nodes_enabled
				print("node snap: ", snap_nodes_enabled)
				get_viewport().set_input_as_handled()

func _reset_chain() -> void:
	last_node = -1
	curve_state = 0
	curve_a = -1
	curve_b = -1

func _handle_mouse(event: InputEventMouseButton) -> void:
	if bridge == null:
		return
	if event.button_index == MOUSE_BUTTON_RIGHT:
		_reset_chain()
		print("chain ended")
		return
	if event.button_index != MOUSE_BUTTON_LEFT:
		return
	var cam := get_viewport().get_camera_3d()
	if cam == null:
		return
	var hit = cam.pick_ground(event.position)
	if hit == null:
		return
	var sim_pos := Vector2(hit.x, hit.z)
	if curve_mode:
		_handle_curve_click(sim_pos)
	else:
		_handle_straight_click(sim_pos)

func _handle_straight_click(pos: Vector2) -> void:
	var new_node := _new_node(pos)
	if last_node >= 0:
		var seg_id: int = bridge.add_road_segment(last_node, new_node)
		if seg_id >= 0:
			print("road: segment %d (%d -> %d)" % [seg_id, last_node, new_node])
		else:
			print("road: segment failed (may already exist)")
	last_node = new_node

func _handle_curve_click(pos: Vector2) -> void:
	match curve_state:
		0:
			curve_a = _new_node(pos)
			curve_state = 1
			print("curve: A=%d placed; click B (other endpoint)" % curve_a)
		1:
			curve_b = _new_node(pos)
			curve_state = 2
			print("curve: B=%d placed; click ctrl_a" % curve_b)
		2:
			curve_ctrl_a = pos
			curve_state = 3
			print("curve: ctrl_a=(%.1f, %.1f); click ctrl_b" % [pos.x, pos.y])
		3:
			var seg_id: int = bridge.add_road_segment_curved(
				curve_a, curve_b,
				curve_ctrl_a.x, curve_ctrl_a.y,
				pos.x, pos.y,
			)
			if seg_id >= 0:
				print("curve: segment %d (A=%d B=%d)" % [seg_id, curve_a, curve_b])
			else:
				print("curve: failed")
			curve_state = 0
			curve_a = -1
			curve_b = -1
			last_node = -1

func _new_node(pos: Vector2) -> int:
	if snap_nodes_enabled:
		var buf: PackedFloat32Array = bridge.get_road_nodes_buffer()
		var count: int = buf.size() / 3
		var best_id := -1
		var best_sq := NODE_SNAP_RADIUS * NODE_SNAP_RADIUS
		for i in count:
			var nx := buf[i * 3 + 0]
			var ny := buf[i * 3 + 1]
			var nid := int(buf[i * 3 + 2])
			var dx := nx - pos.x
			var dy := ny - pos.y
			var sq := dx * dx + dy * dy
			if sq < best_sq:
				best_sq = sq
				best_id = nid
		if best_id >= 0:
			print("road: snap to node %d at (%.1f, %.1f)" % [best_id, pos.x, pos.y])
			return best_id
	var id: int = bridge.add_road_node(pos.x, pos.y)
	print("road: node %d at (%.1f, %.1f)" % [id, pos.x, pos.y])
	return id
