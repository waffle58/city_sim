use super::*;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn height_interpolates_and_clamps() {
    let mut t = Terrain::flat(2, 2, 1.0, 0);
    assert!(t.set_raw(1, 1, 200));
    assert!(close(t.height_at(0.0, 0.0), 10.0));
    assert!(close(t.height_at(-0.5, 0.0), 5.0));
    assert!(close(t.height_at(-100.0, -100.0), 0.0));
    assert!(close(t.height_at(100.0, 100.0), 0.0));
}

#[test]
fn slope_readout_uses_metres_and_reports_degrees() {
    let mut terrain = Terrain::flat(4, 4, 2.0, 0);
    for y in 0..=4 {
        for x in 0..=4 {
            terrain.set_raw(x, y, (x * 20) as u16);
        }
    }
    let slope = terrain.slope_degrees_at(0.0, 0.0).unwrap();
    assert!((slope - 26.56505).abs() < 0.01);
}

#[test]
fn mesh_surface_height_matches_chunk_triangle_interpolation_not_bilinear_patch() {
    let mut terrain = Terrain::flat(1, 1, 1.0, 0);
    terrain.set_raw(1, 0, 100);
    terrain.set_raw(0, 1, 200);
    terrain.set_raw(1, 1, 0);

    // The rendered mesh uses triangle [b,d,c] for this point.
    let expected = 0.25 * 5.0 + 0.5 * 0.0 + 0.25 * 10.0;
    let world_x = terrain.origin[0] + 0.75 * terrain.cell_size;
    let world_z = terrain.origin[1] + 0.75 * terrain.cell_size;
    assert!(close(
        terrain.height_at_mesh_surface(world_x, world_z),
        expected
    ));
    assert!(!close(terrain.height_at(world_x, world_z), expected));
}

#[test]
fn mesh_surface_height_matches_rendered_triangle_on_both_halves() {
    let mut terrain = Terrain::flat(1, 1, 2.0, 0);
    terrain.set_raw(1, 0, 100);
    terrain.set_raw(0, 1, 200);
    terrain.set_raw(1, 1, 300);
    let a = terrain.height_at_mesh_surface(
        terrain.origin[0] + 0.25 * terrain.cell_size,
        terrain.origin[1] + 0.25 * terrain.cell_size,
    );
    let b = terrain.height_at_mesh_surface(
        terrain.origin[0] + 0.75 * terrain.cell_size,
        terrain.origin[1] + 0.75 * terrain.cell_size,
    );
    assert!(close(a, 3.75));
    assert!(close(b, 11.25));
}

#[test]
fn raycast_hits_flat_surface_from_above() {
    let terrain = Terrain::flat(4, 4, 1.0, 0);
    let hit = terrain
        .raycast_surface([0.0, 10.0, 0.0], [0.0, -1.0, 0.0], 20.0)
        .unwrap();
    assert!(close(hit[0], 0.0));
    assert!(close(hit[1], 0.0));
    assert!(close(hit[2], 0.0));
}

#[test]
fn raycast_follows_rendered_triangles_on_uneven_terrain() {
    let mut terrain = Terrain::flat(2, 2, 1.0, 0);
    terrain.set_raw(1, 0, 100);
    // The point lies on the first mesh triangle's diagonal edge.
    let hit = terrain
        .raycast_surface([0.0, 20.0, 0.0], [0.0, -1.0, 0.0], 30.0)
        .unwrap();
    assert!(close(hit[1], 0.0));
    let sloped = terrain
        .raycast_surface([-0.5, 20.0, -0.5], [0.0, -1.0, 0.0], 30.0)
        .unwrap();
    assert!(close(sloped[1], 2.5));
}

#[test]
fn raycast_handles_angled_rays_and_returns_nearest_surface_hit() {
    let terrain = Terrain::flat(8, 8, 1.0, 0);
    let direction = [1.0, -1.0, 0.0];
    let hit = terrain
        .raycast_surface([-3.0, 3.0, 0.0], direction, 20.0)
        .unwrap();
    assert!(close(hit[0], 0.0));
    assert!(close(hit[1], 0.0));
}

#[test]
fn raycast_rejects_misses_behind_rays_and_out_of_range_hits() {
    let terrain = Terrain::flat(4, 4, 1.0, 0);
    assert!(terrain
        .raycast_surface([10.0, 5.0, 0.0], [0.0, -1.0, 0.0], 20.0)
        .is_none());
    assert!(terrain
        .raycast_surface([0.0, 5.0, 0.0], [0.0, 1.0, 0.0], 20.0)
        .is_none());
    assert!(terrain
        .raycast_surface([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], 4.0)
        .is_none());
    assert!(terrain
        .raycast_surface([0.0, 5.0, 0.0], [0.0, 0.0, 0.0], 20.0)
        .is_none());
}

#[test]
fn raycast_includes_terrain_edges() {
    let terrain = Terrain::flat(4, 4, 1.0, 0);
    let hit = terrain
        .raycast_surface([-2.0, 5.0, -2.0], [0.0, -1.0, 0.0], 10.0)
        .unwrap();
    assert!(close(hit[0], -2.0));
    assert!(close(hit[2], -2.0));
}

#[test]
fn set_raw_bumps_revision_only_when_valid() {
    let mut t = Terrain::flat(2, 2, 1.0, 0);
    assert!(!t.set_raw(3, 0, 5));
    assert_eq!(t.revision, 0);
    assert!(t.set_raw(2, 2, 5));
    assert_eq!(t.revision, 1);
}

#[test]
fn apply_and_revert_by_source() {
    let mut t = Terrain::flat(4, 4, 1.0, 0);
    assert!(!t.has_edits());
    let n = t.apply_edit(EditSource::PlayerBrush(1), &[(1, 1, 100.0), (2, 2, 200.0)]);
    assert_eq!(n, 2);
    assert!(t.has_edits());
    assert_eq!(t.raw_at(1, 1), 100.0);
    assert_eq!(t.raw_at(2, 2), 200.0);
    t.revert_source(EditSource::PlayerBrush(1));
    assert!(!t.has_edits());
    assert_eq!(t.raw_at(1, 1), 0.0);
    assert_eq!(t.raw_at(2, 2), 0.0);
}

#[test]
fn adjacent_brush_dabs_coalesce_into_one_undoable_stroke() {
    let mut terrain = Terrain::flat(4, 4, 1.0, 0);
    let source = EditSource::PlayerBrush(4);
    terrain.apply_edit(source, &[(1, 1, 10.0)]);
    terrain.apply_edit(source, &[(1, 1, 20.0), (2, 2, 30.0)]);

    assert_eq!(terrain.edits.len(), 1);
    assert_eq!(terrain.edits[0].cells.len(), 2);
    let first = terrain.edits[0]
        .cells
        .iter()
        .find(|cell| cell.x == 1 && cell.y == 1)
        .unwrap();
    assert_eq!((first.old, first.new), (0.0, 20.0));
    terrain.revert_source(source);
    assert_eq!(terrain.raw_at(1, 1), 0.0);
    assert_eq!(terrain.raw_at(2, 2), 0.0);
}

#[test]
fn raise_and_lower_brushes_use_metres_with_soft_edge_falloff() {
    let mut terrain = Terrain::flat(8, 8, 1.0, 0);
    let center = [
        terrain.origin[0] + 4.0 * terrain.cell_size,
        terrain.origin[1] + 4.0 * terrain.cell_size,
    ];
    let source = EditSource::PlayerBrush(1);
    assert!(terrain.apply_brush(source, center, 2.0, 0.1, TerrainBrushMode::Raise, 0.0) > 0);
    assert_eq!(terrain.raw_at(4, 4), 2.0);
    assert_eq!(terrain.raw_at(6, 4), 0.0);
    terrain.apply_brush(source, center, 2.0, 0.1, TerrainBrushMode::Lower, 0.0);
    assert_eq!(terrain.raw_at(4, 4), 0.0);
}

#[test]
fn smooth_brush_reduces_a_peak_and_flatten_uses_target_elevation() {
    let mut terrain = Terrain::flat(8, 8, 1.0, 0);
    let center = [
        terrain.origin[0] + 4.0 * terrain.cell_size,
        terrain.origin[1] + 4.0 * terrain.cell_size,
    ];
    terrain.set_raw(4, 4, 200);
    let source = EditSource::PlayerBrush(2);
    terrain.apply_brush(source, center, 2.0, 1.0, TerrainBrushMode::Smooth, 0.0);
    assert!(terrain.raw_at(4, 4) < 200.0);
    assert!(terrain.raw_at(4, 3) > 0.0);

    terrain.apply_brush(source, center, 2.0, 1.0, TerrainBrushMode::Flatten, 1.0);
    assert_eq!(terrain.raw_at(4, 4), 20.0);
    assert_eq!(terrain.raw_at(6, 4), 0.0);
}

#[test]
fn smooth_brush_uses_a_broader_kernel_for_large_radii() {
    let mut local = Terrain::flat(24, 24, 1.0, 0);
    let mut broad = local.clone();
    let center = [
        local.origin[0] + 12.0 * local.cell_size,
        local.origin[1] + 12.0 * local.cell_size,
    ];
    for y in 11..=13 {
        for x in 11..=13 {
            local.set_raw(x, y, 200);
            broad.set_raw(x, y, 200);
        }
    }

    local.apply_brush(
        EditSource::PlayerBrush(4),
        center,
        2.0,
        1.0,
        TerrainBrushMode::Smooth,
        0.0,
    );
    broad.apply_brush(
        EditSource::PlayerBrush(5),
        center,
        8.0,
        1.0,
        TerrainBrushMode::Smooth,
        0.0,
    );

    assert!(
        broad.raw_at(12, 12) < local.raw_at(12, 12),
        "a broad smoothing brush should use a wider neighborhood"
    );
}

#[test]
fn swept_raise_brush_shapes_a_continuous_ridge_in_one_dab() {
    let mut terrain = Terrain::flat(32, 32, 1.0, 0);
    let start = [terrain.origin[0] + 8.0, terrain.origin[1] + 16.0];
    let end = [terrain.origin[0] + 24.0, terrain.origin[1] + 16.0];
    let changed = terrain.apply_brush_sweep(
        EditSource::PlayerBrush(3),
        start,
        end,
        3.0,
        1.0,
        TerrainBrushMode::Raise,
        0.0,
    );

    assert!(changed > 0);
    assert_eq!(terrain.raw_at(16, 16), 20.0);
    assert_eq!(terrain.raw_at(8, 16), 20.0);
    assert!((terrain.raw_at(16, 18) - 5.185).abs() < 0.01);
    assert_eq!(terrain.raw_at(16, 20), 0.0);
}

#[test]
fn level_brush_keeps_a_broad_flat_interior_and_softens_the_edge() {
    let mut terrain = Terrain::flat(32, 32, 1.0, 0);
    let center = [terrain.origin[0] + 16.0, terrain.origin[1] + 16.0];
    for y in 4..=28 {
        for x in 4..=28 {
            terrain.set_raw(x, y, (x * 2 + y) as u16);
        }
    }

    terrain.apply_brush(
        EditSource::PlayerBrush(4),
        center,
        10.0,
        1.0,
        TerrainBrushMode::Level,
        5.0,
    );

    assert_eq!(terrain.raw_at(16, 16), 100.0);
    assert_eq!(terrain.raw_at(17, 16), 100.0);
    assert_ne!(terrain.raw_at(25, 16), 100.0);
    assert_eq!(terrain.raw_at(26, 16), 68.0);
}

#[test]
fn contour_lines_trace_height_transitions_in_world_space() {
    let mut terrain = Terrain::flat(8, 8, 2.0, 0);
    terrain.set_raw(4, 4, 100);

    let lines = terrain.contour_segments(1.0, 128, [0.0, 0.0]);

    assert!(!lines.is_empty());
    assert_eq!(lines.len() % 2, 0);
    assert!(lines.iter().all(|point| {
        point[0] >= terrain.origin[0]
            && point[0] <= terrain.extent()[2]
            && point[2] >= terrain.origin[1]
            && point[2] <= terrain.extent()[3]
    }));
    assert!(lines.iter().any(|point| (point[1] - 1.02).abs() < 1e-4));
}

#[test]
fn reset_to_source_clears_all() {
    let mut t = Terrain::flat(4, 4, 1.0, 5);
    t.apply_edit(EditSource::PlayerBrush(1), &[(1, 1, 50.0)]);
    t.grade_chunk(
        0,
        |x, y, natural| if (x, y) == (2, 2) { 40.0 } else { natural },
    );
    t.reset_to_source();
    assert!(!t.has_edits());
    assert_eq!(t.raw_at(1, 1), 5.0);
    assert_eq!(t.raw_at(2, 2), 5.0);
}

#[test]
fn chunk_revision_tracks_only_touched_chunks() {
    // 40x40 cells with chunk 16 → 3x3 chunks
    let mut t = Terrain::flat(40, 40, 1.0, 0);
    t.apply_edit(EditSource::PlayerBrush(1), &[(0, 0, 10.0)]);
    for i in 0..(t.chunks_x() * t.chunks_y()) as usize {
        assert_eq!(t.chunk_revision(i) > 0, i == 0);
    }
}

#[test]
fn chunk_revision_invalidates_all_chunks_sharing_boundary_vertices() {
    let mut terrain = Terrain::flat(64, 64, 1.0, 0);
    terrain.set_raw(16, 16, 25);
    let chunks_x = terrain.chunks_x();
    for cy in 0..terrain.chunks_y() {
        for cx in 0..chunks_x {
            let index = (cy * chunks_x + cx) as usize;
            let should_change = cx <= 1 && cy <= 1;
            assert_eq!(terrain.chunk_revision(index) > 0, should_change);
        }
    }
}

/// A map whose ground rises 1 raw unit every 2 metres eastwards.
fn ramp_map() -> std::sync::Arc<MapData> {
    std::sync::Arc::new(MapData {
        id: 1,
        layers: vec![crate::mapdata::MapLayer {
            origin: [-40_000.0, -40_000.0],
            spacing: 20_000.0,
            cols: 5,
            rows: 5,
            offset: 0.0,
            scale: HEIGHT_UNIT,
            data: (0..25).map(|i| (i % 5) * 10_000).collect(),
        }],
        ..Default::default()
    })
}

#[test]
fn huge_map_terrain_stores_only_edited_ground() {
    let mut terrain = Terrain::from_map(35_000, 2.0, ramp_map());
    let (x, y) = (17_500, 30_000);
    let natural = terrain.raw_at(x, y);
    assert!((natural - 20_000.0).abs() < 5.0, "{natural}");
    let beside = terrain.raw_at(x + 1, y);
    assert!(terrain.tiles.is_empty());

    let source = EditSource::PlayerBrush(1);
    terrain.apply_edit(source, &[(x as u32, y as u32, 50.0)]);
    assert_eq!(terrain.raw_at(x, y), 50.0);
    assert_eq!(terrain.raw_at(x + 1, y), beside);
    assert_eq!(terrain.tiles.len(), 1);

    let loaded = Terrain::from_save_data(terrain.save_data(), terrain.map().cloned()).unwrap();
    assert_eq!(loaded.raw_at(x, y), 50.0);
    terrain.revert_source(source);
    assert_eq!(terrain.raw_at(x, y), natural);
}

#[test]
fn long_rays_hit_distant_ground() {
    let terrain = Terrain::from_map(35_000, 2.0, ramp_map());
    let hit = terrain
        .raycast_surface([0.0, 6_000.0, 0.0], [0.5, -1.0, 0.25], 40_000.0)
        .unwrap();
    assert!((hit[1] - terrain.height_at(hit[0], hit[2])).abs() < 0.5);
}

#[test]
fn saved_edits_keep_their_shape_when_the_ground_under_them_changed() {
    let mut terrain = Terrain::from_map(1_000, 2.0, ramp_map());
    terrain.apply_edit(EditSource::PlayerBrush(1), &[(500, 500, 21_000.0)]);
    let mut data = terrain.save_data();
    // An older version saw this ground 20 raw units higher.
    data.edits[0].cells[0].old += 20.0;
    let loaded = Terrain::from_save_data(data, terrain.map().cloned()).unwrap();
    assert!((loaded.raw_at(500, 500) - 20_980.0).abs() < 0.1);
}

#[test]
fn windows_show_the_same_ground_as_single_vertices() {
    let mut terrain = Terrain::from_map(1_000, 2.0, ramp_map());
    terrain.apply_brush(
        EditSource::PlayerBrush(1),
        [35.0, 20.0],
        30.0,
        5.0,
        TerrainBrushMode::Raise,
        0.0,
    );
    let window = Window {
        level: 0,
        x: -40,
        z: -30,
        cols: 90,
        rows: 70,
    };
    let mut heights = vec![0.0; window.len()];
    terrain.fill_heights(&window, &mut heights);
    for (i, height) in heights.iter().enumerate() {
        let x = (window.x + (i % window.cols) as i32) as f32 * 2.0;
        let z = (window.z + (i / window.cols) as i32) as f32 * 2.0;
        assert!((terrain.height_at(x, z) - height).abs() < 2e-3, "{x} {z}");
    }
    // A coarse texel holds the mean of the edit around it.
    let coarse = Window {
        level: 5,
        x: 0,
        z: 0,
        cols: 3,
        rows: 3,
    };
    let mut edited = vec![0.0; 9];
    terrain.fill_heights(&coarse, &mut edited);
    let mut natural = vec![0.0; 9];
    terrain.ground().unwrap().fill(&coarse, &mut natural);
    assert!(edited[0] - natural[0] > 0.1 && edited[0] - natural[0] < 5.0);
    assert_eq!(edited[8], natural[8]);
}
