//! Curve shapes: evaluation, arcs, splitting and baking to sampled centerlines.

use super::*;

const CURVE_ROUGH_SAMPLES: usize = 32;
const CURVE_SAMPLE_SPACING: f32 = 0.25;
const CURVE_MIN_SAMPLES: usize = 16;
const CURVE_MAX_SAMPLES: usize = 512;

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn circular_arc_parameters(pa: [f32; 2], pb: [f32; 2], sweep: f32) -> Option<([f32; 2], f32, f32)> {
    let chord = [pb[0] - pa[0], pb[1] - pa[1]];
    let chord_length = (chord[0] * chord[0] + chord[1] * chord[1]).sqrt();
    let half_sweep = sweep * 0.5;
    let sin_half = half_sweep.sin();
    let tan_half = half_sweep.tan();
    if chord_length <= 1e-6 || sin_half.abs() <= 1e-6 || tan_half.abs() <= 1e-6 {
        return None;
    }
    let center_offset = chord_length / (2.0 * tan_half);
    let center = [
        (pa[0] + pb[0]) * 0.5 - chord[1] / chord_length * center_offset,
        (pa[1] + pb[1]) * 0.5 + chord[0] / chord_length * center_offset,
    ];
    let radius = chord_length / (2.0 * sin_half.abs());
    let start_angle = (pa[1] - center[1]).atan2(pa[0] - center[0]);
    if center.iter().all(|value| value.is_finite()) && radius.is_finite() && start_angle.is_finite()
    {
        Some((center, radius, start_angle))
    } else {
        None
    }
}

pub(super) fn arc_sweep_through(pa: [f32; 2], pb: [f32; 2], through: [f32; 2]) -> Option<f32> {
    let determinant = 2.0
        * (pa[0] * (pb[1] - through[1])
            + pb[0] * (through[1] - pa[1])
            + through[0] * (pa[1] - pb[1]));
    if !determinant.is_finite() || determinant.abs() <= 1e-5 {
        return None;
    }
    let a_sq = pa[0] * pa[0] + pa[1] * pa[1];
    let b_sq = pb[0] * pb[0] + pb[1] * pb[1];
    let c_sq = through[0] * through[0] + through[1] * through[1];
    let center = [
        (a_sq * (pb[1] - through[1]) + b_sq * (through[1] - pa[1]) + c_sq * (pa[1] - pb[1]))
            / determinant,
        (a_sq * (through[0] - pb[0]) + b_sq * (pa[0] - through[0]) + c_sq * (pb[0] - pa[0]))
            / determinant,
    ];
    let angle = |point: [f32; 2]| (point[1] - center[1]).atan2(point[0] - center[0]);
    let start_angle = angle(pa);
    let end_angle = angle(pb);
    let through_angle = angle(through);
    let end_ccw = (end_angle - start_angle).rem_euclid(std::f32::consts::TAU);
    let through_ccw = (through_angle - start_angle).rem_euclid(std::f32::consts::TAU);
    let sweep = if through_ccw <= end_ccw {
        end_ccw
    } else {
        end_ccw - std::f32::consts::TAU
    };
    (sweep.is_finite() && sweep.abs() > 1e-4).then_some(sweep)
}

/// Evaluate every currently supported road geometry using one parameterization.
/// A missing curve is the straight-line special case.
pub(super) fn curve_position(pa: [f32; 2], pb: [f32; 2], curve: &Option<CurveType>, t: f32) -> [f32; 2] {
    let t = t.clamp(0.0, 1.0);
    let mt = 1.0 - t;
    match curve {
        None => lerp2(pa, pb, t),
        Some(CurveType::QuadraticBezier { ctrl }) => [
            mt * mt * pa[0] + 2.0 * mt * t * ctrl[0] + t * t * pb[0],
            mt * mt * pa[1] + 2.0 * mt * t * ctrl[1] + t * t * pb[1],
        ],
        Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => {
            let a = mt * mt * mt;
            let b = 3.0 * mt * mt * t;
            let c = 3.0 * mt * t * t;
            let d = t * t * t;
            [
                a * pa[0] + b * ctrl_a[0] + c * ctrl_b[0] + d * pb[0],
                a * pa[1] + b * ctrl_a[1] + c * ctrl_b[1] + d * pb[1],
            ]
        }
        Some(CurveType::CircularArc { sweep_angle }) => {
            if t <= 0.0 {
                return pa;
            }
            if t >= 1.0 {
                return pb;
            }
            if let Some((center, radius, start_angle)) =
                circular_arc_parameters(pa, pb, *sweep_angle)
            {
                let angle = start_angle + sweep_angle * t;
                [
                    center[0] + radius * angle.cos(),
                    center[1] + radius * angle.sin(),
                ]
            } else {
                lerp2(pa, pb, t)
            }
        }
    }
}

/// Analytic derivative with respect to the normalized curve parameter.
/// Points along the centreline a road between two points would take.
pub(super) fn path_points(
    from: [f32; 2],
    to: [f32; 2],
    curve: Option<&CurveType>,
    steps: usize,
) -> Vec<[f32; 2]> {
    let curve = curve.cloned();
    (0..=steps)
        .map(|i| curve_position(from, to, &curve, i as f32 / steps as f32))
        .collect()
}

pub(crate) fn path_length(from: [f32; 2], to: [f32; 2], curve: Option<&CurveType>) -> f32 {
    path_points(from, to, curve, 64)
        .windows(2)
        .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
        .sum()
}

pub(super) fn curve_derivative(pa: [f32; 2], pb: [f32; 2], curve: &Option<CurveType>, t: f32) -> [f32; 2] {
    let t = t.clamp(0.0, 1.0);
    let mt = 1.0 - t;
    match curve {
        None => [pb[0] - pa[0], pb[1] - pa[1]],
        Some(CurveType::QuadraticBezier { ctrl }) => [
            2.0 * (mt * (ctrl[0] - pa[0]) + t * (pb[0] - ctrl[0])),
            2.0 * (mt * (ctrl[1] - pa[1]) + t * (pb[1] - ctrl[1])),
        ],
        Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => [
            3.0 * (mt * mt * (ctrl_a[0] - pa[0])
                + 2.0 * mt * t * (ctrl_b[0] - ctrl_a[0])
                + t * t * (pb[0] - ctrl_b[0])),
            3.0 * (mt * mt * (ctrl_a[1] - pa[1])
                + 2.0 * mt * t * (ctrl_b[1] - ctrl_a[1])
                + t * t * (pb[1] - ctrl_b[1])),
        ],
        Some(CurveType::CircularArc { sweep_angle }) => {
            if let Some((_center, radius, start_angle)) =
                circular_arc_parameters(pa, pb, *sweep_angle)
            {
                let angle = start_angle + sweep_angle * t;
                let scale = radius * sweep_angle;
                [-angle.sin() * scale, angle.cos() * scale]
            } else {
                [pb[0] - pa[0], pb[1] - pa[1]]
            }
        }
    }
}

/// Split a curve at normalized parameter t using de Casteljau subdivision.
/// The two returned curves reproduce the original geometry on [0,t] and [t,1].
/// Rise between two roads at which they cross without joining.
pub const GRADE_SEPARATION_M: f32 = 4.5;
/// Height difference that still makes a smooth junction of two fixed roads.
pub(super) const JOIN_STEP_M: f32 = 0.3;

/// (second half, first half) of a segment cut at fraction `t`.
pub(super) fn split_heights(elevation: ElevationMode, t: f32) -> (ElevationMode, ElevationMode) {
    match elevation {
        ElevationMode::Follow => (elevation, elevation),
        ElevationMode::Fixed { a, b } => {
            let mid = a + (b - a) * t;
            (
                ElevationMode::Fixed { a: mid, b },
                ElevationMode::Fixed { a, b: mid },
            )
        }
    }
}

pub(super) fn split_curve(
    pa: [f32; 2],
    pb: [f32; 2],
    curve: &Option<CurveType>,
    t: f32,
) -> (Option<CurveType>, Option<CurveType>) {
    let t = t.clamp(0.0, 1.0);
    match curve {
        None => (None, None),
        Some(CurveType::QuadraticBezier { ctrl }) => {
            let q0 = lerp2(pa, *ctrl, t);
            let q1 = lerp2(*ctrl, pb, t);
            (
                Some(CurveType::QuadraticBezier { ctrl: q0 }),
                Some(CurveType::QuadraticBezier { ctrl: q1 }),
            )
        }
        Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => {
            let q0 = lerp2(pa, *ctrl_a, t);
            let q1 = lerp2(*ctrl_a, *ctrl_b, t);
            let q2 = lerp2(*ctrl_b, pb, t);
            let r0 = lerp2(q0, q1, t);
            let r1 = lerp2(q1, q2, t);
            (
                Some(CurveType::CubicBezier {
                    ctrl_a: q0,
                    ctrl_b: r0,
                }),
                Some(CurveType::CubicBezier {
                    ctrl_a: r1,
                    ctrl_b: q2,
                }),
            )
        }
        Some(CurveType::CircularArc { sweep_angle }) => (
            Some(CurveType::CircularArc {
                sweep_angle: sweep_angle * t,
            }),
            Some(CurveType::CircularArc {
                sweep_angle: sweep_angle * (1.0 - t),
            }),
        ),
    }
}

fn compute_curve_tangents(
    pa: [f32; 2],
    pb: [f32; 2],
    curve: &Option<CurveType>,
    sample_count: usize,
    samples: &[[f32; 2]],
) -> Vec<[f32; 2]> {
    samples
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let t = if sample_count > 0 {
                i as f32 / sample_count as f32
            } else {
                0.0
            };
            let derivative = curve_derivative(pa, pb, curve, t);
            let len = (derivative[0] * derivative[0] + derivative[1] * derivative[1]).sqrt();
            if len > 1e-6 {
                [derivative[0] / len, derivative[1] / len]
            } else if samples.len() > 1 {
                let (before, after) = if i == 0 {
                    (samples[0], samples[1])
                } else if i + 1 == samples.len() {
                    (samples[i - 1], samples[i])
                } else {
                    (samples[i - 1], samples[i + 1])
                };
                let dx = after[0] - before[0];
                let dy = after[1] - before[1];
                let fallback_len = (dx * dx + dy * dy).sqrt();
                if fallback_len > 1e-6 {
                    [dx / fallback_len, dy / fallback_len]
                } else {
                    [1.0, 0.0]
                }
            } else {
                [1.0, 0.0]
            }
        })
        .collect()
}

/// Bake all supported curve types through the shared evaluator. The rough pass
/// chooses a bounded sample count; distances and tangents are derived from the
/// exact same ordered sample set.
pub(super) fn bake_segment(
    pa: [f32; 2],
    pb: [f32; 2],
    curve: &Option<CurveType>,
) -> (Vec<[f32; 2]>, Vec<f32>, Vec<[f32; 2]>, f32) {
    let mut rough_len = 0.0;
    let mut previous = pa;
    for i in 1..=CURVE_ROUGH_SAMPLES {
        let t = i as f32 / CURVE_ROUGH_SAMPLES as f32;
        let point = curve_position(pa, pb, curve, t);
        let dx = point[0] - previous[0];
        let dy = point[1] - previous[1];
        rough_len += (dx * dx + dy * dy).sqrt();
        previous = point;
    }

    let samples: Vec<[f32; 2]> = if curve.is_none() {
        // Preserve the existing two-point representation for straight roads.
        vec![pa, pb]
    } else {
        let sample_count = ((rough_len / CURVE_SAMPLE_SPACING).ceil() as usize)
            .clamp(CURVE_MIN_SAMPLES, CURVE_MAX_SAMPLES);
        (0..=sample_count)
            .map(|i| curve_position(pa, pb, curve, i as f32 / sample_count as f32))
            .collect()
    };
    let sample_count = samples.len().saturating_sub(1);

    let mut sample_dist = Vec::with_capacity(samples.len());
    sample_dist.push(0.0);
    for pair in samples.windows(2) {
        let dx = pair[1][0] - pair[0][0];
        let dy = pair[1][1] - pair[0][1];
        let next = sample_dist.last().copied().unwrap_or(0.0) + (dx * dx + dy * dy).sqrt();
        sample_dist.push(next);
    }
    let length = sample_dist.last().copied().unwrap_or(0.0);
    let sample_tangents = compute_curve_tangents(pa, pb, curve, sample_count, &samples);
    (samples, sample_dist, sample_tangents, length)
}

pub fn arclength_to_param(sample_dist: &[f32], d: f32) -> f32 {
    if sample_dist.len() < 2 {
        return 0.0;
    }
    let total = *sample_dist.last().unwrap_or(&0.0);
    if total <= 0.0 {
        return 0.0;
    }
    let d = d.clamp(0.0, total);
    let i = sample_dist.partition_point(|&sd| sd <= d);
    if i == 0 {
        return 0.0;
    }
    if i >= sample_dist.len() {
        return 1.0;
    }
    let d0 = sample_dist[i - 1];
    let d1 = sample_dist[i];
    let frac = if (d1 - d0).abs() > 1e-6 {
        (d - d0) / (d1 - d0)
    } else {
        0.0
    };
    let n = (sample_dist.len() - 1) as f32;
    ((i - 1) as f32 + frac) / n
}
