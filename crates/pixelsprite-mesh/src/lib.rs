pub mod mirror;
pub mod primitives;

use std::collections::BTreeMap;

use glam::Vec3;
use pixelsprite_core::{
    parse_hex_color, validate_spec, BoneTag, CoreError, MaterialFinish, MonsterSpec, OutlineMode,
};
use thiserror::Error;

pub use mirror::{expand_mirror_bone, mirror_euler_deg};

#[derive(Debug, Error)]
pub enum MeshError {
    #[error(transparent)]
    Core(#[from] CoreError),

    #[error("unknown material '{0}'")]
    UnknownMaterial(String),

    #[error("mesh index limit exceeded: {0}")]
    IndexOverflow(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub pos: Vec3,
    pub normal: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Triangle {
    pub indices: [u32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartMesh {
    pub part_id: u16,
    pub name: String,
    pub bone: BoneTag,
    pub material_id: u16,
    pub outline: OutlineMode,
    pub finish: MaterialFinish,
    pub emissive: bool,
    pub pivot_override: Option<Vec3>,
    pub vertices: Vec<Vertex>,
    pub triangles: Vec<Triangle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialEntry {
    pub id: u16,
    pub name: String,
    pub base_rgb: [u8; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonsterMesh {
    pub parts: Vec<PartMesh>,
    pub materials: Vec<MaterialEntry>,
}

pub fn aabb_of(vertices: &[Vertex]) -> (Vec3, Vec3) {
    let Some(first) = vertices.first() else {
        return (Vec3::ZERO, Vec3::ZERO);
    };
    let mut min = first.pos;
    let mut max = first.pos;
    for v in &vertices[1..] {
        min = min.min(v.pos);
        max = max.max(v.pos);
    }
    (min, max)
}

pub fn build_monster_mesh(spec: &MonsterSpec) -> Result<MonsterMesh, MeshError> {
    validate_spec(spec)?;

    let mut materials = Vec::with_capacity(spec.palette_groups.len());
    let mut material_ids = BTreeMap::new();
    for (idx, (name, hex)) in spec.palette_groups.iter().enumerate() {
        let id = u16::try_from(idx)
            .map_err(|_| MeshError::IndexOverflow(format!("material count {idx}")))?;
        let base_rgb = parse_hex_color(hex)?;
        material_ids.insert(name.as_str(), id);
        materials.push(MaterialEntry {
            id,
            name: name.clone(),
            base_rgb,
        });
    }

    let mut parts = Vec::with_capacity(spec.parts.len());
    for part in &spec.parts {
        let material_id = material_ids
            .get(part.mat.as_str())
            .copied()
            .ok_or_else(|| MeshError::UnknownMaterial(part.mat.clone()))?;

        let finish = spec
            .material_finishes
            .get(&part.mat)
            .copied()
            .unwrap_or_default();

        let part_id = u16::try_from(parts.len())
            .map_err(|_| MeshError::IndexOverflow(format!("part count {}", parts.len())))?;
        let (vertices, triangles) = primitives::generate_transformed_primitive(
            part.shape, part.pos, part.rot, part.size, part.taper, part.bend,
        );
        parts.push(PartMesh {
            part_id,
            name: part.id.clone(),
            bone: part.bone,
            material_id,
            outline: part.outline,
            finish,
            emissive: part.emissive,
            pivot_override: part.pivot_override.map(Vec3::from_array),
            vertices,
            triangles,
        });

        if part.mirror_x {
            let mirror_part_id = u16::try_from(parts.len())
                .map_err(|_| MeshError::IndexOverflow(format!("part count {}", parts.len())))?;
            let mirrored_pos = [-part.pos[0], part.pos[1], part.pos[2]];
            let mirrored_rot = mirror_euler_deg(part.rot);
            let mirrored_bone = expand_mirror_bone(part.bone);
            let mirrored_pivot = part.pivot_override.map(|p| Vec3::new(-p[0], p[1], p[2]));
            let (m_vertices, m_triangles) = primitives::generate_transformed_primitive(
                part.shape,
                mirrored_pos,
                mirrored_rot,
                part.size,
                part.taper,
                part.bend,
            );
            parts.push(PartMesh {
                part_id: mirror_part_id,
                name: format!("{}_mirror", part.id),
                bone: mirrored_bone,
                material_id,
                outline: part.outline,
                finish,
                emissive: part.emissive,
                pivot_override: mirrored_pivot,
                vertices: m_vertices,
                triangles: m_triangles,
            });
        }
    }

    Ok(MonsterMesh { parts, materials })
}
