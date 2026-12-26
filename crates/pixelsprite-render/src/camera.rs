use glam::{Mat4, Vec3};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraBasis {
    pub yaw_deg: f32,
    pub elevation_deg: f32,
    pub view_matrix: Mat4,
}

pub fn camera_basis(yaw_deg: f32, elevation_deg: f32) -> CameraBasis {
    let yaw = yaw_deg.to_radians();
    let el = elevation_deg.to_radians();
    let dir = Vec3::new(yaw.sin() * el.cos(), el.sin(), yaw.cos() * el.cos()).normalize();
    let up = if dir.cross(Vec3::Y).length_squared() < 1e-6 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let view_matrix = Mat4::look_to_rh(Vec3::ZERO, -dir, up);
    CameraBasis {
        yaw_deg,
        elevation_deg,
        view_matrix,
    }
}
