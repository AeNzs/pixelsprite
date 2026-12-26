use std::f32::consts::{PI, TAU};

use glam::{EulerRot, Quat, Vec3};
use pixelsprite_core::ShapeKind;

use crate::{Triangle, Vertex};

fn push_unit_vertex(
    vertices: &mut Vec<Vertex>,
    unit_pos: Vec3,
    unit_normal: Vec3,
    size: Vec3,
    rot: Quat,
    translation: Vec3,
) -> u32 {
    let scaled_pos = unit_pos * size;
    let inv_size = Vec3::new(1.0 / size.x, 1.0 / size.y, 1.0 / size.z);
    let scaled_normal = (unit_normal * inv_size).normalize_or_zero();
    let world_pos = rot * scaled_pos + translation;
    let world_normal = (rot * scaled_normal).normalize_or_zero();
    let idx = vertices.len() as u32;
    vertices.push(Vertex {
        pos: world_pos,
        normal: if world_normal.length_squared() > 1e-8 {
            world_normal
        } else {
            Vec3::Y
        },
    });
    idx
}

pub(crate) fn generate_transformed_primitive(
    shape: ShapeKind,
    pos: [f32; 3],
    rot_deg: [f32; 3],
    size: [f32; 3],
) -> (Vec<Vertex>, Vec<Triangle>) {
    let translation = Vec3::from_array(pos);
    let rot = Quat::from_euler(
        EulerRot::XYZ,
        rot_deg[0].to_radians(),
        rot_deg[1].to_radians(),
        rot_deg[2].to_radians(),
    );
    let size_vec = Vec3::from_array(size);

    match shape {
        ShapeKind::Sphere | ShapeKind::Ellipsoid => {
            build_uv_sphere(10, 16, size_vec, rot, translation)
        }
        ShapeKind::Box => build_box(size_vec, rot, translation),
        ShapeKind::RoundedBox => build_rounded_box(4, size_vec, rot, translation),
        ShapeKind::Cylinder => build_cylinder(12, size_vec, rot, translation),
        ShapeKind::Capsule => build_capsule(12, 4, size_vec, rot, translation),
        ShapeKind::Cone => build_cone(12, size_vec, rot, translation),
        ShapeKind::Torus => build_torus(16, 12, size_vec, rot, translation),
        ShapeKind::Prism => build_hex_prism(size_vec, rot, translation),
    }
}

fn build_uv_sphere(
    stacks: usize,
    slices: usize,
    size: Vec3,
    rot: Quat,
    translation: Vec3,
) -> (Vec<Vertex>, Vec<Triangle>) {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();

    let top_idx = push_unit_vertex(
        &mut vertices,
        Vec3::new(0.0, 0.5, 0.0),
        Vec3::Y,
        size,
        rot,
        translation,
    );

    let mut ring_starts = Vec::with_capacity(stacks - 1);
    for i in 1..stacks {
        let phi = PI * (i as f32) / (stacks as f32);
        let sin_phi = phi.sin();
        let cos_phi = phi.cos();
        let start = vertices.len() as u32;
        ring_starts.push(start);
        for j in 0..slices {
            let theta = TAU * (j as f32) / (slices as f32);
            let dir = Vec3::new(sin_phi * theta.cos(), cos_phi, sin_phi * theta.sin());
            push_unit_vertex(&mut vertices, dir * 0.5, dir, size, rot, translation);
        }
    }

    let bot_idx = push_unit_vertex(
        &mut vertices,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::NEG_Y,
        size,
        rot,
        translation,
    );

    let first_ring = ring_starts[0];
    for j in 0..slices {
        let j_next = (j + 1) % slices;
        triangles.push(Triangle {
            indices: [top_idx, first_ring + j_next as u32, first_ring + j as u32],
        });
    }

    for r in 0..(ring_starts.len() - 1) {
        let r0 = ring_starts[r];
        let r1 = ring_starts[r + 1];
        for j in 0..slices {
            let j_next = (j + 1) % slices;
            let v00 = r0 + j as u32;
            let v01 = r0 + j_next as u32;
            let v10 = r1 + j as u32;
            let v11 = r1 + j_next as u32;
            triangles.push(Triangle {
                indices: [v00, v01, v11],
            });
            triangles.push(Triangle {
                indices: [v00, v11, v10],
            });
        }
    }

    let last_ring = ring_starts[ring_starts.len() - 1];
    for j in 0..slices {
        let j_next = (j + 1) % slices;
        triangles.push(Triangle {
            indices: [bot_idx, last_ring + j as u32, last_ring + j_next as u32],
        });
    }

    (vertices, triangles)
}

fn box_faces() -> [(Vec3, Vec3, Vec3, Vec3); 6] {
    [
        (
            Vec3::new(0.5, -0.5, 0.5),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::X,
        ),
        (
            Vec3::new(-0.5, -0.5, -0.5),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::NEG_X,
        ),
        (
            Vec3::new(-0.5, 0.5, 0.5),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::Y,
        ),
        (
            Vec3::new(-0.5, -0.5, -0.5),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::NEG_Y,
        ),
        (
            Vec3::new(-0.5, -0.5, 0.5),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::Z,
        ),
        (
            Vec3::new(0.5, -0.5, -0.5),
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::NEG_Z,
        ),
    ]
}

fn build_box(size: Vec3, rot: Quat, translation: Vec3) -> (Vec<Vertex>, Vec<Triangle>) {
    let mut vertices = Vec::with_capacity(24);
    let mut triangles = Vec::with_capacity(12);

    for (origin, u_axis, v_axis, normal) in box_faces() {
        let base = vertices.len() as u32;
        let corners = [
            origin,
            origin + u_axis,
            origin + u_axis + v_axis,
            origin + v_axis,
        ];
        for corner in corners {
            push_unit_vertex(&mut vertices, corner, normal, size, rot, translation);
        }
        triangles.push(Triangle {
            indices: [base, base + 1, base + 2],
        });
        triangles.push(Triangle {
            indices: [base, base + 2, base + 3],
        });
    }

    (vertices, triangles)
}

fn build_rounded_box(
    subdiv: usize,
    size: Vec3,
    rot: Quat,
    translation: Vec3,
) -> (Vec<Vertex>, Vec<Triangle>) {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let inner = 0.34_f32;
    let radius = 0.5_f32 - inner;
    let inner_min = Vec3::splat(-inner);
    let inner_max = Vec3::splat(inner);
    let stride = subdiv + 1;

    for (origin, u_axis, v_axis, _face_n) in box_faces() {
        let base = vertices.len() as u32;
        for iv in 0..=subdiv {
            let fv = iv as f32 / subdiv as f32;
            for iu in 0..=subdiv {
                let fu = iu as f32 / subdiv as f32;
                let p = origin + u_axis * fu + v_axis * fv;
                let clamped = p.clamp(inner_min, inner_max);
                let n = (p - clamped).normalize_or_zero();
                let rounded = clamped + n * radius;
                push_unit_vertex(&mut vertices, rounded, n, size, rot, translation);
            }
        }
        for iv in 0..subdiv {
            for iu in 0..subdiv {
                let i00 = base + (iv * stride + iu) as u32;
                let i10 = base + (iv * stride + iu + 1) as u32;
                let i01 = base + ((iv + 1) * stride + iu) as u32;
                let i11 = base + ((iv + 1) * stride + iu + 1) as u32;
                triangles.push(Triangle {
                    indices: [i00, i10, i11],
                });
                triangles.push(Triangle {
                    indices: [i00, i11, i01],
                });
            }
        }
    }

    (vertices, triangles)
}

fn build_cylinder(
    segments: usize,
    size: Vec3,
    rot: Quat,
    translation: Vec3,
) -> (Vec<Vertex>, Vec<Triangle>) {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();

    let side_top_start = vertices.len() as u32;
    for j in 0..segments {
        let theta = TAU * (j as f32) / (segments as f32);
        let (sin_t, cos_t) = theta.sin_cos();
        let n = Vec3::new(cos_t, 0.0, sin_t);
        push_unit_vertex(
            &mut vertices,
            Vec3::new(0.5 * cos_t, 0.5, 0.5 * sin_t),
            n,
            size,
            rot,
            translation,
        );
    }

    let side_bot_start = vertices.len() as u32;
    for j in 0..segments {
        let theta = TAU * (j as f32) / (segments as f32);
        let (sin_t, cos_t) = theta.sin_cos();
        let n = Vec3::new(cos_t, 0.0, sin_t);
        push_unit_vertex(
            &mut vertices,
            Vec3::new(0.5 * cos_t, -0.5, 0.5 * sin_t),
            n,
            size,
            rot,
            translation,
        );
    }

    for j in 0..segments {
        let j_next = (j + 1) % segments;
        let t0 = side_top_start + j as u32;
        let t1 = side_top_start + j_next as u32;
        let b0 = side_bot_start + j as u32;
        let b1 = side_bot_start + j_next as u32;
        triangles.push(Triangle {
            indices: [t0, t1, b1],
        });
        triangles.push(Triangle {
            indices: [t0, b1, b0],
        });
    }

    let top_center = push_unit_vertex(
        &mut vertices,
        Vec3::new(0.0, 0.5, 0.0),
        Vec3::Y,
        size,
        rot,
        translation,
    );
    let top_ring = vertices.len() as u32;
    for j in 0..segments {
        let theta = TAU * (j as f32) / (segments as f32);
        let (sin_t, cos_t) = theta.sin_cos();
        push_unit_vertex(
            &mut vertices,
            Vec3::new(0.5 * cos_t, 0.5, 0.5 * sin_t),
            Vec3::Y,
            size,
            rot,
            translation,
        );
    }
    for j in 0..segments {
        let j_next = (j + 1) % segments;
        triangles.push(Triangle {
            indices: [top_center, top_ring + j_next as u32, top_ring + j as u32],
        });
    }

    let bot_center = push_unit_vertex(
        &mut vertices,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::NEG_Y,
        size,
        rot,
        translation,
    );
    let bot_ring = vertices.len() as u32;
    for j in 0..segments {
        let theta = TAU * (j as f32) / (segments as f32);
        let (sin_t, cos_t) = theta.sin_cos();
        push_unit_vertex(
            &mut vertices,
            Vec3::new(0.5 * cos_t, -0.5, 0.5 * sin_t),
            Vec3::NEG_Y,
            size,
            rot,
            translation,
        );
    }
    for j in 0..segments {
        let j_next = (j + 1) % segments;
        triangles.push(Triangle {
            indices: [bot_center, bot_ring + j as u32, bot_ring + j_next as u32],
        });
    }

    (vertices, triangles)
}

fn build_capsule(
    segments: usize,
    hemi_rings: usize,
    size: Vec3,
    rot: Quat,
    translation: Vec3,
) -> (Vec<Vertex>, Vec<Triangle>) {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();

    let hemi_y = (0.5 * size.x.max(size.z) / size.y).clamp(0.15, 0.45);
    let cyl_half = 0.5 - hemi_y;

    let top_idx = push_unit_vertex(
        &mut vertices,
        Vec3::new(0.0, 0.5, 0.0),
        Vec3::Y,
        size,
        rot,
        translation,
    );

    let mut rings = Vec::new();
    for i in 1..=hemi_rings {
        let phi = (PI * 0.5) * (i as f32) / (hemi_rings as f32);
        let sin_phi = phi.sin();
        let cos_phi = phi.cos();
        let start = vertices.len() as u32;
        rings.push(start);
        for j in 0..segments {
            let theta = TAU * (j as f32) / (segments as f32);
            let (sin_t, cos_t) = theta.sin_cos();
            let px = 0.5 * sin_phi * cos_t;
            let py = cyl_half + hemi_y * cos_phi;
            let pz = 0.5 * sin_phi * sin_t;
            let n = Vec3::new(px / 0.25, (py - cyl_half) / (hemi_y * hemi_y), pz / 0.25)
                .normalize_or_zero();
            push_unit_vertex(
                &mut vertices,
                Vec3::new(px, py, pz),
                n,
                size,
                rot,
                translation,
            );
        }
    }

    for i in 0..hemi_rings {
        let phi = (PI * 0.5) + (PI * 0.5) * (i as f32) / (hemi_rings as f32);
        let sin_phi = phi.sin();
        let cos_phi = phi.cos();
        let start = vertices.len() as u32;
        rings.push(start);
        for j in 0..segments {
            let theta = TAU * (j as f32) / (segments as f32);
            let (sin_t, cos_t) = theta.sin_cos();
            let px = 0.5 * sin_phi * cos_t;
            let py = -cyl_half + hemi_y * cos_phi;
            let pz = 0.5 * sin_phi * sin_t;
            let n = Vec3::new(px / 0.25, (py + cyl_half) / (hemi_y * hemi_y), pz / 0.25)
                .normalize_or_zero();
            push_unit_vertex(
                &mut vertices,
                Vec3::new(px, py, pz),
                n,
                size,
                rot,
                translation,
            );
        }
    }

    let bot_idx = push_unit_vertex(
        &mut vertices,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::NEG_Y,
        size,
        rot,
        translation,
    );

    let first_ring = rings[0];
    for j in 0..segments {
        let j_next = (j + 1) % segments;
        triangles.push(Triangle {
            indices: [top_idx, first_ring + j_next as u32, first_ring + j as u32],
        });
    }

    for r in 0..(rings.len() - 1) {
        let r0 = rings[r];
        let r1 = rings[r + 1];
        for j in 0..segments {
            let j_next = (j + 1) % segments;
            let v00 = r0 + j as u32;
            let v01 = r0 + j_next as u32;
            let v10 = r1 + j as u32;
            let v11 = r1 + j_next as u32;
            triangles.push(Triangle {
                indices: [v00, v01, v11],
            });
            triangles.push(Triangle {
                indices: [v00, v11, v10],
            });
        }
    }

    let last_ring = rings[rings.len() - 1];
    for j in 0..segments {
        let j_next = (j + 1) % segments;
        triangles.push(Triangle {
            indices: [bot_idx, last_ring + j as u32, last_ring + j_next as u32],
        });
    }

    (vertices, triangles)
}

fn build_cone(
    segments: usize,
    size: Vec3,
    rot: Quat,
    translation: Vec3,
) -> (Vec<Vertex>, Vec<Triangle>) {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();

    for j in 0..segments {
        let j_next = (j + 1) % segments;
        let t0 = TAU * (j as f32) / (segments as f32);
        let t1 = TAU * (j_next as f32) / (segments as f32);
        let t_mid = TAU * (j as f32 + 0.5) / (segments as f32);

        let n_apex = Vec3::new(t_mid.cos(), 0.5, t_mid.sin()).normalize();
        let n0 = Vec3::new(t0.cos(), 0.5, t0.sin()).normalize();
        let n1 = Vec3::new(t1.cos(), 0.5, t1.sin()).normalize();

        let i_apex = push_unit_vertex(
            &mut vertices,
            Vec3::new(0.0, 0.5, 0.0),
            n_apex,
            size,
            rot,
            translation,
        );
        let i_b1 = push_unit_vertex(
            &mut vertices,
            Vec3::new(0.5 * t1.cos(), -0.5, 0.5 * t1.sin()),
            n1,
            size,
            rot,
            translation,
        );
        let i_b0 = push_unit_vertex(
            &mut vertices,
            Vec3::new(0.5 * t0.cos(), -0.5, 0.5 * t0.sin()),
            n0,
            size,
            rot,
            translation,
        );
        triangles.push(Triangle {
            indices: [i_apex, i_b1, i_b0],
        });
    }

    let bot_center = push_unit_vertex(
        &mut vertices,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::NEG_Y,
        size,
        rot,
        translation,
    );
    let bot_ring = vertices.len() as u32;
    for j in 0..segments {
        let theta = TAU * (j as f32) / (segments as f32);
        push_unit_vertex(
            &mut vertices,
            Vec3::new(0.5 * theta.cos(), -0.5, 0.5 * theta.sin()),
            Vec3::NEG_Y,
            size,
            rot,
            translation,
        );
    }
    for j in 0..segments {
        let j_next = (j + 1) % segments;
        triangles.push(Triangle {
            indices: [bot_center, bot_ring + j as u32, bot_ring + j_next as u32],
        });
    }

    (vertices, triangles)
}

fn build_torus(
    major_segs: usize,
    minor_segs: usize,
    size: Vec3,
    rot: Quat,
    translation: Vec3,
) -> (Vec<Vertex>, Vec<Triangle>) {
    let mut vertices = Vec::with_capacity(major_segs * minor_segs);
    let mut triangles = Vec::with_capacity(major_segs * minor_segs * 2);

    let major_r = 0.35_f32;
    let minor_r = 0.15_f32;

    for i in 0..major_segs {
        let u = TAU * (i as f32) / (major_segs as f32);
        let (sin_u, cos_u) = u.sin_cos();
        for j in 0..minor_segs {
            let v = TAU * (j as f32) / (minor_segs as f32);
            let (sin_v, cos_v) = v.sin_cos();
            let ring_r = major_r + minor_r * cos_v;
            let pos = Vec3::new(ring_r * cos_u, 0.5 * sin_v, ring_r * sin_u);
            let normal = Vec3::new(
                cos_v * cos_u / minor_r,
                sin_v / 0.5,
                cos_v * sin_u / minor_r,
            )
            .normalize_or_zero();
            push_unit_vertex(&mut vertices, pos, normal, size, rot, translation);
        }
    }

    for i in 0..major_segs {
        let i_next = (i + 1) % major_segs;
        for j in 0..minor_segs {
            let j_next = (j + 1) % minor_segs;
            let p00 = (i * minor_segs + j) as u32;
            let p01 = (i * minor_segs + j_next) as u32;
            let p10 = (i_next * minor_segs + j) as u32;
            let p11 = (i_next * minor_segs + j_next) as u32;
            triangles.push(Triangle {
                indices: [p00, p01, p11],
            });
            triangles.push(Triangle {
                indices: [p00, p11, p10],
            });
        }
    }

    (vertices, triangles)
}

fn build_hex_prism(size: Vec3, rot: Quat, translation: Vec3) -> (Vec<Vertex>, Vec<Triangle>) {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let sides = 6usize;
    let z_norm = 3.0_f32.sqrt() * 0.5;

    let ring_pt = |idx: usize, y: f32| -> Vec3 {
        let theta = TAU * (idx as f32) / (sides as f32);
        Vec3::new(0.5 * theta.cos(), y, 0.5 * theta.sin() / z_norm)
    };

    for j in 0..sides {
        let j_next = (j + 1) % sides;
        let t0 = ring_pt(j, 0.5);
        let t1 = ring_pt(j_next, 0.5);
        let b0 = ring_pt(j, -0.5);
        let b1 = ring_pt(j_next, -0.5);
        let face_n = (t1 - t0).cross(b0 - t0).normalize_or_zero();
        let base = vertices.len() as u32;
        for p in [t0, t1, b1, b0] {
            push_unit_vertex(&mut vertices, p, face_n, size, rot, translation);
        }
        triangles.push(Triangle {
            indices: [base, base + 1, base + 2],
        });
        triangles.push(Triangle {
            indices: [base, base + 2, base + 3],
        });
    }

    let top_center = push_unit_vertex(
        &mut vertices,
        Vec3::new(0.0, 0.5, 0.0),
        Vec3::Y,
        size,
        rot,
        translation,
    );
    let top_ring = vertices.len() as u32;
    for j in 0..sides {
        push_unit_vertex(
            &mut vertices,
            ring_pt(j, 0.5),
            Vec3::Y,
            size,
            rot,
            translation,
        );
    }
    for j in 0..sides {
        let j_next = (j + 1) % sides;
        triangles.push(Triangle {
            indices: [top_center, top_ring + j_next as u32, top_ring + j as u32],
        });
    }

    let bot_center = push_unit_vertex(
        &mut vertices,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::NEG_Y,
        size,
        rot,
        translation,
    );
    let bot_ring = vertices.len() as u32;
    for j in 0..sides {
        push_unit_vertex(
            &mut vertices,
            ring_pt(j, -0.5),
            Vec3::NEG_Y,
            size,
            rot,
            translation,
        );
    }
    for j in 0..sides {
        let j_next = (j + 1) % sides;
        triangles.push(Triangle {
            indices: [bot_center, bot_ring + j as u32, bot_ring + j_next as u32],
        });
    }

    (vertices, triangles)
}
