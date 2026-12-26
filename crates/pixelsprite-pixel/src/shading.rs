use glam::Vec3;
use pixelsprite_render::GBuffer;

/// View-space key light direction (top-left of screen, toward viewer).
fn key_light_dir() -> Vec3 {
    Vec3::new(-0.48, 0.72, 0.50).normalize()
}

pub(crate) fn shade_pixel(base_rgb: [u8; 3], view_normal: Vec3, emissive: bool) -> [u8; 3] {
    let [r, g, b] = base_rgb;
    if emissive {
        return [
            (f32::from(r) * 1.06 + 4.0).min(255.0) as u8,
            (f32::from(g) * 1.06 + 4.0).min(255.0) as u8,
            (f32::from(b) * 1.06 + 4.0).min(255.0) as u8,
        ];
    }

    let n = view_normal.normalize_or_zero();
    let light = key_light_dir();
    let n_dot_l = n.dot(light);
    let half = (light + Vec3::Z).normalize_or_zero();
    let spec = n.dot(half).max(0.0).powi(18);

    if n_dot_l >= 0.85 || spec > 0.55 {
        // Bright highlight / specular tier: crisp warm lift
        [
            (f32::from(r) * 1.30 + 14.0).min(255.0) as u8,
            (f32::from(g) * 1.28 + 12.0).min(255.0) as u8,
            (f32::from(b) * 1.20 + 6.0).min(255.0) as u8,
        ]
    } else if n_dot_l >= 0.58 {
        // Highlight tier: warm bright tone
        [
            (f32::from(r) * 1.16 + 6.0).min(255.0) as u8,
            (f32::from(g) * 1.15 + 5.0).min(255.0) as u8,
            (f32::from(b) * 1.10 + 2.0).min(255.0) as u8,
        ]
    } else if n_dot_l >= 0.22 {
        // Mid tier: exact material base color
        base_rgb
    } else if n_dot_l >= -0.05 {
        // Shadow tier: cool darkened tone
        [
            (f32::from(r) * 0.72) as u8,
            (f32::from(g) * 0.70) as u8,
            ((f32::from(b) * 0.80) as u8).saturating_add(5),
        ]
    } else {
        // Deep shadow tier: stronger cool hue shift
        [
            (f32::from(r) * 0.50) as u8,
            (f32::from(g) * 0.49) as u8,
            ((f32::from(b) * 0.62) as u8).saturating_add(8),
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
            let emissive = gbuffer.emissive.get(idx).copied().unwrap_or(false);
            let shaded = shade_pixel(base, normal, emissive);
            *slot = [shaded[0], shaded[1], shaded[2], 255];
        }
    }

    out
}
