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
use simple_effects::{MeshOrient, MeshShape, ParticleMesh, Surface};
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
    /// `0` tumble, `1` along the velocity, `2` upright, `3` toward the camera.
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
    /// SFX-332: `1` with a displacement, its numbers.
    pub displace: u32,
    pub displace_amount: f32,
    pub displace_end: f32,
    pub displace_scale: f32,
    pub displace_pan: Vec3,
    pub displace_octaves: u32,
    /// `1`: each particle its own pattern.
    pub displace_seeded: u32,
    /// SFX-338: `1` with a volume (drawn by a shaded mesh), its numbers.
    pub volume: u32,
    pub volume_steps: u32,
    pub volume_density: f32,
    pub volume_scale: f32,
    pub volume_pan: Vec3,
    pub volume_octaves: u32,
    pub volume_coverage: f32,
    pub volume_end: f32,
    pub volume_edge: f32,
    pub volume_lod: f32,
    /// `1`: each particle its own pattern.
    pub volume_seeded: u32,
    /// The share of half the particle's narrowest axis its ball fills
    /// (`simple_effects::volume::hold`).
    pub volume_hold: f32,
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
                MeshOrient::Camera => 3,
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
            displace: u32::from(mesh.displace.is_some()),
            displace_amount: mesh.displace.map_or(0.0, |d| d.amount),
            displace_end: mesh.displace.map_or(1.0, |d| d.end),
            displace_scale: mesh.displace.map_or(0.0, |d| d.scale),
            displace_pan: Vec3::from_array(mesh.displace.map_or([0.0; 3], |d| d.pan.to_array())),
            displace_octaves: mesh.displace.map_or(1, |d| d.octaves.clamp(1, 4)),
            displace_seeded: u32::from(mesh.displace.is_some_and(|d| d.seeded)),
            volume: u32::from(mesh.volume.is_some()),
            volume_steps: mesh.volume.map_or(1, |v| v.steps.clamp(1, 64)),
            volume_density: mesh.volume.map_or(0.0, |v| v.density),
            volume_scale: mesh.volume.map_or(0.0, |v| v.scale),
            volume_pan: Vec3::from_array(mesh.volume.map_or([0.0; 3], |v| v.pan.to_array())),
            volume_octaves: mesh.volume.map_or(1, |v| v.octaves.clamp(1, 4)),
            volume_coverage: mesh.volume.map_or(0.0, |v| v.coverage),
            volume_end: mesh.volume.map_or(1.0, |v| v.end),
            volume_edge: mesh.volume.map_or(0.0, |v| v.edge),
            volume_lod: mesh.volume.map_or(0.0, |v| v.lod),
            volume_seeded: u32::from(mesh.volume.is_some_and(|v| v.seeded)),
            volume_hold: if mesh.volume.is_some() {
                simple_effects::volume::hold(mesh)
            } else {
                0.0
            },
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

    /// Positions, normals, copy indices and UVs at locations 0 to 3; back faces culled.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![copy_layout(layout)?];
        Ok(())
    }
}

/// The vertex layout of a mesh of copies (SFX-195, SFX-326): positions, normals, copy indices
/// and UVs at locations 0 to 3.
pub(crate) fn copy_layout(
    layout: &MeshVertexBufferLayoutRef,
) -> Result<crate::compat::VertexBufferLayout, SpecializedMeshPipelineError> {
    Ok(layout.0.get_layout(&[
        Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
        Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
        ATTRIBUTE_PARTICLE_INDEX.at_shader_location(2),
        Mesh::ATTRIBUTE_UV_0.at_shader_location(3),
    ])?)
}

/// The shaded mesh particles' fragment (SFX-326).
pub const SHADE_MESH_SHADER: &str = "embedded://bevy_simple_effects/shade_mesh.wesl";

/// The material of a mesh emitter with a shade stack (SFX-326): the stack's uniform (binding 0,
/// as [`crate::looks::ShadeMaterial`]'s), the particles and their parameters (90, 91) and the
/// mesh's numbers (92); placed as [`MeshParticleMaterial`] places its copies, drawn unlit by
/// the stack, both sides, blended as the emitter's blend (never opaque).
#[derive(Asset, AsBindGroup, Debug, Clone, Reflect)]
#[reflect(Debug)]
pub struct ShadeMeshMaterial {
    #[uniform(0)]
    pub shade: crate::looks::ShadeUniform,
    #[storage(90, read_only)]
    pub particles: Handle<ShaderBuffer>,
    #[uniform(91)]
    pub params: ParticleParams,
    #[uniform(92)]
    pub mesh: MeshParams,
    pub alpha_mode: AlphaMode,
    /// The draw order among transparent draws (as `ParticleBase::order`).
    pub order: f32,
}

impl Material for ShadeMeshMaterial {
    fn vertex_shader() -> ShaderRef {
        MESH_PARTICLE_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADE_MESH_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.alpha_mode
    }

    fn depth_bias(&self) -> f32 {
        self.order
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// As [`MeshParticleMaterial`]'s, with both sides drawn.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![copy_layout(layout)?];
        descriptor.primitive.cull_mode = None;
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

/// A surface's mesh (SFX-324): `simple_effects::surface::build`'s positions, normals, UVs and
/// triangles.
pub fn surface_mesh(shape: MeshShape, surface: &Surface) -> Option<Mesh> {
    let m = simple_effects::surface::build(shape, surface)?;
    let v3 = |v: &[simple_effects::glam::Vec3]| v.iter().map(|p| p.to_array()).collect::<Vec<_>>();
    let uvs: Vec<[f32; 2]> = m.uvs.iter().map(|p| p.to_array()).collect();
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, v3(&m.positions))
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, v3(&m.normals))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(m.indices)),
    )
}

/// A built-in shape's mesh (SFX-193, SFX-195); `None` for an asset. Counter-clockwise faces
/// seen from outside. A surface shape (SFX-324) is made with its default numbers (see
/// [`surface_mesh`]).
pub fn builtin_mesh(shape: MeshShape) -> Option<Mesh> {
    if simple_effects::surface::is_surface(shape) {
        return surface_mesh(shape, &Surface::default());
    }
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
        _ => None,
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
    // SFX-326: its UVs, or zeros for a mesh without them.
    let uvs = match source.try_attribute_option(Mesh::ATTRIBUTE_UV_0) {
        Ok(Some(VertexAttributeValues::Float32x2(uvs))) if uvs.len() == positions.len() => {
            uvs.clone()
        }
        _ => vec![[0.0, 0.0]; positions.len()],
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
    let mut out_uvs = Vec::with_capacity(total);
    let mut out_indices = Vec::with_capacity(indices.len() * copies as usize);
    for c in 0..copies {
        out_positions.extend_from_slice(positions);
        out_normals.extend_from_slice(normals);
        out_uvs.extend_from_slice(&uvs);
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
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, out_uvs)
    .with_inserted_indices(Indices::U32(out_indices)))
}

/// The mesh a mesh draw copies (SFX-195): a built-in shape's or the loaded asset's.
#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
pub struct MeshSource(pub Handle<Mesh>);

/// What makes a surface's mesh differ (SFX-324): its numbers' bits; zeros for other shapes.
pub(crate) fn surface_key(mesh: &ParticleMesh) -> [u32; 5] {
    if !simple_effects::surface::is_surface(mesh.shape) {
        return [0; 5];
    }
    let s = mesh.surface.clamped();
    [
        s.segments,
        s.rings,
        s.inner.to_bits(),
        s.sweep.to_bits(),
        s.taper.to_bits(),
    ]
}

/// The built-in shapes' meshes, made once, and the meshes of copies, one per (source mesh,
/// copies).
#[derive(Resource, Default)]
pub(crate) struct ParticleMeshes {
    /// The four solid shapes' meshes, by shape index, kept.
    builtin: BTreeMap<u8, Handle<Mesh>>,
    /// The surfaces' meshes by shape index and numbers' bits (SFX-324): held only by the draws
    /// that copy them (their `MeshSource`), so one no draw uses any more is dropped (and
    /// forgotten here with its copies) instead of every number a slider passed through staying.
    surfaces: BTreeMap<(u8, [u32; 5]), AssetId<Mesh>>,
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
        let shape = mesh.shape.index() as u8;
        if simple_effects::surface::is_surface(mesh.shape) {
            let key = (shape, surface_key(mesh));
            if let Some(h) = self
                .surfaces
                .get(&key)
                .and_then(|id| meshes.get_strong_handle(*id))
            {
                return Some(h);
            }
            let h = meshes.add(surface_mesh(mesh.shape, &mesh.surface)?);
            self.surfaces.insert(key, h.id());
            return Some(h);
        }
        if let Some(h) = self.builtin.get(&shape) {
            return Some(h.clone());
        }
        match builtin_mesh(mesh.shape) {
            Some(m) => {
                let h = meshes.add(m);
                self.builtin.insert(shape, h.clone());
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

    /// Forgets the copies of `source` (it changed, or no draw uses it), and a surface whose
    /// mesh it was.
    pub(crate) fn forget(&mut self, source: AssetId<Mesh>) {
        self.copies.retain(|(id, _), _| *id != source);
        self.surfaces.retain(|_, id| *id != source);
        self.failed.remove(&source);
    }
}
