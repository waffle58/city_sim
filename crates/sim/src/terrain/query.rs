//! Extents, heights, slopes, contours and raycasts.

use super::*;

fn ray_triangle(
    origin: [f32; 3],
    direction: [f32; 3],
    a: [f32; 3],
    b: [f32; 3],
    c: [f32; 3],
) -> Option<f32> {
    let sub = |u: [f32; 3], v: [f32; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
    let cross = |u: [f32; 3], v: [f32; 3]| {
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    let dot = |u: [f32; 3], v: [f32; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let edge1 = sub(b, a);
    let edge2 = sub(c, a);
    let p = cross(direction, edge2);
    let det = dot(edge1, p);
    if det.abs() < 1.0e-8 {
        return None;
    }
    let inv_det = 1.0 / det;
    let offset = sub(origin, a);
    let u = dot(offset, p) * inv_det;
    if u < -1.0e-5 || u > 1.0 + 1.0e-5 {
        return None;
    }
    let q = cross(offset, edge1);
    let v = dot(direction, q) * inv_det;
    if v < -1.0e-5 || u + v > 1.0 + 1.0e-5 {
        return None;
    }
    let distance = dot(edge2, q) * inv_det;
    (distance >= 0.0 && distance.is_finite()).then_some(distance)
}

impl Terrain {
    /// Like `extent`, for everything drawn around the playable square too.
    pub fn world_extent(&self) -> [f32; 4] {
        match self.map() {
            Some(map) => map.extent(),
            // A flat world has no map, so it is given the same size.
            None => {
                let half = crate::mapimport::WORLD_SIZE_M * 0.5;
                [-half, -half, half, half]
            }
        }
    }

    /// Ground height anywhere in the drawn world.
    pub fn height_at_world(&self, x: f32, z: f32) -> f32 {
        let [x0, z0, x1, z1] = self.extent();
        match &self.ground {
            Some(ground) if x < x0 || x > x1 || z < z0 || z > z1 => ground.sample(x, z),
            _ => self.height_at_mesh_surface(x, z),
        }
    }

    /// [min_x, min_z, max_x, max_z] of the terrain in world metres.
    pub fn extent(&self) -> [f32; 4] {
        [
            self.origin[0],
            self.origin[1],
            self.origin[0] + (self.cols - 1) as f32 * self.cell_size,
            self.origin[1] + (self.rows - 1) as f32 * self.cell_size,
        ]
    }

    /// Height at a vertex in raw units. Out-of-range coordinates clamp to the edge.
    pub fn raw_at(&self, x: i32, y: i32) -> f32 {
        let x = x.clamp(0, self.cols as i32 - 1) as u32;
        let y = y.clamp(0, self.rows as i32 - 1) as u32;
        self.vertex(x, y).0
    }

    /// Height at a vertex with road grading ignored.
    pub fn natural_raw_at(&self, x: i32, y: i32) -> f32 {
        let x = x.clamp(0, self.cols as i32 - 1) as u32;
        let y = y.clamp(0, self.rows as i32 - 1) as u32;
        self.vertex(x, y).1
    }

    /// Bilinear natural ground height in metres; road design samples this so
    /// grading the terrain never feeds back into the road profile.
    pub fn natural_height_at(&self, wx: f32, wz: f32) -> f32 {
        let fx = ((wx - self.origin[0]) / self.cell_size).clamp(0.0, (self.cols - 1) as f32);
        let fz = ((wz - self.origin[1]) / self.cell_size).clamp(0.0, (self.rows - 1) as f32);
        let (x, z) = (fx.floor() as i32, fz.floor() as i32);
        let (tx, tz) = (fx - x as f32, fz - z as f32);
        let h = |x, z| self.natural_raw_at(x, z);
        let near = h(x, z) + (h(x + 1, z) - h(x, z)) * tx;
        let far = h(x, z + 1) + (h(x + 1, z + 1) - h(x, z + 1)) * tx;
        (near + (far - near) * tz) * HEIGHT_UNIT
    }

    /// Return marching-squares contour segments in world coordinates, for at
    /// most 1024×1024 cells around `center`. The level count is bounded so
    /// debug overlays remain usable on tall maps.
    pub fn contour_segments(
        &self,
        spacing_m: f32,
        max_levels: usize,
        center: [f32; 2],
    ) -> Vec<[f32; 3]> {
        const WINDOW: u32 = 1024;
        if self.cols < 2
            || self.rows < 2
            || !spacing_m.is_finite()
            || spacing_m <= 0.0
            || max_levels == 0
        {
            return Vec::new();
        }
        let window = |world: f32, origin: f32, vertices: u32| {
            let cells = vertices - 1;
            let middle = ((world - origin) / self.cell_size).clamp(0.0, cells as f32) as u32;
            let first = middle
                .saturating_sub(WINDOW / 2)
                .min(cells.saturating_sub(WINDOW));
            first..(first + WINDOW).min(cells)
        };
        let xs = window(center[0], self.origin[0], self.cols);
        let ys = window(center[1], self.origin[1], self.rows);
        let width = xs.len() + 1;
        let heights: Vec<f32> = match self.lattice_origin() {
            Some(origin) => {
                let window = Window {
                    level: 0,
                    x: origin[0] + xs.start as i32,
                    z: origin[1] + ys.start as i32,
                    cols: width,
                    rows: ys.len() + 1,
                };
                let mut heights = vec![0.0; window.len()];
                self.fill_heights(&window, &mut heights);
                heights
            }
            None => (ys.start..=ys.end)
                .flat_map(|y| (xs.start..=xs.end).map(move |x| (x, y)))
                .map(|(x, y)| self.vertex(x, y).0 * HEIGHT_UNIT)
                .collect(),
        };
        let min_height = heights.iter().copied().fold(f32::INFINITY, f32::min);
        let max_height = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if max_height - min_height < spacing_m {
            return Vec::new();
        }
        let spacing = spacing_m.max((max_height - min_height) / max_levels as f32);
        let mut lines = Vec::new();
        for y in ys.clone() {
            for x in xs.clone() {
                let wx = self.origin[0] + x as f32 * self.cell_size;
                let wz = self.origin[1] + y as f32 * self.cell_size;
                let at = (y - ys.start) as usize * width + (x - xs.start) as usize;
                let corners = [
                    [wx, wz, heights[at]],
                    [wx + self.cell_size, wz, heights[at + 1]],
                    [
                        wx + self.cell_size,
                        wz + self.cell_size,
                        heights[at + width + 1],
                    ],
                    [wx, wz + self.cell_size, heights[at + width]],
                ];
                let cell_min = corners
                    .iter()
                    .map(|corner| corner[2])
                    .fold(f32::INFINITY, f32::min);
                let cell_max = corners
                    .iter()
                    .map(|corner| corner[2])
                    .fold(f32::NEG_INFINITY, f32::max);
                if cell_max - cell_min < 1e-5 {
                    continue;
                }
                let first_level = (cell_min / spacing).ceil() as i32;
                let last_level = (cell_max / spacing).floor() as i32;
                for level_index in first_level..=last_level {
                    let level = level_index as f32 * spacing;
                    let mut crossings = Vec::with_capacity(4);
                    for edge in 0..4 {
                        let a = corners[edge];
                        let b = corners[(edge + 1) % 4];
                        if (a[2] < level && b[2] >= level) || (a[2] >= level && b[2] < level) {
                            let t = (level - a[2]) / (b[2] - a[2]);
                            crossings.push([
                                a[0] + (b[0] - a[0]) * t,
                                level + 0.02,
                                a[1] + (b[1] - a[1]) * t,
                            ]);
                        }
                    }
                    for pair in crossings.chunks_exact(2) {
                        lines.push(pair[0]);
                        lines.push(pair[1]);
                    }
                }
            }
        }
        lines
    }

    /// Bilinear-interpolated world height in metres at a world position in metres.
    pub fn height_at(&self, wx: f32, wy: f32) -> f32 {
        let fx = ((wx - self.origin[0]) / self.cell_size).clamp(0.0, (self.cols - 1) as f32);
        let fy = ((wy - self.origin[1]) / self.cell_size).clamp(0.0, (self.rows - 1) as f32);
        let x0 = fx.floor() as i32;
        let y0 = fy.floor() as i32;
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let h00 = self.raw_at(x0, y0);
        let h10 = self.raw_at(x0 + 1, y0);
        let h01 = self.raw_at(x0, y0 + 1);
        let h11 = self.raw_at(x0 + 1, y0 + 1);
        let top = h00 + (h10 - h00) * tx;
        let bottom = h01 + (h11 - h01) * tx;
        (top + (bottom - top) * ty) * HEIGHT_UNIT
    }

    /// Height on the triangles between grid vertices, as rendered at full detail.
    ///
    /// Each terrain cell is triangulated as [a,b,c] and [b,d,c], where
    /// a=(0,0), b=(1,0), c=(0,1), d=(1,1). This deliberately differs from
    /// `height_at`, which returns a bilinear patch and is retained for callers
    /// that need smooth bilinear interpolation rather than rendered-mesh height.
    pub fn height_at_mesh_surface(&self, wx: f32, wz: f32) -> f32 {
        if self.cols < 2 || self.rows < 2 {
            return 0.0;
        }
        let fx = ((wx - self.origin[0]) / self.cell_size).clamp(0.0, (self.cols - 1) as f32);
        let fz = ((wz - self.origin[1]) / self.cell_size).clamp(0.0, (self.rows - 1) as f32);
        let x0 = (fx.floor() as i32).min(self.cols as i32 - 2);
        let z0 = (fz.floor() as i32).min(self.rows as i32 - 2);
        let tx = fx - x0 as f32;
        let tz = fz - z0 as f32;
        let a = self.raw_at(x0, z0) * HEIGHT_UNIT;
        let b = self.raw_at(x0 + 1, z0) * HEIGHT_UNIT;
        let c = self.raw_at(x0, z0 + 1) * HEIGHT_UNIT;
        let d = self.raw_at(x0 + 1, z0 + 1) * HEIGHT_UNIT;

        if tx + tz <= 1.0 {
            a + tx * (b - a) + tz * (c - a)
        } else {
            (1.0 - tz) * b + (tx + tz - 1.0) * d + (1.0 - tx) * c
        }
    }

    pub fn slope_degrees_at(&self, wx: f32, wz: f32) -> Option<f32> {
        if !wx.is_finite() || !wz.is_finite() || self.cell_size <= 0.0 {
            return None;
        }
        let dh_dx = (self.height_at_mesh_surface(wx + self.cell_size, wz)
            - self.height_at_mesh_surface(wx - self.cell_size, wz))
            / (2.0 * self.cell_size);
        let dh_dz = (self.height_at_mesh_surface(wx, wz + self.cell_size)
            - self.height_at_mesh_surface(wx, wz - self.cell_size))
            / (2.0 * self.cell_size);
        Some(dh_dx.hypot(dh_dz).atan().to_degrees())
    }

    /// Cast a ray against the triangles between grid vertices.
    ///
    /// The direction is normalized internally, so `max_distance` is measured
    /// in metres. The returned point uses [x, height, z] Godot world coordinates.
    pub fn raycast_surface(
        &self,
        origin: [f32; 3],
        direction: [f32; 3],
        max_distance: f32,
    ) -> Option<[f32; 3]> {
        if self.cols < 2
            || self.rows < 2
            || !self.cell_size.is_finite()
            || self.cell_size <= 0.0
            || !max_distance.is_finite()
            || max_distance < 0.0
            || origin.iter().any(|v| !v.is_finite())
            || direction.iter().any(|v| !v.is_finite())
        {
            return None;
        }

        let dir_len = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt();
        if dir_len < 1.0e-8 {
            return None;
        }
        let dir = [
            direction[0] / dir_len,
            direction[1] / dir_len,
            direction[2] / dir_len,
        ];

        let bounds = self.extent();
        let mut t_enter = 0.0f32;
        let mut t_exit = max_distance;
        for (o, d, min, max) in [
            (origin[0], dir[0], bounds[0], bounds[2]),
            (origin[2], dir[2], bounds[1], bounds[3]),
        ] {
            if d.abs() < 1.0e-8 {
                if o < min || o > max {
                    return None;
                }
            } else {
                let a = (min - o) / d;
                let b = (max - o) / d;
                t_enter = t_enter.max(a.min(b));
                t_exit = t_exit.min(a.max(b));
                if t_enter > t_exit {
                    return None;
                }
            }
        }
        if t_exit < 0.0 || t_enter > max_distance {
            return None;
        }
        t_enter = t_enter.max(0.0);
        // Skip the empty air of long rays instead of walking it cell by cell;
        // the step stays safe for slopes well beyond anything buildable.
        loop {
            let at = |axis: usize| origin[axis] + dir[axis] * t_enter;
            let clearance = at(1) - self.height_at(at(0), at(2));
            if clearance < 40.0 || t_enter >= t_exit {
                break;
            }
            t_enter = (t_enter + clearance * 0.3).min(t_exit);
        }

        // Start just inside the first cell to make boundary traversal
        // unambiguous for rays travelling in the negative grid direction.
        let start_t = (t_enter + 1.0e-5).min(t_exit);
        let start_x = origin[0] + dir[0] * start_t;
        let start_z = origin[2] + dir[2] * start_t;
        let cells_x = self.cols - 1;
        let cells_y = self.rows - 1;
        let grid_x = (start_x - self.origin[0]) / self.cell_size;
        let grid_y = (start_z - self.origin[1]) / self.cell_size;
        let mut cell_x = (grid_x.floor() as i32).clamp(0, cells_x as i32 - 1);
        let mut cell_y = (grid_y.floor() as i32).clamp(0, cells_y as i32 - 1);

        let step_x = if dir[0] > 1.0e-8 {
            1
        } else if dir[0] < -1.0e-8 {
            -1
        } else {
            0
        };
        let step_y = if dir[2] > 1.0e-8 {
            1
        } else if dir[2] < -1.0e-8 {
            -1
        } else {
            0
        };
        let delta_x = if step_x == 0 {
            f32::INFINITY
        } else {
            self.cell_size / dir[0].abs()
        };
        let delta_y = if step_y == 0 {
            f32::INFINITY
        } else {
            self.cell_size / dir[2].abs()
        };
        let next_x = if step_x > 0 {
            self.origin[0] + (cell_x + 1) as f32 * self.cell_size
        } else {
            self.origin[0] + cell_x as f32 * self.cell_size
        };
        let next_z = if step_y > 0 {
            self.origin[1] + (cell_y + 1) as f32 * self.cell_size
        } else {
            self.origin[1] + cell_y as f32 * self.cell_size
        };
        let mut max_x = if step_x == 0 {
            f32::INFINITY
        } else {
            (next_x - origin[0]) / dir[0]
        };
        let mut max_y = if step_y == 0 {
            f32::INFINITY
        } else {
            (next_z - origin[2]) / dir[2]
        };
        let mut cell_t = t_enter;

        loop {
            if cell_x < 0
                || cell_y < 0
                || cell_x >= cells_x as i32
                || cell_y >= cells_y as i32
                || cell_t > t_exit + 1.0e-4
            {
                break;
            }

            let cell_end = max_x.min(max_y).min(t_exit);
            let x = cell_x as u32;
            let y = cell_y as u32;
            let vertex = |vx: u32, vy: u32| -> [f32; 3] {
                [
                    self.origin[0] + vx as f32 * self.cell_size,
                    self.raw_at(vx as i32, vy as i32) * HEIGHT_UNIT,
                    self.origin[1] + vy as f32 * self.cell_size,
                ]
            };
            let a = vertex(x, y);
            let b = vertex(x + 1, y);
            let c = vertex(x, y + 1);
            let d = vertex(x + 1, y + 1);

            let mut nearest: Option<f32> = None;
            for tri in [[a, c, b], [b, c, d]] {
                if let Some(distance) = ray_triangle(origin, dir, tri[0], tri[1], tri[2]) {
                    if distance + 1.0e-4 >= cell_t
                        && distance <= cell_end + 1.0e-4
                        && distance <= max_distance
                        && nearest.map_or(true, |old| distance < old)
                    {
                        nearest = Some(distance);
                    }
                }
            }
            if let Some(distance) = nearest {
                return Some([
                    origin[0] + dir[0] * distance,
                    origin[1] + dir[1] * distance,
                    origin[2] + dir[2] * distance,
                ]);
            }

            if max_x < max_y {
                cell_x += step_x;
                cell_t = max_x;
                max_x += delta_x;
            } else if max_y < max_x {
                cell_y += step_y;
                cell_t = max_y;
                max_y += delta_y;
            } else {
                cell_x += step_x;
                cell_y += step_y;
                cell_t = max_x;
                max_x += delta_x;
                max_y += delta_y;
            }
            if step_x == 0 && step_y == 0 {
                break;
            }
        }
        None
    }
}
