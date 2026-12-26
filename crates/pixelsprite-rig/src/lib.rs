pub mod anim;
pub mod rig;

pub use anim::{evaluate_pose, normalized_frame_t, EvaluatedPose};
pub use rig::{build_rig, BoneTransform, MonsterRig, PartAttachment, RigBone};
