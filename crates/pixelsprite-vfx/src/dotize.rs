use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[inline]
fn srgb_to_linear(c: f32) -> f32 {
    let v = c / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f32) -> u8 {
    let clamped = c.clamp(0.0, 1.0);
    let s = if clamped <= 0.003_130_8 {
        clamped * 12.92
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

pub fn rgb_to_oklab(r: u8, g: u8, b: u8) -> [f32; 3] {
    let r = srgb_to_linear(r as f32);
    let g = srgb_to_linear(g as f32);
    let b = srgb_to_linear(b as f32);
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_993 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

pub fn oklab_to_rgb(lab: [f32; 3]) -> [u8; 3] {
    let (big_l, a, b) = (lab[0], lab[1], lab[2]);
    let l = (big_l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (big_l - 0.105_561_35 * a - 0.063_854_17 * b).powi(3);
    let s = (big_l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_93 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s;
    let bl = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
    [linear_to_srgb(r), linear_to_srgb(g), linear_to_srgb(bl)]
}

#[inline]
fn lab_dist_sq(p: [f32; 3], q: [f32; 3]) -> f32 {
    let dl = p[0] - q[0];
    let da = p[1] - q[1];
    let db = p[2] - q[2];
    dl * dl + da * da + db * db
}

/// Downsample an `S×S` supersampled premultiplied RGBA cell into Oklab dots.
/// Purely additive light can have alpha 0, so coverage uses max(r, g, b, a).
pub fn sample_cell(px: &[u8], cell: usize, ss: usize, cut: f32) -> Vec<Option<[f32; 3]>> {
    let side = cell * ss;
    let n = (ss * ss) as f32;
    let mut out = vec![None; cell * cell];
    let mut rs = Vec::with_capacity(ss * ss);
    let mut gs = Vec::with_capacity(ss * ss);
    let mut bs = Vec::with_capacity(ss * ss);

    for y in 0..cell {
        for x in 0..cell {
            let mut cov = 0f32;
            rs.clear();
            gs.clear();
            bs.clear();

            for j in 0..ss {
                let sy = y * ss + j;
                for i in 0..ss {
                    let sx = x * ss + i;
                    let idx = (sy * side + sx) * 4;
                    let r = px[idx];
                    let g = px[idx + 1];
                    let b = px[idx + 2];
                    let a = px[idx + 3];
                    let m = r.max(g).max(b).max(a);
                    cov += m as f32;
                    if m > 90 {
                        let k = 255.0 / m as f32;
                        rs.push((r as f32 * k).clamp(0.0, 255.0));
                        gs.push((g as f32 * k).clamp(0.0, 255.0));
                        bs.push((b as f32 * k).clamp(0.0, 255.0));
                    }
                }
            }

            if cov / 255.0 / n < cut || rs.is_empty() {
                continue;
            }

            let mid_idx = rs.len() / 2;
            let mut r_sort = rs.clone();
            let mut g_sort = gs.clone();
            let mut b_sort = bs.clone();
            r_sort.sort_by(f32::total_cmp);
            g_sort.sort_by(f32::total_cmp);
            b_sort.sort_by(f32::total_cmp);
            let mr = r_sort[mid_idx];
            let mg = g_sort[mid_idx];
            let mb = b_sort[mid_idx];

            // Pick the real sample closest to the channel median to avoid inventing blended colors.
            let mut best = 0usize;
            let mut best_d = f32::INFINITY;
            for i in 0..rs.len() {
                let d = (rs[i] - mr).powi(2) + (gs[i] - mg).powi(2) + (bs[i] - mb).powi(2);
                if d < best_d {
                    best_d = d;
                    best = i;
                }
            }

            out[y * cell + x] = Some(rgb_to_oklab(
                rs[best].round() as u8,
                gs[best].round() as u8,
                bs[best].round() as u8,
            ));
        }
    }

    out
}

pub struct MergedPalette {
    pub colors: Vec<[u8; 3]>,
    pub labs: Vec<[f32; 3]>,
    pub cells: Vec<Vec<i16>>,
}

/// Merge similar colors globally across all frames and directions in Oklab space
/// so tones stay consistent with zero frame-to-frame flickering.
pub fn merge_colors(raw_cells: &[Vec<Option<[f32; 3]>>], tone: f32) -> MergedPalette {
    let mut bins: BTreeMap<[i32; 3], (u64, [f64; 3])> = BTreeMap::new();
    for cell in raw_cells {
        for dot in cell {
            if let Some(lab) = *dot {
                let key = [
                    (lab[0] * 50.0).round() as i32,
                    (lab[1] * 50.0).round() as i32,
                    (lab[2] * 50.0).round() as i32,
                ];
                let entry = bins.entry(key).or_insert((0, [0.0; 3]));
                entry.0 += 1;
                entry.1[0] += lab[0] as f64;
                entry.1[1] += lab[1] as f64;
                entry.1[2] += lab[2] as f64;
            }
        }
    }

    let mut pts: Vec<(u64, [f32; 3])> = bins
        .into_values()
        .map(|(n, sum)| {
            (
                n,
                [
                    (sum[0] / n as f64) as f32,
                    (sum[1] / n as f64) as f32,
                    (sum[2] / n as f64) as f32,
                ],
            )
        })
        .collect();
    pts.sort_by_key(|a| std::cmp::Reverse(a.0));

    let tone_sq = (tone.max(0.005)) * (tone.max(0.005));
    let mut centroids: Vec<[f32; 3]> = Vec::new();
    for &(_, c) in &pts {
        if !centroids.iter().any(|&ex| lab_dist_sq(ex, c) < tone_sq) {
            centroids.push(c);
            if centroids.len() >= 63 {
                break;
            }
        }
    }

    if centroids.is_empty() {
        return MergedPalette {
            colors: Vec::new(),
            labs: Vec::new(),
            cells: raw_cells.iter().map(|c| vec![-1i16; c.len()]).collect(),
        };
    }

    let nearest = |lab: [f32; 3], cens: &[[f32; 3]]| -> usize {
        let mut best = 0usize;
        let mut best_d = f32::INFINITY;
        for (i, &c) in cens.iter().enumerate() {
            let d = lab_dist_sq(c, lab);
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        best
    };

    for _ in 0..6 {
        let mut sums = vec![([0.0f64; 3], 0u64); centroids.len()];
        for &(n, c) in &pts {
            let idx = nearest(c, &centroids);
            sums[idx].0[0] += c[0] as f64 * n as f64;
            sums[idx].0[1] += c[1] as f64 * n as f64;
            sums[idx].0[2] += c[2] as f64 * n as f64;
            sums[idx].1 += n;
        }
        centroids = sums
            .into_iter()
            .filter(|(_, w)| *w > 0)
            .map(|(s, w)| {
                [
                    (s[0] / w as f64) as f32,
                    (s[1] / w as f64) as f32,
                    (s[2] / w as f64) as f32,
                ]
            })
            .collect();
    }

    let colors: Vec<[u8; 3]> = centroids.iter().copied().map(oklab_to_rgb).collect();
    let cells: Vec<Vec<i16>> = raw_cells
        .iter()
        .map(|cell| {
            cell.iter()
                .map(|dot| match *dot {
                    Some(lab) => nearest(lab, &centroids) as i16,
                    None => -1,
                })
                .collect()
        })
        .collect();

    MergedPalette {
        colors,
        labs: centroids,
        cells,
    }
}

const N4: [(isize, isize); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[inline]
fn neighbors_4(p: usize, w: usize, out: &mut Vec<usize>) {
    out.clear();
    let x = (p % w) as isize;
    let y = (p / w) as isize;
    let wi = w as isize;
    for &(dx, dy) in &N4 {
        let u = x + dx;
        let v = y + dy;
        if u >= 0 && v >= 0 && u < wi && v < wi {
            out.push((v * wi + u) as usize);
        }
    }
}

fn most_common(vals: &[i16]) -> i16 {
    let mut best = -1i16;
    let mut best_count = 0usize;
    for &v in vals {
        let count = vals.iter().filter(|&&x| x == v).count();
        if count > best_count {
            best_count = count;
            best = v;
        }
    }
    best
}

fn fix_stuck(grid: &mut [i16], w: usize) -> usize {
    let mut total = 0usize;
    let mut nb = Vec::with_capacity(4);
    let mut nb_vals = Vec::with_capacity(4);
    let mut updates = Vec::new();

    for _ in 0..8 {
        updates.clear();
        for p in 0..grid.len() {
            neighbors_4(p, w, &mut nb);
            nb_vals.clear();
            let cur = grid[p];
            let mut has_same = false;
            for &q in &nb {
                let v = grid[q];
                if v == cur {
                    has_same = true;
                }
                nb_vals.push(v);
            }
            if !has_same && !nb_vals.is_empty() {
                updates.push((p, most_common(&nb_vals)));
            }
        }
        if updates.is_empty() {
            break;
        }
        for &(p, suggested) in &updates {
            neighbors_4(p, w, &mut nb);
            nb_vals.clear();
            let cur = grid[p];
            let mut has_same = false;
            for &q in &nb {
                let v = grid[q];
                if v == cur {
                    has_same = true;
                }
                nb_vals.push(v);
            }
            if !has_same && !nb_vals.is_empty() {
                grid[p] = if nb_vals.contains(&suggested) {
                    suggested
                } else {
                    most_common(&nb_vals)
                };
                total += 1;
            }
        }
    }
    total
}

fn islands(grid: &[i16], w: usize, by_color: bool) -> Vec<Vec<usize>> {
    let mut seen = vec![false; grid.len()];
    let mut out = Vec::new();
    let mut q = VecDeque::new();
    let mut nb = Vec::with_capacity(4);

    for start in 0..grid.len() {
        if seen[start] || grid[start] < 0 {
            continue;
        }
        let target = grid[start];
        seen[start] = true;
        q.clear();
        q.push_back(start);
        let mut comp = vec![start];
        while let Some(cur) = q.pop_front() {
            neighbors_4(cur, w, &mut nb);
            for &nxt in &nb {
                if seen[nxt] || grid[nxt] < 0 {
                    continue;
                }
                if !by_color || grid[nxt] == target {
                    seen[nxt] = true;
                    q.push_back(nxt);
                    comp.push(nxt);
                }
            }
        }
        out.push(comp);
    }
    out
}

pub struct CleanStats {
    pub dropped: usize,
    pub merged: usize,
    pub stuck: usize,
}

pub fn clean_cell(grid: &mut [i16], w: usize, min_blob: usize, min_tone: usize) -> CleanStats {
    let mut stats = CleanStats {
        dropped: 0,
        merged: 0,
        stuck: 0,
    };

    stats.stuck += fix_stuck(grid, w);

    for comp in islands(grid, w, false) {
        if comp.len() < min_blob {
            for p in comp {
                grid[p] = -1;
                stats.dropped += 1;
            }
        }
    }

    let mut nb = Vec::with_capacity(4);
    let mut nb_colors = Vec::new();
    for comp in islands(grid, w, true) {
        if comp.len() < min_tone {
            let set: BTreeSet<usize> = comp.iter().copied().collect();
            nb_colors.clear();
            for &p in &comp {
                neighbors_4(p, w, &mut nb);
                for &q in &nb {
                    if !set.contains(&q) && grid[q] >= 0 {
                        nb_colors.push(grid[q]);
                    }
                }
            }
            if !nb_colors.is_empty() {
                let replacement = most_common(&nb_colors);
                for p in comp {
                    grid[p] = replacement;
                    stats.merged += 1;
                }
            }
        }
    }

    stats.stuck += fix_stuck(grid, w);
    stats
}

/// Apply a 1-dot outer sel-out outline using darkened Oklab variants of adjacent colors.
pub fn outline_cell(grid: &mut [i16], w: usize, dark_map: &[i16]) {
    let mut add = Vec::new();
    let mut nb = Vec::with_capacity(4);
    let mut nb_vals = Vec::with_capacity(4);

    for (p, &val) in grid.iter().enumerate() {
        if val >= 0 {
            continue;
        }
        neighbors_4(p, w, &mut nb);
        nb_vals.clear();
        for &q in &nb {
            if grid[q] >= 0 {
                nb_vals.push(grid[q]);
            }
        }
        if !nb_vals.is_empty() {
            let top = most_common(&nb_vals) as usize;
            if let Some(&dark_idx) = dark_map.get(top) {
                add.push((p, dark_idx));
            }
        }
    }

    for (p, v) in add {
        grid[p] = v;
    }
}

pub fn build_sel_out_colors(colors: &mut Vec<[u8; 3]>, labs: &[[f32; 3]]) -> Vec<i16> {
    let mut dark_map = Vec::with_capacity(labs.len());
    for &lab in labs {
        let dark_rgb = oklab_to_rgb([lab[0] * 0.38, lab[1] * 0.45, lab[2] * 0.45 - 0.02]);
        let idx = colors.len() as i16;
        colors.push(dark_rgb);
        dark_map.push(idx);
    }
    dark_map
}

/// Returns `(stray_dots, crumbs, edge_dots, drawn_dots)`.
pub fn lint_cell(grid: &[i16], w: usize, min_blob: usize) -> (usize, usize, usize, usize) {
    let mut stray = 0usize;
    let mut edge = 0usize;
    let mut dots = 0usize;
    let mut nb = Vec::with_capacity(4);

    for (p, &val) in grid.iter().enumerate() {
        if val < 0 {
            continue;
        }
        dots += 1;
        neighbors_4(p, w, &mut nb);
        if !nb.iter().any(|&q| grid[q] == val) {
            stray += 1;
        }
        let x = p % w;
        let y = p / w;
        if x == 0 || y == 0 || x == w - 1 || y == w - 1 {
            edge += 1;
        }
    }

    let crumbs = islands(grid, w, false)
        .into_iter()
        .filter(|c| c.len() < min_blob)
        .count();
    (stray, crumbs, edge, dots)
}
