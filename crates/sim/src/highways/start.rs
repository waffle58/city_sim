//! The starting ground of a new city: a short road off the highway that ends
//! on a dry, gently flattened patch.

use crate::mapdata::MapData;
use crate::roads::{RoadProfile, Roads};
use crate::terrain::{EditSource, Terrain};
use crate::HEIGHT_UNIT;

/// Level ground in the middle of the patch, and where it meets the old ground.
const PAD_M: f32 = 90.0;
const BLEND_M: f32 = 160.0;
/// Lengths tried for the road from the highway to the middle of the patch.
const SPURS_M: [f32; 3] = [220.0, 350.0, 500.0];
/// Height above the sea that counts as dry.
const DRY_M: f32 = 4.0;
const RIVER_MARGIN_M: f32 = 60.0;
/// Edit source of the levelled patch; player strokes count up from zero.
const PAD_STROKE: u64 = u64::MAX;

struct Site {
    node: u32,
    pad: [f32; 2],
    level: f32,
    score: f32,
}

fn dry(map: &MapData, p: [f32; 2]) -> bool {
    let near_river = map.rivers.iter().any(|river| {
        river.points.iter().any(|r| {
            (r.x - p[0]).hypot(r.z - p[1]) < RIVER_MARGIN_M + r.width * 0.5
        })
    });
    !near_river && !map.lakes.iter().any(|lake| lake.contains(p[0], p[1]))
}

/// Points of the patch: its middle and three rings.
fn patch(pad: [f32; 2]) -> impl Iterator<Item = [f32; 2]> {
    std::iter::once(pad).chain([45.0, 90.0, 130.0].into_iter().flat_map(move |r| {
        (0..8).map(move |i| {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            [pad[0] + r * a.cos(), pad[1] + r * a.sin()]
        })
    }))
}

/// Lower is better: flat patch, easy road up to it, close to the shore.
fn judge(terrain: &Terrain, map: &MapData, from: [f32; 2], pad: [f32; 2]) -> Option<(f32, f32)> {
    let distance = (pad[0] - from[0]).hypot(pad[1] - from[1]);
    let [x0, z0, x1, z1] = terrain.extent();
    let margin = 500.0;
    if pad[0] < x0 + margin || pad[0] > x1 - margin || pad[1] < z0 + margin || pad[1] > z1 - margin
    {
        return None;
    }
    let dry_level = map.sea_level.map_or(f32::MIN, |sea| sea + DRY_M);
    let mut heights: Vec<f32> = patch(pad)
        .map(|p| terrain.natural_height_at(p[0], p[1]))
        .collect();
    if heights.iter().any(|&h| h < dry_level) {
        return None;
    }
    heights.sort_by(f32::total_cmp);
    let level = heights[heights.len() / 2];
    let rough = heights.iter().map(|h| (h - level).abs()).sum::<f32>() / heights.len() as f32;
    let climb = (level - terrain.natural_height_at(from[0], from[1])).abs();
    // Cheap rejects come before the river search.
    if rough > 7.0 || climb > distance * 0.08 {
        return None;
    }
    let shore = map.sea_level.map_or(2_000.0, |sea| {
        [300.0, 700.0, 1_200.0, 2_000.0]
            .into_iter()
            .find(|&r| {
                (0..16).any(|i| {
                    let a = i as f32 * std::f32::consts::PI / 8.0;
                    terrain.natural_height_at(pad[0] + r * a.cos(), pad[1] + r * a.sin()) < sea
                })
            })
            .unwrap_or(3_000.0)
    });
    let wet = patch(pad)
        .chain((1..5).map(|i| {
            let t = i as f32 / 5.0;
            [from[0] + (pad[0] - from[0]) * t, from[1] + (pad[1] - from[1]) * t]
        }))
        .any(|p| !dry(map, p));
    (!wet).then(|| (rough * 4.0 + climb * 0.5 + shore / 250.0 + distance / 100.0, level))
}

fn best_site(roads: &Roads, terrain: &Terrain, map: &MapData) -> Option<Site> {
    let mut best: Option<Site> = None;
    for node in &roads.nodes {
        let near: Vec<[f32; 2]> = roads
            .segments
            .iter()
            .filter(|s| s.a == node.id || s.b == node.id)
            .filter_map(|s| {
                let other = if s.a == node.id { s.b } else { s.a };
                roads.nodes.iter().find(|n| n.id == other).map(|n| n.pos)
            })
            .collect();
        let [a, b] = near[..] else { continue };
        let along = [b[0] - a[0], b[1] - a[1]];
        let length = along[0].hypot(along[1]).max(1e-3);
        for reach in SPURS_M.into_iter().flat_map(|spur| [-spur, spur]) {
            let pad = [
                node.pos[0] - along[1] / length * reach,
                node.pos[1] + along[0] / length * reach,
            ];
            if let Some((score, level)) = judge(terrain, map, node.pos, pad) {
                if best.as_ref().is_none_or(|b| score < b.score) {
                    best = Some(Site {
                        node: node.id,
                        pad,
                        level,
                        score,
                    });
                }
            }
        }
    }
    best
}

fn level_patch(terrain: &mut Terrain, pad: [f32; 2], level: f32) {
    let cell = terrain.cell_size;
    let origin = terrain.origin;
    let index = |v: f32, axis: usize| ((v - origin[axis]) / cell).max(0.0) as u32;
    let mut cells = Vec::new();
    for y in index(pad[1] - BLEND_M, 1)..=index(pad[1] + BLEND_M, 1) {
        for x in index(pad[0] - BLEND_M, 0)..=index(pad[0] + BLEND_M, 0) {
            let at = [origin[0] + x as f32 * cell, origin[1] + y as f32 * cell];
            let r = (at[0] - pad[0]).hypot(at[1] - pad[1]);
            let t = ((BLEND_M - r) / (BLEND_M - PAD_M)).clamp(0.0, 1.0);
            if t > 0.0 {
                // Edits are in height units, not metres.
                let height = terrain.natural_raw_at(x as i32, y as i32);
                // Not quite flat, so the patch still reads as land.
                let weight = 0.95 * t * t * (3.0 - 2.0 * t);
                cells.push((x, y, height + (level / HEIGHT_UNIT - height) * weight));
            }
        }
    }
    terrain.apply_edit(EditSource::PlayerBrush(PAD_STROKE), &cells);
}

/// A plain county road without sidewalks.
fn rural(template: &RoadProfile) -> RoadProfile {
    RoadProfile {
        name: "Rural Road".into(),
        category: "Small".into(),
        width: 7.9,
        speed_limit: 11.0,
        sidewalk_width: 0.0,
        shoulder_width: 0.6,
        curb_height: 0.0,
        curb_width: 0.0,
        ..template.clone()
    }
}

/// Levels the best patch beside the highway and runs a dead-end road onto it.
/// Nothing happens on a map with no suitable ground.
pub(crate) fn build(roads: &mut Roads, terrain: &mut Terrain) {
    let Some(map) = terrain.map().cloned() else {
        return;
    };
    let Some(site) = best_site(roads, terrain, &map) else {
        return;
    };
    level_patch(terrain, site.pad, site.level);
    let profile = rural(&roads.profiles[0]);
    let profile = roads.add_profile(profile).expect("valid rural profile");
    let end = roads.add_node(site.pad);
    if roads.add_segment(site.node, end, profile).is_ok() {
        roads.start_area = Some([site.pad[0], site.pad[1], PAD_M]);
    }
}
