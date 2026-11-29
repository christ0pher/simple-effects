//! Drawing mesh particles (spec `docs/spec.md` SFX-195): an emitter whose appearance has a
//! [`ParticleMesh`] draws with [`MeshParticleMaterial`] over a mesh of copies of its shape's
//! mesh, one per particle ([`replicate`]); `mesh_particle.wesl` places each copy as
//! `simple_effects::mesh_particle::mesh_vertex` does.

use crate::compat::{
    AlphaMode, AsBindGroup, Indices, Material, MaterialPipeline, MaterialPipelineKey, Mesh,
    MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, RenderAssetUsages,
    RenderPipelineDescriptor, ShaderBuffer, ShaderRef, ShaderType, SpecializedMeshPipelineError,
    VertexAttributeValues, VertexFormat,
};
use crate::material::ParticleParams;
use bevy::prelude::*;
use simple_effects::mesh_particle::SHARD_HALF_WIDTH;
use simple_effects::{MeshOrient, MeshShape, ParticleMesh};
use std::collections::BTreeMap;

/// The mesh particles' shader: the vertex stage and the fragment.
pub const MESH_PARTICLE_SHADER: &str = "embedded://bevy_simple_effects/mesh_particle.wesl";

/// Each vertex's copy (particle) index in a mesh of copies (SFX-195).
pub const ATTRIBUTE_PARTICLE_INDEX: MeshVertexAttribute =
    MeshVertexAttribute::new("ParticleIndex", 0x5345_3463_0001, VertexFormat::Uint32);

/// The mesh's numbers (binding 92). Mirrors `MeshParams` in `mesh_particle.wesl`.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType, Reflect)]
#[reflect(Debug, Default, PartialEq)]
pub struct MeshParams {
    pub scale: Vec3,
    /// `0` tumble, `1` along the velocity, `2` upright.
    pub orient: u32,
    pub roughness: f32,
    pub metallic: f32,
    pub emissive: f32,
    /// `1`: opaque.
    pub opaque: u32,
    /// SFX-197: each particle's own proportions and shade.
    pub scale_jitter: f32,
    pub shade_jitter: f32,
    /// SFX-198: `1` with a rock surface, its grain, contrast and bumps.
    pub rock: u32,
    pub rock_scale: f32,
    pub rock_contrast: f32,
    pub rock_bumps: f32,
}

impl MeshParams {
    /// The numbers of `mesh`.
    pub fn of(mesh: &ParticleMesh) -> Self {
        MeshParams {
            scale: Vec3::from_array(mesh.scale.to_array()),
            orient: match mesh.orient {
                MeshOrient::Tumble => 0,
                MeshOrient::Velocity => 1,
                MeshOrient::Upright => 2,
            },
            roughness: mesh.roughness,
            metallic: mesh.metallic,
            emissive: mesh.emissive,
            opaque: u32::from(mesh.opaque),
            scale_jitter: mesh.scale_jitter,
            shade_jitter: mesh.shade_jitter,
            rock: u32::from(mesh.rock.is_some()),
            rock_scale: mesh.rock.map_or(0.0, |r| r.scale),
            rock_contrast: mesh.rock.map_or(0.0, |r| r.contrast),
            rock_bumps: mesh.rock.map_or(0.0, |r| r.bumps),
        }
    }
}

/// The material of a mesh emitter's draw (SFX-195): its particles (binding 90) and parameters
/// (binding 91) as the particle base's, and the mesh's numbers (binding 92); lit by Bevy's PBR
/// lighting; opaque (writing depth) or blended.
#[derive(Asset, AsBindGroup, Debug, Clone, Reflect)]
#[reflect(Debug)]
pub struct MeshParticleMaterial {
    #[storage(90, read_only)]
    pub particles: Handle<ShaderBuffer>,
    #[uniform(91)]
    pub params: ParticleParams,
    #[uniform(92)]
    pub mesh: MeshParams,
    pub alpha_mode: AlphaMode,
    /// The draw order among transparent draws (as `ParticleBase::order`, SFX-127, SFX-155).
    pub order: f32,
}

impl Material for MeshParticleMaterial {
    fn vertex_shader() -> ShaderRef {
        MESH_PARTICLE_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        MESH_PARTICLE_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.alpha_mode
    }

    fn depth_bias(&self) -> f32 {
        self.order
    }

    /// Not in the depth prepass (the prepass's vertex stage would not place the copies).
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// Positions, normals and copy indices at locations 0, 1 and 2; back faces culled.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            ATTRIBUTE_PARTICLE_INDEX.at_shader_location(2),
        ])?];
        Ok(())
    }
}

/// A flat-shaded mesh of `triangles` (each face its own vertices and normal).
fn flat(triangles: &[[Vec3; 3]]) -> Mesh {
    let mut positions = Vec::with_capacity(triangles.len() * 3);
    let mut normals = Vec::with_capacity(triangles.len() * 3);
    for t in triangles {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        for v in t {
            positions.push(v.to_array());
            normals.push(n.to_array());
        }
    }
    let indices = (0..positions.len() as u32).collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

/// A built-in shape's mesh (SFX-193, SFX-195); `None` for an asset. Counter-clockwise faces
/// seen from outside.
pub fn builtin_mesh(shape: MeshShape) -> Option<Mesh> {
    match shape {
        MeshShape::Cube => Some(Cuboid::new(1.0, 1.0, 1.0).mesh().build()),
        MeshShape::Sphere => Sphere::new(0.5).mesh().ico(2).ok(),
        MeshShape::Tetrahedron => {
            let [a, b, c, d] = [
                Vec3::new(0.5, 0.5, 0.5),
                Vec3::new(-0.5, -0.5, 0.5),
                Vec3::new(-0.5, 0.5, -0.5),
                Vec3::new(0.5, -0.5, -0.5),
            ];
            Some(flat(&[[a, b, d], [a, c, b], [a, d, c], [b, c, d]]))
        }
        MeshShape::Shard => {
            let w = SHARD_HALF_WIDTH;
            let (top, bottom) = (Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, -0.5, 0.0));
            let ring = [
                Vec3::new(w, 0.0, 0.0),
                Vec3::new(0.0, 0.0, -w),
                Vec3::new(-w, 0.0, 0.0),
                Vec3::new(0.0, 0.0, w),
            ];
            let mut faces = Vec::with_capacity(8);
            for k in 0..4 {
                let (p, q) = (ring[k], ring[(k + 1) % 4]);
                faces.push([p, q, top]);
                faces.push([q, p, bottom]);
            }
            Some(flat(&faces))
        }
        MeshShape::Asset => None,
    }
}

/// The most vertices a mesh of copies holds (SFX-195): 2²² (about 117 MB of positions, normals
/// and indices on the GPU).
pub const MAX_COPIED_VERTICES: u64 = 1 << 22;

/// How many copies of a mesh of `vertices` vertices are made for `copies` particles (SFX-195):
/// all of them while the copies hold at most [`MAX_COPIED_VERTICES`] vertices, else as many as
/// fit (at least one); the particles past them are not drawn.
pub fn copies_within(vertices: usize, copies: u32) -> u32 {
    let per = (vertices as u64).max(1);
    copies.min((MAX_COPIED_VERTICES / per).clamp(1, u64::from(u32::MAX)) as u32)
}

/// `copies` copies of `source` in one mesh (SFX-195): its positions and normals repeated, each
/// copy's vertices with its index in [`ATTRIBUTE_PARTICLE_INDEX`], the indices (or, without
/// any, the vertices in order) offset per copy. The reason when `source` is not a triangle list
/// with `Float32x3` positions and normals.
pub fn replicate(source: &Mesh, copies: u32) -> Result<Mesh, String> {
    if source.primitive_topology() != PrimitiveTopology::TriangleList {
        return Err("not a triangle list".into());
    }
    // A mesh kept only in the render world cannot be read.
    let Ok(Some(VertexAttributeValues::Float32x3(positions))) =
        source.try_attribute_option(Mesh::ATTRIBUTE_POSITION)
    else {
        return Err("no Float32x3 positions in the main world".into());
    };
    let Ok(Some(VertexAttributeValues::Float32x3(normals))) =
        source.try_attribute_option(Mesh::ATTRIBUTE_NORMAL)
    else {
        return Err("no Float32x3 normals in the main world".into());
    };
    let n = positions.len();
    if (n as u64).saturating_mul(u64::from(copies)) > MAX_COPIED_VERTICES.max(n as u64) {
        return Err(format!(
            "{copies} copies of {n} vertices are more than {MAX_COPIED_VERTICES}"
        ));
    }
    let indices: Vec<u32> = match source.try_indices_option().map_err(|e| e.to_string())? {
        Some(i) => i.iter().map(|k| k as u32).collect(),
        None => (0..n as u32).collect(),
    };
    let total = n * copies as usize;
    let mut out_positions = Vec::with_capacity(total);
    let mut out_normals = Vec::with_capacity(total);
    let mut out_index = Vec::with_capacity(total);
    let mut out_indices = Vec::with_capacity(indices.len() * copies as usize);
    for c in 0..copies {
        out_positions.extend_from_slice(positions);
        out_normals.extend_from_slice(normals);
        out_index.extend(std::iter::repeat_n(c, n));
        let base = c * n as u32;
        out_indices.extend(indices.iter().map(|k| base + k));
    }
    Ok(Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, out_positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, out_normals)
    .with_inserted_attribute(ATTRIBUTE_PARTICLE_INDEX, out_index)
    .with_inserted_indices(Indices::U32(out_indices)))
}

/// The mesh a mesh draw copies (SFX-195): a built-in shape's or the loaded asset's.
#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
pub struct MeshSource(pub Handle<Mesh>);

/// The built-in shapes' meshes, made once, and the meshes of copies, one per (source mesh,
/// copies).
#[derive(Resource, Default)]
pub(crate) struct ParticleMeshes {
    builtin: BTreeMap<u8, Handle<Mesh>>,
    copies: BTreeMap<(AssetId<Mesh>, u32), Handle<Mesh>>,
    /// Sources that cannot be copied (warned about once, until they change).
    failed: std::collections::BTreeSet<AssetId<Mesh>>,
}

impl ParticleMeshes {
    /// The source mesh of `mesh`: a built-in shape's, or `path` through the asset server.
    pub(crate) fn source(
        &mut self,
        mesh: &ParticleMesh,
        meshes: &mut Assets<Mesh>,
        server: Option<&AssetServer>,
    ) -> Option<Handle<Mesh>> {
        let key = mesh.shape.index() as u8;
        if let Some(h) = self.builtin.get(&key) {
            return Some(h.clone());
        }
        match builtin_mesh(mesh.shape) {
            Some(m) => {
                let h = meshes.add(m);
                self.builtin.insert(key, h.clone());
                Some(h)
            }
            None if mesh.path.is_empty() => {
                warn!("bevy_simple_effects: an asset mesh particle without a path draws nothing");
                None
            }
            None => server.map(|s| s.load::<Mesh>(mesh.path.clone())),
        }
    }

    /// `copies` copies of `source`, once it is loaded; `None` before (or when it cannot be
    /// copied, with a warning).
    pub(crate) fn copies(
        &mut self,
        source: &Handle<Mesh>,
        copies: u32,
        meshes: &mut Assets<Mesh>,
    ) -> Option<Handle<Mesh>> {
        let mesh = meshes.get(source)?;
        // Its vertices (none readable: `replicate` says why).
        let vertices = match mesh.try_attribute_option(Mesh::ATTRIBUTE_POSITION) {
            Ok(Some(p)) => p.len(),
            _ => 0,
        };
        let copies = copies_within(vertices, copies);
        let key = (source.id(), copies);
        if let Some(h) = self.copies.get(&key) {
            return Some(h.clone());
        }
        if self.failed.contains(&source.id()) {
            return None;
        }
        let mesh = meshes.get(source)?;
        match replicate(mesh, copies) {
            Ok(m) => {
                let h = meshes.add(m);
                self.copies.insert(key, h.clone());
                Some(h)
            }
            Err(why) => {
                self.failed.insert(source.id());
                warn!("bevy_simple_effects: a particle mesh cannot be drawn: {why}");
                None
            }
        }
    }

    /// Forgets the copies of `source` (it changed).
    pub(crate) fn forget(&mut self, source: AssetId<Mesh>) {
        self.copies.retain(|(id, _), _| *id != source);
        self.failed.remove(&source);
    }
}
