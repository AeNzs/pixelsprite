pub mod hash;
pub mod preset;
pub mod spec;
pub mod validate;

pub use hash::{
    apply_seed_variation, blake3_hex, effective_hash, effective_hash_with_rev, spec_hash,
};
pub use preset::{
    default_animations, default_directions_1_side, default_directions_5, default_directions_8,
    default_sidescroller_animations, AnimationPreset, DirectionSpec, RenderPreset,
};
pub use spec::{
    AnimationKind, Archetype, BoneTag, CoreError, MaterialFinish, MonsterEffectRef, MonsterSpec,
    OutlineMode, OutlineStyle, PartSpec, ShadingMode, ShapeKind, WeaponAttachmentSpec,
    GENERATOR_VERSION, PIPELINE_REV, SCHEMA_VERSION,
};
pub use validate::{
    merge_weapon_attachment, parse_hex_color, validate_preset, validate_spec,
    validate_weapon_spec,
};
