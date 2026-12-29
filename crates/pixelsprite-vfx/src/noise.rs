use glam::{Vec2, Vec3};

#[derive(Debug, Clone)]
pub struct Mulberry32 {
    state: i32,
}

impl Mulberry32 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed as i32 }
    }

    pub fn next_f32(&mut self) -> f32 {
        self.state = self.state.wrapping_add(0x6D2B_79F5_u32 as i32);
        let mut t = (self.state ^ ((self.state as u32) >> 15) as i32).wrapping_mul(1 | self.state);
        t = t.wrapping_add((t ^ ((t as u32) >> 7) as i32).wrapping_mul(61 | t)) ^ t;
        let out = (t ^ ((t as u32) >> 14) as i32) as u32;
        out as f32 / 4_294_967_296.0
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next_f32()
    }
}

#[inline]
pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn ease_out(t: f32, p: f32) -> f32 {
    1.0 - (1.0 - clamp01(t)).powf(p)
}

#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = edge1 - edge0;
    if denom.abs() < 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = clamp01((x - edge0) / denom);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn h21(p: Vec2) -> f32 {
    let mut px = (p.x * 123.34).fract();
    let mut py = (p.y * 456.21).fract();
    if px < 0.0 {
        px += 1.0;
    }
    if py < 0.0 {
        py += 1.0;
    }
    let d = px * (px + 45.32) + py * (py + 45.32);
    let mut v = ((px + d) * (py + d)).fract();
    if v < 0.0 {
        v += 1.0;
    }
    v
}

#[inline]
pub fn vn(p: Vec2, per: Vec2) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);

    let wrap = |v: Vec2| Vec2::new(v.x.rem_euclid(per.x), v.y.rem_euclid(per.y));
    let c00 = h21(wrap(i));
    let c10 = h21(wrap(i + Vec2::new(1.0, 0.0)));
    let c01 = h21(wrap(i + Vec2::new(0.0, 1.0)));
    let c11 = h21(wrap(i + Vec2::new(1.0, 1.0)));

    lerp(lerp(c00, c10, u.x), lerp(c01, c11, u.x), u.y)
}

#[inline]
pub fn fbm(p: Vec2) -> f32 {
    let per = Vec2::splat(512.0);
    vn(p, per) * 0.62 + vn(p * 2.0 + Vec2::splat(7.0), per) * 0.38
}

#[inline]
pub fn fbm_periodic(p: Vec2, period: Vec2) -> f32 {
    vn(p, period) * 0.62 + vn(p * 2.0 + Vec2::splat(7.0), period * 2.0) * 0.38
}

#[inline]
pub fn ramp4(a: Vec3, b: Vec3, c: Vec3, d: Vec3, h: f32) -> Vec3 {
    let t = clamp01(h);
    if t < 0.33 {
        a.lerp(b, t / 0.33)
    } else if t < 0.66 {
        b.lerp(c, (t - 0.33) / 0.33)
    } else {
        c.lerp(d, clamp01((t - 0.66) / 0.34))
    }
}
