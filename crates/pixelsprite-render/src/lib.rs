pub mod camera;
pub mod raster;

pub use camera::{camera_basis, CameraBasis};
pub use raster::{
    compute_global_framing, rasterize_pose, render_all_frames, GBuffer, GlobalFraming,
    RenderedFrame,
};
