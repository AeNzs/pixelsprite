use glam::Vec3;
use pixelsprite_core::{Archetype, BoneTag};
use pixelsprite_mesh::{aabb_of, MonsterMesh, PartMesh};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoneTransform {
    pub translation: Vec3,
    pub rotation_euler_deg: Vec3,
    pub scale: Vec3,
}

impl Default for BoneTransform {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation_euler_deg: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigBone {
    pub tag: BoneTag,
    pub parent: Option<BoneTag>,
    pub pivot: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartAttachment {
    pub part_index: usize,
    pub bone: BoneTag,
    pub is_front_leg: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonsterRig {
    pub archetype: Archetype,
    pub bones: Vec<RigBone>,
    pub part_bones: Vec<PartAttachment>,
    pub(crate) leg_pivots: Vec<Option<Vec3>>,
}

pub(crate) const BONE_COUNT: usize = 13;

pub(crate) const BONE_ORDER: [BoneTag; BONE_COUNT] = [
    BoneTag::Root,
    BoneTag::Torso,
    BoneTag::Head,
    BoneTag::Eye,
    BoneTag::Horn,
    BoneTag::ArmL,
    BoneTag::ArmR,
    BoneTag::WingL,
    BoneTag::WingR,
    BoneTag::LegL,
    BoneTag::LegR,
    BoneTag::Tail,
    BoneTag::Weapon,
];

pub(crate) fn bone_index(tag: BoneTag) -> usize {
    match tag {
        BoneTag::Root => 0,
        BoneTag::Torso => 1,
        BoneTag::Head => 2,
        BoneTag::Eye => 3,
        BoneTag::Horn => 4,
        BoneTag::ArmL => 5,
        BoneTag::ArmR => 6,
        BoneTag::WingL => 7,
        BoneTag::WingR => 8,
        BoneTag::LegL => 9,
        BoneTag::LegR => 10,
        BoneTag::Tail => 11,
        BoneTag::Weapon => 12,
    }
}

fn parent_for_bone(tag: BoneTag, has_arm_r: bool) -> Option<BoneTag> {
    match tag {
        BoneTag::Root => None,
        BoneTag::Torso => Some(BoneTag::Root),
        BoneTag::Head => Some(BoneTag::Torso),
        BoneTag::Eye | BoneTag::Horn => Some(BoneTag::Head),
        BoneTag::ArmL
        | BoneTag::ArmR
        | BoneTag::WingL
        | BoneTag::WingR
        | BoneTag::LegL
        | BoneTag::LegR
        | BoneTag::Tail => Some(BoneTag::Torso),
        BoneTag::Weapon => Some(if has_arm_r {
            BoneTag::ArmR
        } else {
            BoneTag::Torso
        }),
    }
}

fn combined_aabb(parts: &[&PartMesh]) -> Option<(Vec3, Vec3)> {
    let mut iter = parts.iter();
    let first = iter.next()?;
    let (mut min, mut max) = aabb_of(&first.vertices);
    for p in iter {
        let (p_min, p_max) = aabb_of(&p.vertices);
        min = min.min(p_min);
        max = max.max(p_max);
    }
    Some((min, max))
}

fn compute_bone_pivot(
    tag: BoneTag,
    parts: &[&PartMesh],
    torso_center: Vec3,
    arm_r_grip: Option<Vec3>,
) -> Vec3 {
    if let Some(override_pivot) = parts.iter().find_map(|p| p.pivot_override) {
        return override_pivot;
    }

    let Some((min, max)) = combined_aabb(parts) else {
        return Vec3::ZERO;
    };
    let c = (min + max) * 0.5;

    match tag {
        BoneTag::Root => Vec3::ZERO,
        BoneTag::Torso => c,
        BoneTag::Head => Vec3::new(c.x, min.y, c.z),
        BoneTag::ArmL | BoneTag::ArmR => {
            // Anchor shoulder at the inner edge nearest torso so shields/gauntlets don't pull the joint outward.
            let inner_x = torso_center.x.clamp(min.x, max.x);
            Vec3::new(inner_x, max.y, c.z)
        }
        BoneTag::WingL | BoneTag::WingR => {
            let inner_x = torso_center.x.clamp(min.x, max.x);
            Vec3::new(inner_x, c.y, c.z)
        }
        BoneTag::LegL | BoneTag::LegR => Vec3::new(c.x, max.y, c.z),
        BoneTag::Tail => {
            let attach_z = if (min.z - torso_center.z).abs() < (max.z - torso_center.z).abs() {
                min.z
            } else {
                max.z
            };
            Vec3::new(c.x, c.y, attach_z)
        }
        BoneTag::Weapon => match arm_r_grip {
            Some(grip) => grip.clamp(min, max),
            None => c,
        },
        BoneTag::Eye | BoneTag::Horn => c,
    }
}

fn compute_quad_limb_pivot(parts: &[&PartMesh]) -> Option<Vec3> {
    if parts.is_empty() {
        return None;
    }
    if let Some(override_pivot) = parts.iter().find_map(|p| p.pivot_override) {
        return Some(override_pivot);
    }
    let (min, max) = combined_aabb(parts)?;
    let c = (min + max) * 0.5;
    Some(Vec3::new(c.x, max.y, c.z))
}

pub fn build_rig(archetype: Archetype, mesh: &MonsterMesh) -> MonsterRig {
    let has_arm_r = mesh.parts.iter().any(|p| p.bone == BoneTag::ArmR);

    let torso_parts: Vec<&PartMesh> = mesh
        .parts
        .iter()
        .filter(|p| p.bone == BoneTag::Torso)
        .collect();
    let torso_center = combined_aabb(&torso_parts)
        .map(|(min, max)| (min + max) * 0.5)
        .unwrap_or(Vec3::ZERO);

    let arm_r_parts: Vec<&PartMesh> = mesh
        .parts
        .iter()
        .filter(|p| p.bone == BoneTag::ArmR)
        .collect();
    let arm_r_grip = combined_aabb(&arm_r_parts).map(|(min, max)| {
        let c = (min + max) * 0.5;
        Vec3::new(c.x, min.y + (max.y - min.y) * 0.15, c.z)
    });

    let mut bones = Vec::with_capacity(BONE_COUNT);
    for tag in BONE_ORDER {
        let bone_parts: Vec<&PartMesh> = mesh.parts.iter().filter(|p| p.bone == tag).collect();
        let pivot = compute_bone_pivot(tag, &bone_parts, torso_center, arm_r_grip);
        bones.push(RigBone {
            tag,
            parent: parent_for_bone(tag, has_arm_r),
            pivot,
        });
    }

    let mut part_bones = Vec::with_capacity(mesh.parts.len());
    for (part_index, part) in mesh.parts.iter().enumerate() {
        let (p_min, p_max) = aabb_of(&part.vertices);
        let p_center = (p_min + p_max) * 0.5;
        let is_front_leg = match part.bone {
            BoneTag::LegL | BoneTag::LegR => p_center.z >= torso_center.z,
            BoneTag::Root
            | BoneTag::Torso
            | BoneTag::Head
            | BoneTag::ArmL
            | BoneTag::ArmR
            | BoneTag::WingL
            | BoneTag::WingR
            | BoneTag::Tail
            | BoneTag::Eye
            | BoneTag::Horn
            | BoneTag::Weapon => false,
        };
        part_bones.push(PartAttachment {
            part_index,
            bone: part.bone,
            is_front_leg,
        });
    }

    // Invariant: quadruped multi-part limbs (e.g. leg + paw) share one hip/shoulder pivot
    // per (side, front/back) group so distal parts stay rigidly attached under rotation.
    let mut quad_limb_pivots = [None; 4];
    if archetype == Archetype::Quadruped {
        for (slot, (bone, is_front)) in [
            (BoneTag::LegL, true),
            (BoneTag::LegL, false),
            (BoneTag::LegR, true),
            (BoneTag::LegR, false),
        ]
        .into_iter()
        .enumerate()
        {
            let group_parts: Vec<&PartMesh> = part_bones
                .iter()
                .filter(|pb| pb.bone == bone && pb.is_front_leg == is_front)
                .map(|pb| &mesh.parts[pb.part_index])
                .collect();
            quad_limb_pivots[slot] = compute_quad_limb_pivot(&group_parts);
        }
    }

    let leg_pivots = part_bones
        .iter()
        .map(|pb| match (archetype, pb.bone, pb.is_front_leg) {
            (Archetype::Quadruped, BoneTag::LegL, true) => quad_limb_pivots[0],
            (Archetype::Quadruped, BoneTag::LegL, false) => quad_limb_pivots[1],
            (Archetype::Quadruped, BoneTag::LegR, true) => quad_limb_pivots[2],
            (Archetype::Quadruped, BoneTag::LegR, false) => quad_limb_pivots[3],
            _ => None,
        })
        .collect();

    MonsterRig {
        archetype,
        bones,
        part_bones,
        leg_pivots,
    }
}
