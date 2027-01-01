extends Node
## Autoload UiRegistry: what the interface shows. A feature adds its tool or
## statistic here (see app/modules.gd) without editing game_ui.gd.

signal changed

var tools := {}
var stats := {}
var overlays := {}


## info: icon, title, order, and optionally tooltip, group (a rail divider
## separates groups) and options_panel, a
## Callable(city, ui_root) returning the panel shown while the tool is active.
func add_tool(id: String, info: Dictionary) -> void:
	tools[id] = info
	changed.emit()


## info: icon, title, order, value: Callable(city) -> String, and optionally
## trend: Callable(city) -> float, or widget: Callable(city) -> Control.
func add_stat(id: String, info: Dictionary) -> void:
	stats[id] = info
	changed.emit()


## info: icon, title, order, legend: [[Color, text], ..], set_active:
## Callable(city, on), combines: bool (may show alongside a colour overlay).
func add_overlay(id: String, info: Dictionary) -> void:
	overlays[id] = info
	changed.emit()


func remove(id: String) -> void:
	tools.erase(id)
	stats.erase(id)
	overlays.erase(id)
	changed.emit()


func sorted(entries: Dictionary) -> Array:
	var ids := entries.keys()
	ids.sort_custom(func(a: String, b: String) -> bool: return entries[a]["order"] < entries[b]["order"])
	return ids
