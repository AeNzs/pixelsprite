use pixelsprite_render::GBuffer;

pub(crate) const SHADOW_RGBA: [u8; 4] = [22, 24, 38, 255];

pub(crate) fn apply_ground_shadow(rgba: &mut [[u8; 4]], gbuffer: &GBuffer) {
    let w = gbuffer.width as usize;
    let h = gbuffer.height as usize;
    if w < 4 || h < 4 || rgba.len() < w.saturating_mul(h) {
        return;
    }

    let mut min_x = w;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut found = false;

    for y in 0..h {
        for x in 0..w {
            if gbuffer.alpha[y * w + x] > 0 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                found = true;
            }
        }
    }

    if !found {
        return;
    }

    let cx = (min_x + max_x) as f32 * 0.5;
    let span_x = (max_x - min_x + 1) as f32;
    let rx = (span_x * 0.38).clamp(3.0, (w as f32 * 0.42).max(3.0));
    let ry = (rx * 0.28).clamp(1.5, 4.5);

    // Anchor shadow near the bottom of the cell (just under the grounded footprint),
    // keeping a 1px safe margin from all borders so clipped_frames stays 0.
    let target_cy = (h as f32 - 3.0 - ry).max(1.0 + ry);
    let cy = (max_y as f32 + 0.5).max(target_cy).min(h as f32 - 2.0);

    let y_start = (cy - ry).floor().max(1.0) as usize;
    let y_end = (cy + ry).ceil().min((h - 2) as f32) as usize;
    let x_start = (cx - rx).floor().max(1.0) as usize;
    let x_end = (cx + rx).ceil().min((w - 2) as f32) as usize;

    for y in y_start..=y_end {
        let dy = ((y as f32 + 0.5) - cy) / ry;
        for x in x_start..=x_end {
            let dx = ((x as f32 + 0.5) - cx) / rx;
            if dx * dx + dy * dy <= 1.0 {
                let idx = y * w + x;
                if rgba[idx][3] == 0 {
                    rgba[idx] = SHADOW_RGBA;
                }
            }
        }
    }
}
