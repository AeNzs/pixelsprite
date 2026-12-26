use glam::Vec3;
use pixelsprite_render::GBuffer;

/// View-space key light direction (top-left of screen, toward viewer).
fn key_light_dir() -> Vec3 {
    Vec3::new(-0.5, 0.7, 0.5).normalize()
}

pub(crate) fn shade_pixel(base_rgb: [u8; 3], view_normal: Vec3) -> [u8; 3] {
    let n_dot_l = view_normal.normalize_or_zero().dot(key_light_dir());
    let [r, g, b] = base_rgb;

    if n_dot_l < 0.15 {
        // Shadow tier: cool darkened tone
        [
            (f32::from(r) * 0.66) as u8,
            (f32::from(g) * 0.66) as u8,
            ((f32::from(b) * 0.74) as u8).saturating_add(4),
        ]
    } else if n_dot_l < 0.60 {
        // Mid tier: exact material base color
        base_rgb
    } else {
        // Highlight tier: warm bright tone
        [
            (f32::from(r) * 1.18 + 6.0).min(255.0) as u8,
            (f32::from(g) * 1.18 + 6.0).min(255.0) as u8,
            (f32::from(b) * 1.12 + 2.0).min(255.0) as u8,
        ]
    }
}

pub(crate) fn shade_gbuffer(gbuffer: &GBuffer) -> Vec<[u8; 4]> {
    let len = (gbuffer.width as usize).saturating_mul(gbuffer.height as usize);
    let mut out = vec![[0, 0, 0, 0]; len];

    for (idx, slot) in out.iter_mut().enumerate().take(len) {
        if gbuffer.alpha.get(idx).copied().unwrap_or(0) > 0 {
            let base = gbuffer.color_base.get(idx).copied().unwrap_or([0, 0, 0]);
            let normal = gbuffer.normal.get(idx).copied().unwrap_or(Vec3::Z);
            let shaded = shade_pixel(base, normal);
            *slot = [shaded[0], shaded[1], shaded[2], 255];
        }
    }

    out
}
