use std::collections::BTreeMap;

use crate::PixelFrame;

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizedSpriteSet {
    pub frames: Vec<PixelFrame>,
    pub palette: Vec<[u8; 4]>,
    pub transparent_index: usize,
    pub quantized: bool,
}

#[derive(Debug, Clone, Copy)]
struct ColorCount {
    rgb: [u8; 3],
    count: usize,
}

#[derive(Debug, Clone)]
struct Bucket {
    entries: Vec<ColorCount>,
}

impl Bucket {
    fn total_weight(&self) -> usize {
        self.entries.iter().map(|e| e.count).sum()
    }

    fn channel_ranges(&self) -> ([u8; 3], u8) {
        let mut min_c = [255u8; 3];
        let mut max_c = [0u8; 3];
        for e in &self.entries {
            for ch in 0..3 {
                min_c[ch] = min_c[ch].min(e.rgb[ch]);
                max_c[ch] = max_c[ch].max(e.rgb[ch]);
            }
        }
        let ranges = [
            max_c[0].saturating_sub(min_c[0]),
            max_c[1].saturating_sub(min_c[1]),
            max_c[2].saturating_sub(min_c[2]),
        ];
        let max_range = ranges[0].max(ranges[1]).max(ranges[2]);
        (ranges, max_range)
    }

    fn widest_channel(&self) -> usize {
        let (ranges, _) = self.channel_ranges();
        // Deterministic tie-breaker: R -> G -> B
        if ranges[0] >= ranges[1] && ranges[0] >= ranges[2] {
            0
        } else if ranges[1] >= ranges[2] {
            1
        } else {
            2
        }
    }

    fn weighted_centroid(&self) -> [u8; 3] {
        let mut sum = [0u128; 3];
        let mut total = 0u128;
        for e in &self.entries {
            let w = e.count as u128;
            total += w;
            sum[0] += u128::from(e.rgb[0]) * w;
            sum[1] += u128::from(e.rgb[1]) * w;
            sum[2] += u128::from(e.rgb[2]) * w;
        }
        if total == 0 {
            return [0, 0, 0];
        }
        [
            ((sum[0] + total / 2) / total).min(255) as u8,
            ((sum[1] + total / 2) / total).min(255) as u8,
            ((sum[2] + total / 2) / total).min(255) as u8,
        ]
    }
}

fn squared_dist(a: [u8; 3], b: [u8; 3]) -> u32 {
    let dr = i32::from(a[0]) - i32::from(b[0]);
    let dg = i32::from(a[1]) - i32::from(b[1]);
    let db = i32::from(a[2]) - i32::from(b[2]);
    (dr * dr + dg * dg + db * db) as u32
}

fn median_cut_palette(counts: &BTreeMap<[u8; 3], usize>, max_colors: usize) -> Vec<[u8; 3]> {
    if max_colors == 0 || counts.is_empty() {
        return Vec::new();
    }

    let entries: Vec<ColorCount> = counts
        .iter()
        .map(|(&rgb, &count)| ColorCount { rgb, count })
        .collect();

    let mut buckets = vec![Bucket { entries }];

    while buckets.len() < max_colors {
        let best_idx = buckets
            .iter()
            .enumerate()
            .filter(|(_, b)| b.entries.len() >= 2)
            .max_by_key(|(idx, b)| {
                let (_, max_range) = b.channel_ranges();
                // Deterministic tie-breaker: prefer widest range, then higher total weight, then lower index
                (max_range, b.total_weight(), usize::MAX - *idx)
            })
            .map(|(idx, _)| idx);

        let Some(idx) = best_idx else {
            break;
        };

        let mut bucket = buckets.swap_remove(idx);
        let ch = bucket.widest_channel();
        bucket
            .entries
            .sort_by_key(|e| (e.rgb[ch], e.rgb[0], e.rgb[1], e.rgb[2]));

        let half_weight = bucket.total_weight() / 2;
        let mut accum = 0usize;
        let mut split_at = 1usize;
        for (i, entry) in bucket.entries.iter().enumerate() {
            accum += entry.count;
            if accum >= half_weight && i + 1 < bucket.entries.len() {
                split_at = (i + 1).max(1);
                break;
            }
        }
        split_at = split_at.clamp(1, bucket.entries.len() - 1);

        let right_entries = bucket.entries.split_off(split_at);
        buckets.push(bucket);
        buckets.push(Bucket {
            entries: right_entries,
        });
    }

    let mut centroids: Vec<[u8; 3]> = buckets.iter().map(Bucket::weighted_centroid).collect();
    centroids.sort();
    centroids.dedup();
    centroids
}

pub fn quantize_global_palette(
    frames: Vec<PixelFrame>,
    max_opaque_colors: usize,
) -> QuantizedSpriteSet {
    quantize_global_palette_with_protected(&[], frames, max_opaque_colors)
}

pub fn quantize_global_palette_with_protected(
    protected_colors: &[[u8; 3]],
    mut frames: Vec<PixelFrame>,
    max_opaque_colors: usize,
) -> QuantizedSpriteSet {
    let budget = max_opaque_colors.min(63);
    let mut color_counts: BTreeMap<[u8; 3], usize> = BTreeMap::new();

    // Enforce binary alpha and transparent RGB normalization first
    for frame in &mut frames {
        for px in &mut frame.rgba {
            if px[3] == 0 {
                *px = [0, 0, 0, 0];
            } else {
                *px = [px[0], px[1], px[2], 255];
                *color_counts.entry([px[0], px[1], px[2]]).or_insert(0) += 1;
            }
        }
    }

    let mut palette = Vec::with_capacity(budget + 1);
    palette.push([0, 0, 0, 0]);

    if color_counts.len() <= budget {
        for rgb in color_counts.keys() {
            palette.push([rgb[0], rgb[1], rgb[2], 255]);
        }
        return QuantizedSpriteSet {
            frames,
            palette,
            transparent_index: 0,
            quantized: false,
        };
    }

    // Pin protected colors (e.g. emissive eyes/gems) before running median-cut
    // so small high-contrast details are never absorbed into large body colors.
    let mut pinned: Vec<[u8; 3]> = protected_colors
        .iter()
        .copied()
        .filter(|c| color_counts.contains_key(c))
        .collect();
    pinned.sort();
    pinned.dedup();
    pinned.truncate(budget);

    let mut remaining_counts = color_counts.clone();
    for c in &pinned {
        remaining_counts.remove(c);
    }

    let remaining_budget = budget.saturating_sub(pinned.len());
    let centroids = median_cut_palette(&remaining_counts, remaining_budget);

    let mut opaque_palette = Vec::with_capacity(budget);
    opaque_palette.extend_from_slice(&pinned);
    for c in centroids {
        if !opaque_palette.contains(&c) && opaque_palette.len() < budget {
            opaque_palette.push(c);
        }
    }
    opaque_palette.sort();

    for c in &opaque_palette {
        palette.push([c[0], c[1], c[2], 255]);
    }

    let mut remap: BTreeMap<[u8; 3], [u8; 4]> = BTreeMap::new();
    for &rgb in color_counts.keys() {
        let mut best_color = [rgb[0], rgb[1], rgb[2], 255];
        let mut best_dist = u32::MAX;
        for &c in &opaque_palette {
            let d = squared_dist(rgb, c);
            if d < best_dist {
                best_dist = d;
                best_color = [c[0], c[1], c[2], 255];
            }
        }
        remap.insert(rgb, best_color);
    }

    for frame in &mut frames {
        for px in &mut frame.rgba {
            if px[3] > 0 {
                let key = [px[0], px[1], px[2]];
                if let Some(&mapped) = remap.get(&key) {
                    *px = mapped;
                }
            }
        }
    }

    QuantizedSpriteSet {
        frames,
        palette,
        transparent_index: 0,
        quantized: true,
    }
}
