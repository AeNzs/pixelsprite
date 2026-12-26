pub mod hash;
pub mod preset;
pub mod spec;
pub mod validate;

pub use hash::{apply_seed_variation, effective_hash, spec_hash};
pub use preset::{
    default_animations, default_directions_5, default_directions_8, AnimationPreset, DirectionSpec,
    RenderPreset,
};
pub use spec::{
    AnimationKind, Archetype, BoneTag, CoreError, MonsterSpec, OutlineMode, OutlineStyle, PartSpec,
    ShapeKind, GENERATOR_VERSION, SCHEMA_VERSION,
};
pub use validate::{parse_hex_color, validate_preset, validate_spec};
