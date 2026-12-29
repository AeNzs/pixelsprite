pub mod camera;
pub mod raster;

pub use camera::{camera_basis, CameraBasis};
pub use raster::{
    compute_global_framing, compute_ground_shadow_anchor, rasterize_pose,
    rasterize_pose_with_supersample, render_all_frames, GBuffer, GlobalFraming, GroundShadowAnchor,
    RenderedFrame,
};
