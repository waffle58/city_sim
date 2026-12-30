//! Finding the open sea in shaded heightmaps whose ocean is not their lowest
//! ground, such as stitched bathymetry that brightens offshore.

/// Water that is smooth, reaches the image edge and is too wide to have leaked
/// through a narrow gap. Empty when the image has no such area.
pub(crate) fn detect(data: &[f32], width: usize, height: usize) -> Vec<bool> {
    let (low, high) = data
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    // Just over one step of an 8-bit image.
    let tolerance = (high - low) * 0.0045;
    let smooth: Vec<bool> = {
        let lows = neighbourhood(data, width, height, f32::min);
        let highs = neighbourhood(data, width, height, f32::max);
        lows.iter()
            .zip(&highs)
            .map(|(a, b)| b - a <= tolerance)
            .collect()
    };
    let gap = (width.max(height) / 650).clamp(1, 8);
    let core = erode(&smooth, width, height, gap);

    let mut seen = vec![false; data.len()];
    let mut areas: Vec<Vec<usize>> = Vec::new();
    let edge = (0..width)
        .flat_map(|x| [x, (height - 1) * width + x])
        .chain((0..height).flat_map(|y| [y * width, y * width + width - 1]));
    for start in edge {
        if core[start] && !seen[start] {
            areas.push(component(start, width, height, &mut seen, |i| core[i]));
        }
    }
    let largest = areas.iter().map(Vec::len).max().unwrap_or(0);
    let mut sea = vec![false; data.len()];
    if largest * 50 < data.len() {
        return sea;
    }
    let mut frontier = Vec::new();
    for area in areas.into_iter().filter(|a| a.len() * 5 >= largest) {
        area.iter().for_each(|&i| sea[i] = true);
        frontier.extend(area);
    }
    // Win back the shoreline the erosion removed.
    for _ in 0..gap + 2 {
        let mut next = Vec::new();
        for &i in &frontier {
            for n in neighbours(i, width, height).into_iter().flatten() {
                if smooth[n] && !sea[n] {
                    sea[n] = true;
                    next.push(n);
                }
            }
        }
        frontier = next;
    }
    fill_specks(data, width, height, &mut sea);
    sea
}

/// Pixels that differ from their surroundings by at least `shades` steps of an
/// 8-bit image: coastlines, terrain detail and the seams of stitched tiles.
fn rough(data: &[f32], width: usize, height: usize, shades: f32) -> Vec<bool> {
    let limit = 9.0 * shades * shade_step(data);
    neighbourhood(data, width, height, |a, b| a + b)
        .iter()
        .zip(data)
        .map(|(&sum, &v)| (sum - 9.0 * v).abs() >= limit)
        .collect()
}

fn shade_step(data: &[f32]) -> f32 {
    let (low, high) = data
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    (high - low) / 255.0
}

/// Set every pixel within a square of `radius` around a set one.
fn dilate(mask: &[bool], width: usize, height: usize, radius: usize) -> Vec<bool> {
    let inverse: Vec<bool> = mask.iter().map(|&v| !v).collect();
    let mut out = erode(&inverse, width, height, radius);
    out.iter_mut().for_each(|v| *v = !*v);
    out
}

/// Spread the set pixels through `open` ones for up to `steps`.
fn creep(mask: &mut [bool], width: usize, height: usize, open: &[bool], steps: usize) {
    let mut frontier: Vec<usize> = (0..mask.len()).filter(|&i| mask[i]).collect();
    for _ in 0..steps {
        let mut next = Vec::new();
        for &i in &frontier {
            for n in neighbours(i, width, height).into_iter().flatten() {
                if open[n] && !mask[n] {
                    mask[n] = true;
                    next.push(n);
                }
            }
        }
        frontier = next;
    }
}

/// Where detailed land has been stitched over coarse seabed, the seabed's smooth
/// bright blobs would stand above the water as curved shelves, and flat water
/// inside the stitched tiles as blocky ones. `shore` is the shade where land
/// starts, `original` the image before `seams`, the stitching lines, were filled.
pub(crate) fn flood_apron(
    data: &[f32],
    width: usize,
    height: usize,
    shore: f32,
    original: &[f32],
    seams: &[usize],
    sea: &mut [bool],
) {
    let step = shade_step(data);
    let radius = (width.max(height) / 700).clamp(1, 8);
    // Any change in shade, and only the sharp ones.
    let edges = rough(original, width, height, 1.2);
    let cliffs = rough(original, width, height, 2.5);

    // The seabed outside the tiles: smooth, low and walled in by their edge.
    let low: Vec<bool> = data.iter().map(|&v| v <= shore + 60.0 * step).collect();
    let allowed: Vec<bool> = low.iter().zip(&edges).map(|(&l, &e)| l && !e).collect();
    // Eroding closes pinholes in the edge that would let the flood inland.
    let core = erode(&allowed, width, height, radius);
    let land: Vec<bool> = sea.iter().map(|&s| !s).collect();
    let reach = (radius * 20) as u16;
    let distance = distance_from_land(&land, width, height, reach + 1);
    let mut seen = vec![false; data.len()];
    let mut pockets = Vec::new();
    for start in 0..data.len() {
        if seen[start] || !core[start] || !land[start] {
            continue;
        }
        let area = component(start, width, height, &mut seen, |i| core[i] && land[i]);
        // A pocket reaching far from the water has leaked into flat land.
        let near = area.iter().all(|&i| distance[i] <= reach);
        if near && area.iter().any(|&i| distance[i] == 1) {
            pockets.extend(area);
        }
    }
    pockets.iter().for_each(|&i| sea[i] = true);
    // Creep a short way into the pockets that were too open to take whole.
    creep(sea, width, height, &core, radius * 8);
    // Win back what the erosion removed, then the edge itself.
    let near = dilate(sea, width, height, radius);
    for i in 0..data.len() {
        sea[i] |= near[i] && allowed[i];
    }
    let near = dilate(sea, width, height, 3.min(radius));
    for i in 0..data.len() {
        sea[i] |= near[i] && edges[i] && low[i];
    }

    // The flat water just inside the tiles, up to where the real coast rises.
    let flat: Vec<bool> = data.iter().map(|&v| v <= shore + 22.0 * step).collect();
    let mut stitched = vec![false; data.len()];
    seams.iter().for_each(|&i| stitched[i] = true);
    let beside = dilate(&stitched, width, height, 3.min(radius));
    let near = dilate(sea, width, height, radius + 3);
    let open: Vec<bool> = flat.iter().zip(&cliffs).map(|(&f, &c)| f && !c).collect();
    let mut strip: Vec<bool> = (0..data.len())
        .map(|i| beside[i] && near[i] && open[i])
        .collect();
    creep(&mut strip, width, height, &open, radius * 8);
    for i in 0..data.len() {
        sea[i] |= strip[i];
    }
    let near = dilate(sea, width, height, 3.min(radius));
    for i in 0..data.len() {
        sea[i] |= near[i] && flat[i];
    }
}

/// Noise inside the sea would otherwise stand up as tiny pillars.
fn fill_specks(data: &[f32], width: usize, height: usize, sea: &mut [bool]) {
    let deepest = data
        .iter()
        .zip(sea.iter())
        .filter(|(_, &s)| s)
        .fold(f32::NEG_INFINITY, |a, (&v, _)| a.max(v));
    let speck = (data.len() / 100_000).max(4);
    let mut seen = sea.to_vec();
    for start in 0..data.len() {
        if seen[start] {
            continue;
        }
        let area = component(start, width, height, &mut seen, |i| !sea[i]);
        if area.len() <= speck && area.iter().all(|&i| data[i] <= deepest) {
            area.iter().for_each(|&i| sea[i] = true);
        }
    }
}

/// The shade where land starts: low among the pixels touching the sea.
pub(crate) fn shore_level(data: &[f32], width: usize, height: usize, sea: &[bool]) -> Option<f32> {
    let mut shore: Vec<f32> = (0..data.len())
        .filter(|&i| {
            !sea[i]
                && neighbours(i, width, height)
                    .into_iter()
                    .flatten()
                    .any(|n| sea[n])
        })
        .map(|i| data[i])
        .collect();
    if shore.is_empty() {
        return None;
    }
    let tenth = shore.len() / 10;
    Some(*shore.select_nth_unstable_by(tenth, f32::total_cmp).1)
}

/// Steps from the nearest land for every sea pixel, up to `limit`.
pub(crate) fn distance_from_land(
    sea: &[bool],
    width: usize,
    height: usize,
    limit: u16,
) -> Vec<u16> {
    let mut distance: Vec<u16> = sea.iter().map(|&s| if s { limit } else { 0 }).collect();
    let mut frontier: Vec<usize> = (0..sea.len())
        .filter(|&i| {
            !sea[i]
                && neighbours(i, width, height)
                    .into_iter()
                    .flatten()
                    .any(|n| sea[n])
        })
        .collect();
    for step in 1..limit {
        let mut next = Vec::new();
        for &i in &frontier {
            for n in neighbours(i, width, height).into_iter().flatten() {
                if distance[n] > step {
                    distance[n] = step;
                    next.push(n);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    distance
}

pub(crate) fn neighbours(i: usize, width: usize, height: usize) -> [Option<usize>; 4] {
    let (x, y) = (i % width, i / width);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < width).then(|| i + 1),
        (y > 0).then(|| i - width),
        (y + 1 < height).then(|| i + width),
    ]
}

pub(crate) fn component(
    start: usize,
    width: usize,
    height: usize,
    seen: &mut [bool],
    member: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let mut area = vec![start];
    seen[start] = true;
    let mut next = 0;
    while next < area.len() {
        for n in neighbours(area[next], width, height).into_iter().flatten() {
            if !seen[n] && member(n) {
                seen[n] = true;
                area.push(n);
            }
        }
        next += 1;
    }
    area
}

/// Combine each pixel with its eight neighbours.
pub(crate) fn neighbourhood(
    data: &[f32],
    width: usize,
    height: usize,
    pick: fn(f32, f32) -> f32,
) -> Vec<f32> {
    let mut across = data.to_vec();
    for y in 0..height {
        for x in 0..width {
            let i = y * width + x;
            across[i] = pick(
                pick(data[i], data[i - usize::from(x > 0)]),
                data[i + usize::from(x + 1 < width)],
            );
        }
    }
    let mut out = across.clone();
    for y in 0..height {
        for x in 0..width {
            let i = y * width + x;
            let up = if y > 0 { i - width } else { i };
            let down = if y + 1 < height { i + width } else { i };
            out[i] = pick(pick(across[i], across[up]), across[down]);
        }
    }
    out
}

/// Keep pixels whose whole square of the given radius is set.
fn erode(mask: &[bool], width: usize, height: usize, radius: usize) -> Vec<bool> {
    // One pass along lines of `length` pixels spaced `stride` apart.
    let pass = |input: &[bool], lines: usize, length: usize, origin: usize, stride: usize| {
        let mut out = vec![false; input.len()];
        let mut unset = vec![0u32; length + 1];
        for line in 0..lines {
            let at = |k: usize| line * origin + k * stride;
            for k in 0..length {
                unset[k + 1] = unset[k] + u32::from(!input[at(k)]);
            }
            for k in 0..length {
                let from = k.saturating_sub(radius);
                let to = (k + radius + 1).min(length);
                out[at(k)] = unset[to] == unset[from];
            }
        }
        out
    };
    let across = pass(mask, height, width, width, 1);
    pass(&across, width, height, 1, width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_seabed_outside_a_rough_edge_joins_the_sea() {
        let (width, height) = (200, 100);
        let shade = |v: usize| v as f32 / 255.0;
        // Sea, a smooth seabed rise, then detailed land behind a sharp edge.
        // Past a ridge, low flat ground stretches far inland.
        let mut data: Vec<f32> = (0..width * height)
            .map(|i| match (i % width, i / width) {
                (x, _) if x < 60 => shade(20),
                (x, y) if x < 80 && y < 70 => shade(20 + (x - 59)),
                (x, y) if y < 74 => shade(28 + (x + y) % 2 * 6),
                (x, _) => shade(20 + (x - 59).min(8)),
            })
            .collect();
        // Thresholds are in steps of the image's whole range.
        data[0] = shade(0);
        data[width - 1] = shade(255);
        let mut sea: Vec<bool> = (0..width * height).map(|i| i % width < 60).collect();
        let original = data.clone();
        flood_apron(&data, width, height, shade(20), &original, &[], &mut sea);
        assert!(
            sea[30 * width + 70] && sea[30 * width + 78],
            "shelf left dry"
        );
        assert!(!sea[30 * width + 90], "flooded the land");
        assert!(!sea[90 * width + 180], "ran inland over flat ground");
    }

    #[test]
    fn open_sea_floods_but_enclosed_and_narrowly_joined_flats_do_not() {
        let (width, height) = (120, 80);
        // Rough land, with a smooth sea that is brighter than the shore.
        let mut data: Vec<f32> = (0..width * height)
            .map(|i| 0.3 + ((i % width + i / width) % 2) as f32 * 0.1)
            .collect();
        for y in 0..height {
            for x in 0..50 {
                data[y * width + x] = 0.5;
            }
        }
        // A flat inland valley, joined to the sea by a three-pixel channel.
        for y in 20..60 {
            for x in 70..110 {
                data[y * width + x] = 0.5;
            }
        }
        for y in 38..41 {
            for x in 50..70 {
                data[y * width + x] = 0.5;
            }
        }
        let sea = detect(&data, width, height);
        assert!(sea[40 * width + 10] && sea[5 * width + 45]);
        assert!(!sea[40 * width + 90], "leaked through the channel");
        assert!(!sea[5 * width + 90]);
    }
}
