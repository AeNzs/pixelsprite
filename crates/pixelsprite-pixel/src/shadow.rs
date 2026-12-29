use pixelsprite_render::GroundShadowAnchor;

pub(crate) const SHADOW_RGB: [u8; 3] = [22, 24, 38];
pub const SHADOW_RGBA: [u8; 4] = [SHADOW_RGB[0], SHADOW_RGB[1], SHADOW_RGB[2], 255];

pub(crate) fn apply_ground_shadow(
    rgba: &mut [[u8; 4]],
    width: u32,
    height: u32,
    anchor: &GroundShadowAnchor,
) {
    let w = width as usize;
    let h = height as usize;
    if w < 4 || h < 4 || rgba.len() < w.saturating_mul(h) {
        return;
    }

    // Do not mask an empty frame with a shadow so empty_frames validation stays truthful.
    if !rgba.iter().take(w * h).any(|px| px[3] > 0) {
        return;
    }

    let rx = anchor.rx.max(1.0);
    let ry = anchor.ry.max(1.0);
    let cx = anchor.cx;
    let cy = anchor.cy;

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
