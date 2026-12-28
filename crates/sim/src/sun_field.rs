//! CPU-side directional sun-shadow field.
//!
//! The field stores the maximum upstream height projected onto each receiver
//! cell. It is renderer-independent derived data and is not serialized into
//! city saves or simulation state.
//!
//! The major-axis work layout keeps the dependency direction contiguous in
//! memory. Results are exported in row-major order for texture upload.
//! This first step intentionally implements hard shadow ceilings only;
//! penumbra filtering, incremental invalidation, rings, worker scheduling,
//! and GPU upload are separate integration steps.

use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SunFieldError {
    ZeroDimensions,
    HeightCountMismatch,
    InvalidOrigin,
    InvalidCellSize,
    InvalidSunDirection,
    InvalidSunElevation,
}

impl std::fmt::Display for SunFieldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::ZeroDimensions => "sun field dimensions must be non-zero",
            Self::HeightCountMismatch => "height count does not match sun field dimensions or contains non-finite values",
            Self::InvalidOrigin => "sun field origin must be finite",
            Self::InvalidCellSize => "sun field cell size must be finite and positive",
            Self::InvalidSunDirection => "horizontal sun direction must be finite and non-zero",
            Self::InvalidSunElevation => "sun elevation must be finite and in [0, pi/2)",
        };
        f.write_str(message)
    }
}

impl std::error::Error for SunFieldError {}

/// Sampled height data and its derived directional-shadow ceiling map.
///
/// The sun direction points horizontally from a receiver toward the sun.
/// Heights and origin use the caller's world-space units. A ceiling value is
/// the maximum receiver height still occluded by upstream geometry.
#[derive(Clone, Debug)]
pub struct SunField {
    width: usize,
    height: usize,
    cell_size: f32,
    origin: [f32; 2],
    /// Receiver surface heights used for polygon placement and shadow depth.
    ground_heights: Vec<f32>,
    /// Occluder top-height field propagated by the directional sweep.
    heights: Vec<f32>,
    ceiling: Vec<f32>,
}

impl SunField {
    pub fn new(
        width: usize,
        height: usize,
        cell_size: f32,
        origin: [f32; 2],
        heights: Vec<f32>,
    ) -> Result<Self, SunFieldError> {
        if width == 0 || height == 0 {
            return Err(SunFieldError::ZeroDimensions);
        }
        Self::new_with_occluders(
            width, height, cell_size, origin, heights.clone(), heights,
        )
    }

    /// Construct a SunField with independent receiver terrain and caster top heights.
    ///
    /// Both buffers are row-major (z * width + x). The directional sweep uses
    /// occluder_heights; polygon depth and vertex Y use ground_heights.
    pub fn new_with_occluders(
        width: usize,
        height: usize,
        cell_size: f32,
        origin: [f32; 2],
        ground_heights: Vec<f32>,
        occluder_heights: Vec<f32>,
    ) -> Result<Self, SunFieldError> {
        if width == 0 || height == 0 {
            return Err(SunFieldError::ZeroDimensions);
        }
        let expected = width.saturating_mul(height);
        if ground_heights.len() != expected
            || occluder_heights.len() != expected
            || ground_heights.iter().chain(occluder_heights.iter()).any(|v| !v.is_finite())
        {
            return Err(SunFieldError::HeightCountMismatch);
        }
        if origin.iter().any(|v| !v.is_finite()) {
            return Err(SunFieldError::InvalidOrigin);
        }
        if !cell_size.is_finite() || cell_size <= 0.0 {
            return Err(SunFieldError::InvalidCellSize);
        }
        Ok(Self {
            width,
            height,
            cell_size,
            origin,
            ceiling: occluder_heights.clone(),
            ground_heights,
            heights: occluder_heights,
        })
    }

    pub fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    pub fn origin(&self) -> [f32; 2] {
        self.origin
    }

    pub fn cell_size(&self) -> f32 {
        self.cell_size
    }

    /// Original sampled heights in row-major order (z * width + x).
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// Derived shadow ceilings in row-major order (z * width + x).
    pub fn ceilings(&self) -> &[f32] {
        &self.ceiling
    }

    /// Rebuild the shadow ceiling field for a horizontal direction toward the sun.
    ///
    /// The horizontal direction is normalized internally. Elevation is in
    /// radians above the horizon; zero is valid, pi/2 and above are invalid.
    pub fn rebuild(
        &mut self,
        sun_direction: [f32; 2],
        sun_elevation_radians: f32,
    ) -> Result<&[f32], SunFieldError> {
        if sun_direction.iter().any(|v| !v.is_finite()) {
            return Err(SunFieldError::InvalidSunDirection);
        }
        if !sun_elevation_radians.is_finite()
            || !(0.0..FRAC_PI_2).contains(&sun_elevation_radians)
        {
            return Err(SunFieldError::InvalidSunElevation);
        }
        let length = (sun_direction[0] * sun_direction[0]
            + sun_direction[1] * sun_direction[1])
            .sqrt();
        if length <= 1.0e-8 {
            return Err(SunFieldError::InvalidSunDirection);
        }
        let sun = [sun_direction[0] / length, sun_direction[1] / length];
        let x_major = sun[0].abs() >= sun[1].abs();
        let (major_len, minor_len, major_component, minor_component) = if x_major {
            (self.width, self.height, sun[0], sun[1])
        } else {
            (self.height, self.width, sun[1], sun[0])
        };
        let major_step = if major_component > 0.0 { 1isize } else { -1isize };
        let minor_per_major = minor_component / major_component.abs();
        let horizontal_step = self.cell_size / major_component.abs();
        let vertical_drop = horizontal_step * sun_elevation_radians.tan();

        // The major axis comes first in this work buffer. X-major sweeps use
        // a transposed layout; Z-major sweeps already match row-major input.
        let mut work = vec![0.0f32; self.heights.len()];
        for major in 0..major_len {
            for minor in 0..minor_len {
                let (x, z) = if x_major { (major, minor) } else { (minor, major) };
                work[major * minor_len + minor] = self.heights[z * self.width + x];
            }
        }

        if major_step > 0 {
            for major in (0..major_len).rev() {
                Self::sweep_plane(
                    &mut work, major, major_len, minor_len, major_step,
                    minor_per_major, vertical_drop,
                );
            }
        } else {
            for major in 0..major_len {
                Self::sweep_plane(
                    &mut work, major, major_len, minor_len, major_step,
                    minor_per_major, vertical_drop,
                );
            }
        }

        // Export row-major data for the eventual GPU texture.
        for major in 0..major_len {
            for minor in 0..minor_len {
                let (x, z) = if x_major { (major, minor) } else { (minor, major) };
                self.ceiling[z * self.width + x] = work[major * minor_len + minor];
            }
        }
        Ok(&self.ceiling)
    }

    fn sweep_plane(
        work: &mut [f32],
        major: usize,
        major_len: usize,
        minor_len: usize,
        major_step: isize,
        minor_per_major: f32,
        vertical_drop: f32,
    ) {
        let upstream_major = major as isize + major_step;
        if upstream_major < 0 || upstream_major >= major_len as isize {
            return;
        }
        let upstream_base = upstream_major as usize * minor_len;
        let current_base = major * minor_len;
        for minor in 0..minor_len {
            let upstream_minor = minor as f32 + minor_per_major;
            let lo = upstream_minor.floor() as isize;
            let hi = lo + 1;
            let fraction = upstream_minor - lo as f32;
            let current = current_base + minor;
            let current_height = work[current];
            // Interpolate between the two adjacent predecessor samples. An
            // out-of-field predecessor contributes the current height rather
            // than importing an artificial edge blocker.
            let lo_height = if lo >= 0 && lo < minor_len as isize {
                work[upstream_base + lo as usize]
            } else {
                current_height
            };
            let hi_height = if hi >= 0 && hi < minor_len as isize {
                work[upstream_base + hi as usize]
            } else {
                current_height
            };
            let upstream_ceiling = lo_height + (hi_height - lo_height) * fraction;
            work[current] = current_height.max(upstream_ceiling - vertical_drop);
        }
    }


    /// Build a filled triangle mesh for the shadowed portion of the field.
    ///
    /// The scalar field is clipped independently inside each grid cell. Each cell
    /// is split into four triangles around a shared center sample, then each
    /// triangle is clipped against the shadow-depth threshold. This avoids fragile
    /// global contour stitching, handles disconnected regions and field edges,
    /// and preserves linearly interpolated boundaries without dilating the mask.
    ///
    /// Each output record contains three world-space XYZ vertices (9 floats).
    pub fn shadow_polygon_triangles(&self, threshold: f32) -> Vec<[f32; 9]> {
        if !threshold.is_finite() || self.width < 2 || self.height < 2 {
            return Vec::new();
        }

        #[derive(Clone, Copy)]
        struct Sample {
            x: f32,
            z: f32,
            y: f32,
            depth: f32,
        }

        fn crossing(a: Sample, b: Sample, threshold: f32) -> Sample {
            let delta = b.depth - a.depth;
            let t = if delta.abs() <= f32::EPSILON {
                0.5
            } else {
                ((threshold - a.depth) / delta).clamp(0.0, 1.0)
            };
            Sample {
                x: a.x + (b.x - a.x) * t,
                z: a.z + (b.z - a.z) * t,
                y: a.y + (b.y - a.y) * t,
                depth: threshold,
            }
        }

        // Fixed-size stack buffer: this runs once or more per grid cell and
        // must not allocate a temporary Vec for every clipped triangle.
        fn clip_triangle(triangle: [Sample; 3], threshold: f32) -> ([Sample; 4], usize) {
            let mut output = [triangle[0]; 4];
            let mut count = 0usize;
            let mut previous = triangle[2];
            let mut previous_inside = previous.depth > threshold;
            for current in triangle {
                let current_inside = current.depth > threshold;
                if current_inside != previous_inside {
                    output[count] = crossing(previous, current, threshold);
                    count += 1;
                }
                if current_inside {
                    output[count] = current;
                    count += 1;
                }
                previous = current;
                previous_inside = current_inside;
            }
            (output, count)
        }

        let mut triangles = Vec::new();
        for z in 0..self.height - 1 {
            for x in 0..self.width - 1 {
                let sample = |sx: usize, sz: usize| {
                    let index = sz * self.width + sx;
                    let ground = self.ground_heights[index];
                    Sample {
                        x: self.origin[0] + sx as f32 * self.cell_size,
                        z: self.origin[1] + sz as f32 * self.cell_size,
                        y: ground,
                        depth: self.ceiling[index] - ground,
                    }
                };
                let tl = sample(x, z);
                let tr = sample(x + 1, z);
                let br = sample(x + 1, z + 1);
                let bl = sample(x, z + 1);
                let center = Sample {
                    x: (tl.x + tr.x + br.x + bl.x) * 0.25,
                    z: (tl.z + tr.z + br.z + bl.z) * 0.25,
                    y: (tl.y + tr.y + br.y + bl.y) * 0.25,
                    depth: (tl.depth + tr.depth + br.depth + bl.depth) * 0.25,
                };

                let all_inside = tl.depth > threshold && tr.depth > threshold
                    && br.depth > threshold && bl.depth > threshold;
                let all_outside = tl.depth <= threshold && tr.depth <= threshold
                    && br.depth <= threshold && bl.depth <= threshold;
                if all_inside {
                    triangles.push([tl.x, tl.y, tl.z, tr.x, tr.y, tr.z, br.x, br.y, br.z]);
                    triangles.push([tl.x, tl.y, tl.z, br.x, br.y, br.z, bl.x, bl.y, bl.z]);
                    continue;
                }
                if all_outside && center.depth <= threshold {
                    continue;
                }

                for triangle in [
                    [tl, tr, center],
                    [tr, br, center],
                    [br, bl, center],
                    [bl, tl, center],
                ] {
                    let (clipped, count) = clip_triangle(triangle, threshold);
                    if count < 3 {
                        continue;
                    }
                    for i in 1..count - 1 {
                        let a = clipped[0];
                        let b = clipped[i];
                        let c = clipped[i + 1];
                        triangles.push([a.x, a.y, a.z, b.x, b.y, b.z, c.x, c.y, c.z]);
                    }
                }
            }
        }
        triangles
    }

    /// Extract straight contour segments from the derived shadow-depth field.
    ///
    /// Each returned record is [x0, z0, x1, z1] in world coordinates. Edge
    /// crossings are linearly interpolated between field samples, so the
    /// contour is not constrained to cell corners. Segments are intentionally
    /// returned unstitched: callers can validate topology before constructing
    /// closed polygons or triangulating regions.
    ///
    /// Shadow depth is ceiling - sampled terrain height. Values greater than
    /// `threshold` are considered shadowed. This does not modify the source
    /// ceiling field and therefore cannot dilate its occlusion data.
    pub fn shadow_contour_segments(&self, threshold: f32) -> Vec<[f32; 4]> {
        if !threshold.is_finite() || self.width < 2 || self.height < 2 {
            return Vec::new();
        }

        #[derive(Clone, Copy)]
        struct Point { x: f32, z: f32, value: f32 }

        fn crossing(a: Point, b: Point, threshold: f32) -> [f32; 2] {
            let delta = b.value - a.value;
            let t = if delta.abs() <= f32::EPSILON {
                0.5
            } else {
                ((threshold - a.value) / delta).clamp(0.0, 1.0)
            };
            [a.x + (b.x - a.x) * t, a.z + (b.z - a.z) * t]
        }

        let mut segments = Vec::new();
        for z in 0..self.height - 1 {
            for x in 0..self.width - 1 {
                let sample = |sx: usize, sz: usize| {
                    let index = sz * self.width + sx;
                    Point {
                        x: self.origin[0] + sx as f32 * self.cell_size,
                        z: self.origin[1] + sz as f32 * self.cell_size,
                        value: self.ceiling[index] - self.heights[index],
                    }
                };
                let tl = sample(x, z);
                let tr = sample(x + 1, z);
                let br = sample(x + 1, z + 1);
                let bl = sample(x, z + 1);
                let corners = [tl, tr, br, bl];
                let mut case_index = 0u8;
                for (i, point) in corners.iter().enumerate() {
                    if point.value > threshold {
                        case_index |= 1 << i;
                    }
                }
                if case_index == 0 || case_index == 15 {
                    continue;
                }

                // Edge order: top, right, bottom, left.
                let edges = [
                    crossing(tl, tr, threshold),
                    crossing(tr, br, threshold),
                    crossing(bl, br, threshold),
                    crossing(tl, bl, threshold),
                ];
                let pairs: &[(usize, usize)] = match case_index {
                    1 => &[(3, 2)],
                    2 => &[(2, 1)],
                    3 => &[(3, 1)],
                    4 => &[(0, 1)],
                    5 => {
                        // Resolve the saddle by the bilinear cell-center value.
                        let center = (tl.value + tr.value + br.value + bl.value) * 0.25;
                        if center > threshold { &[(0, 1), (2, 3)] }
                        else { &[(0, 3), (1, 2)] }
                    },
                    6 => &[(0, 2)],
                    7 => &[(0, 3)],
                    8 => &[(0, 3)],
                    9 => &[(0, 2)],
                    10 => {
                        let center = (tl.value + tr.value + br.value + bl.value) * 0.25;
                        if center > threshold { &[(0, 3), (1, 2)] }
                        else { &[(0, 1), (2, 3)] }
                    },
                    11 => &[(0, 1)],
                    12 => &[(3, 1)],
                    13 => &[(2, 1)],
                    14 => &[(3, 2)],
                    _ => &[],
                };
                for &(a, b) in pairs {
                    let p0 = edges[a];
                    let p1 = edges[b];
                    segments.push([p0[0], p0[1], p1[0], p1[1]]);
                }
            }
        }
        segments
    }

    /// Bilinearly sample the ceiling map at a world X/Z position.
    /// Returns None outside the field bounds.
    pub fn sample_ceiling(&self, world_x: f32, world_z: f32) -> Option<f32> {
        if !world_x.is_finite() || !world_z.is_finite() {
            return None;
        }
        let gx = (world_x - self.origin[0]) / self.cell_size;
        let gz = (world_z - self.origin[1]) / self.cell_size;
        if gx < 0.0 || gz < 0.0
            || gx > (self.width - 1) as f32
            || gz > (self.height - 1) as f32
        {
            return None;
        }
        let x0 = gx.floor() as usize;
        let z0 = gz.floor() as usize;
        let x1 = (x0 + 1).min(self.width - 1);
        let z1 = (z0 + 1).min(self.height - 1);
        let tx = gx - x0 as f32;
        let tz = gz - z0 as f32;
        let a = self.ceiling[z0 * self.width + x0];
        let b = self.ceiling[z0 * self.width + x1];
        let c = self.ceiling[z1 * self.width + x0];
        let d = self.ceiling[z1 * self.width + x1];
        let top = a + (b - a) * tx;
        let bottom = c + (d - c) * tx;
        Some(top + (bottom - top) * tz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(width: usize, height: usize, heights: Vec<f32>) -> SunField {
        SunField::new(width, height, 1.0, [0.0, 0.0], heights).unwrap()
    }

    #[test]
    fn polygon_vertices_use_receiver_ground_not_caster_top_heights() {
        let ground = vec![2.0; 5 * 3];
        let mut occluders = ground.clone();
        occluders[1 * 5 + 3] = 12.0;
        let mut f = SunField::new_with_occluders(
            5, 3, 1.0, [0.0, 0.0], ground, occluders,
        ).unwrap();
        f.rebuild([1.0, 0.0], 0.5).unwrap();
        let triangles = f.shadow_polygon_triangles(0.1);
        assert!(!triangles.is_empty());
        for vertex in triangles.iter().flat_map(|triangle| triangle.chunks_exact(3)) {
            assert!((vertex[1] - 2.0).abs() < 1.0e-6,
                "polygon vertex escaped receiver surface: {vertex:?}");
        }
    }

    #[test]
    fn polygon_mesh_is_empty_for_unshadowed_field() {
        let mut f = field(4, 4, vec![0.0; 16]);
        f.rebuild([1.0, 0.0], 0.5).unwrap();
        assert!(f.shadow_polygon_triangles(0.01).is_empty());
    }

    #[test]
    fn polygon_mesh_covers_shadowed_samples_and_stays_inside_field() {
        let mut heights = vec![0.0; 5 * 5];
        heights[2 * 5 + 2] = 10.0;
        let mut f = field(5, 5, heights);
        f.rebuild([1.0, 0.0], 0.5).unwrap();
        let triangles = f.shadow_polygon_triangles(0.1);
        assert!(!triangles.is_empty());
        for triangle in triangles {
            for vertex in triangle.chunks_exact(3) {
                assert!(vertex[0] >= 0.0 && vertex[0] <= 4.0);
                assert!(vertex[2] >= 0.0 && vertex[2] <= 4.0);
                assert!(vertex[1].is_finite());
            }
        }
    }

    #[test]
    fn flat_field_has_no_self_shadow_ceiling() {
        let mut f = field(8, 5, vec![3.0; 40]);
        let ceiling = f.rebuild([1.0, 0.0], 0.5).unwrap();
        assert!(ceiling.iter().all(|h| (*h - 3.0).abs() < 1.0e-6));
    }

    #[test]
    fn upstream_obstacle_projects_a_shadow_downstream() {
        let mut heights = vec![0.0; 7 * 3];
        heights[1 * 7 + 5] = 10.0;
        let mut f = field(7, 3, heights);
        f.rebuild([1.0, 0.0], 0.5).unwrap();
        let drop = 0.5f32.tan();
        assert!((f.ceilings()[1 * 7 + 4] - (10.0 - drop)).abs() < 1.0e-5);
        assert!((f.ceilings()[1 * 7 + 3] - (10.0 - 2.0 * drop)).abs() < 1.0e-5);
        assert_eq!(f.ceilings()[1 * 7 + 5], 10.0);
    }

    #[test]
    fn negative_sun_direction_projects_shadow_toward_positive_x() {
        let mut heights = vec![0.0; 7 * 3];
        heights[1 * 7 + 1] = 10.0;
        let mut f = field(7, 3, heights);
        f.rebuild([-1.0, 0.0], 0.5).unwrap();
        assert_eq!(f.ceilings()[1 * 7 + 0], 0.0);
        assert_eq!(f.ceilings()[1 * 7 + 1], 10.0);
        assert!(f.ceilings()[1 * 7 + 2] > 9.0);
    }

    #[test]
    fn z_major_layout_projects_shadow_along_z_axis() {
        let mut heights = vec![0.0; 3 * 7];
        heights[5 * 3 + 1] = 10.0;
        let mut f = field(3, 7, heights);
        f.rebuild([0.0, 1.0], 0.5).unwrap();
        let drop = 0.5f32.tan();
        assert!((f.ceilings()[4 * 3 + 1] - (10.0 - drop)).abs() < 1.0e-5);
        assert!((f.ceilings()[3 * 3 + 1] - (10.0 - 2.0 * drop)).abs() < 1.0e-5);
    }

    #[test]
    fn diagonal_sweep_carries_upstream_height() {
        let mut heights = vec![0.0; 8 * 8];
        heights[4 * 8 + 6] = 12.0;
        let mut f = field(8, 8, heights);
        f.rebuild([1.0, 1.0], 0.35).unwrap();
        assert!(f.ceilings()[3 * 8 + 5] > 10.0);
    }

    #[test]
    fn rejects_invalid_inputs() {
        assert_eq!(
            SunField::new(0, 1, 1.0, [0.0, 0.0], vec![]).unwrap_err(),
            SunFieldError::ZeroDimensions
        );
        let mut f = field(2, 2, vec![0.0; 4]);
        assert_eq!(
            f.rebuild([0.0, 0.0], 0.5).unwrap_err(),
            SunFieldError::InvalidSunDirection
        );
        assert_eq!(
            f.rebuild([1.0, 0.0], FRAC_PI_2).unwrap_err(),
            SunFieldError::InvalidSunElevation
        );
    }

    #[test]
    fn world_sampling_respects_origin_and_bounds() {
        let mut f = SunField::new(2, 2, 2.0, [-2.0, 4.0], vec![1.0, 2.0, 3.0, 4.0]).unwrap();
        f.rebuild([1.0, 0.0], 0.3).unwrap();
        assert!(f.sample_ceiling(-2.0, 4.0).is_some());
        assert!(f.sample_ceiling(2.01, 4.0).is_none());
    }
    #[test]
    fn contour_crossings_are_interpolated_between_sample_vertices() {
        let mut f = field(3, 2, vec![0.0; 6]);
        f.ceiling = vec![0.0, 2.0, 2.0, 0.0, 2.0, 2.0];
        let segments = f.shadow_contour_segments(1.0);
        assert_eq!(segments.len(), 1);
        let segment = segments[0];
        // The contour crosses the left cell's top and bottom edges at x=0.5.
        assert!((segment[0] - 0.5).abs() < 1.0e-6 || (segment[2] - 0.5).abs() < 1.0e-6);
        assert!(segment.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn contour_segments_respect_world_origin_and_cell_size() {
        let mut f = SunField::new(2, 2, 2.0, [10.0, -4.0], vec![0.0; 4]).unwrap();
        f.ceiling = vec![2.0, 0.0, 2.0, 0.0];
        let segments = f.shadow_contour_segments(1.0);
        assert_eq!(segments.len(), 1);
        let s = segments[0];
        assert!((s[0] - 11.0).abs() < 1.0e-6);
        assert!((s[2] - 11.0).abs() < 1.0e-6);
        assert!((s[1] - (-4.0)).abs() < 1.0e-6 || (s[3] - (-4.0)).abs() < 1.0e-6);
        assert!((s[1] - s[3]).abs() > 1.0);
    }

    #[test]
    fn contour_extraction_does_not_mutate_shadow_field() {
        let mut f = field(4, 3, vec![0.0; 12]);
        f.ceiling[5] = 4.0;
        let before = f.ceilings().to_vec();
        let _ = f.shadow_contour_segments(0.5);
        assert_eq!(f.ceilings(), before.as_slice());
    }

    #[test]
    fn contour_extraction_rejects_non_finite_threshold() {
        let f = field(2, 2, vec![0.0; 4]);
        assert!(f.shadow_contour_segments(f32::NAN).is_empty());
    }

    #[test]
    fn saddle_cells_emit_two_separate_contour_segments() {
        let mut case_five = field(2, 2, vec![0.0; 4]);
        case_five.ceiling = vec![2.0, 0.0, 0.0, 2.0];
        assert_eq!(case_five.shadow_contour_segments(1.0).len(), 2);

        let mut case_ten = field(2, 2, vec![0.0; 4]);
        case_ten.ceiling = vec![0.0, 2.0, 2.0, 0.0];
        assert_eq!(case_ten.shadow_contour_segments(1.0).len(), 2);
    }

}
