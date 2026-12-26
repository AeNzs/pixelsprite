use pixelsprite_core::BoneTag;

pub fn expand_mirror_bone(bone: BoneTag) -> BoneTag {
    match bone {
        BoneTag::ArmL => BoneTag::ArmR,
        BoneTag::ArmR => BoneTag::ArmL,
        BoneTag::LegL => BoneTag::LegR,
        BoneTag::LegR => BoneTag::LegL,
        BoneTag::WingL => BoneTag::WingR,
        BoneTag::WingR => BoneTag::WingL,
        BoneTag::Root => BoneTag::Root,
        BoneTag::Torso => BoneTag::Torso,
        BoneTag::Head => BoneTag::Head,
        BoneTag::Tail => BoneTag::Tail,
        BoneTag::Eye => BoneTag::Eye,
        BoneTag::Horn => BoneTag::Horn,
        BoneTag::Weapon => BoneTag::Weapon,
    }
}

pub fn mirror_euler_deg(rot: [f32; 3]) -> [f32; 3] {
    [rot[0], -rot[1], -rot[2]]
}
