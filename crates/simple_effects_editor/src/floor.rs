//! The textured floor's shell (spec docs/spec.md SFX-204..SFX-207): loads a texture set's maps
//! through the `editor_textures://` asset source (CPU copies only), prepares them on Bevy's
//! async compute pool with the core's functions (`model::floor`: downscaled, mip chains,
//! roughness and metal packed, the uneven floor's mesh) and shows the floor in the lit scenes
//! in place of their flat floors.

use crate::SceneView;
use crate::model::floor::{
    self, FloorMesh, FloorShape, MAX_SIDE, Pixels, TextureSet, mip_chain, pack_metallic_roughness,
    to_rgba8,
};
use bevy::asset::RenderAssetUsages;
use bevy::asset::io::AssetSourceBuilder;
use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, UntypedAssetId};
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use std::path::Path;
use std::sync::Arc;

/// The asset source of the textures folder: `editor_textures://SET/NAME_diff_2k.jpg`.
pub const TEXTURES_SOURCE: &str = "editor_textures";

/// The height map's largest side for the floor's heights (it is sampled, never drawn).
const HEIGHT_SIDE: u32 = 1024;

/// An EXR map's texels (SFX-204): Bevy's own EXR loader reads only RGB images, texture sets
/// keep roughness, metal and height as one-channel EXRs.
#[derive(Asset, TypePath, Debug, Clone)]
pub struct ExrMap(pub Pixels);

/// Reads any EXR's first layer into an [`ExrMap`]: red, green and blue (and alpha) when it has
/// them, else its one channel (`Y` or any name) as grey. It names no extensions, so Bevy's own
/// EXR loader stays the one for images; the floor asks for an `ExrMap` by type.
#[derive(Default, TypePath)]
pub struct ExrMapLoader;

impl AssetLoader for ExrMapLoader {
    type Asset = ExrMap;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<ExrMap, std::io::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        decode_exr(&bytes)
            .map(ExrMap)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
}

/// An EXR file's first layer as linear RGBA (SFX-204): its `R`, `G`, `B` (`A`) channels, or
/// its first channel as grey when it has no colour.
pub fn decode_exr(bytes: &[u8]) -> Result<Pixels, String> {
    use exr::prelude::*;
    let image = read()
        .no_deep_data()
        .largest_resolution_level()
        .all_channels()
        .first_valid_layer()
        .all_attributes()
        .from_buffered(std::io::Cursor::new(bytes))
        .map_err(|e| e.to_string())?;
    let layer = &image.layer_data;
    let (w, h) = (layer.size.width(), layer.size.height());
    let channels = &layer.channel_data.list;
    if channels.iter().any(|c| c.sample_data.len() != w * h) {
        return Err("subsampled channels are not read".into());
    }
    // A channel by its name, also behind a layer's prefix (`layer.R`).
    let base = |c: &AnyChannel<FlatSamples>| {
        let name = c.name.to_string();
        name.rsplit('.').next().unwrap_or("").to_ascii_uppercase()
    };
    let find = |name: &str| {
        channels
            .iter()
            .find(|c| base(c) == name)
            .map(|c| &c.sample_data)
    };
    // Without colour: the first channel that is no alpha.
    let first = channels
        .iter()
        .find(|c| base(c) != "A")
        .or(channels.first())
        .map(|c| &c.sample_data)
        .ok_or("no channels")?;
    let grey = find("Y").unwrap_or(first);
    let r = find("R").unwrap_or(grey);
    let g = find("G").unwrap_or(grey);
    let b = find("B").unwrap_or(grey);
    let a = find("A");
    let data = (0..w * h)
        .map(|i| {
            [
                r.value_by_flat_index(i).to_f32(),
                g.value_by_flat_index(i).to_f32(),
                b.value_by_flat_index(i).to_f32(),
                a.map_or(1.0, |a| a.value_by_flat_index(i).to_f32()),
            ]
        })
        .collect();
    Ok(Pixels::new(w as u32, h as u32, data))
}

/// A map as loaded: an image from Bevy's loaders, or an EXR's texels.
#[derive(Debug, Clone)]
enum MapHandle {
    Image(Handle<Image>),
    Exr(Handle<ExrMap>),
}

impl MapHandle {
    fn id(&self) -> UntypedAssetId {
        match self {
            MapHandle::Image(h) => h.id().untyped(),
            MapHandle::Exr(h) => h.id().untyped(),
        }
    }
}

/// A loaded map, handed to the compute pool.
enum Loaded {
    Image(Image),
    Pixels(Pixels),
}

/// The scenes' floors: each shown in its scene, the flat one without a textured floor.
#[derive(Component, Debug, Clone, Copy)]
pub struct Floor {
    pub scene: SceneView,
    pub textured: bool,
}

/// The floor the core asks for (SFX-207): set by `Effect::ApplyFloor`.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct FloorRequest {
    pub set: Option<TextureSet>,
    pub tile: f32,
    pub relief: f32,
}

/// What a map is to the material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    BaseColor,
    Normal,
    Roughness,
    Metallic,
    Height,
    Arm,
    Ao,
}

impl Role {
    fn srgb(self) -> bool {
        self == Role::BaseColor
    }
}

/// A set's maps, made ready for the material on the compute pool.
struct Prepared {
    name: String,
    base: Vec<Pixels>,
    normal: Option<(Vec<Pixels>, bool)>,
    /// Roughness in green, metal in blue (an `arm` map as it is).
    metallic_roughness: Option<Vec<Pixels>>,
    ao: Option<Vec<Pixels>>,
    plan: floor::MaterialPlan,
    height: Option<Arc<Pixels>>,
    mesh: Mesh,
    shape: FloorShape,
}

/// The floor's progress: the request it builds, its maps' loads, the preparing task and the
/// built material's images.
#[derive(Resource, Default)]
pub struct FloorState {
    /// The request being built or shown.
    current: FloorRequest,
    loads: Vec<(Role, MapHandle)>,
    task: Option<Task<Result<Prepared, String>>>,
    mesh_task: Option<Task<(Mesh, FloorShape)>>,
    /// The tile and relief the shown mesh was built with.
    built: Option<FloorShape>,
    /// The shown set's height map, kept to rebuild the mesh for another tile or relief.
    height: Option<Arc<Pixels>>,
    material: Option<Handle<StandardMaterial>>,
    mesh: Option<Handle<Mesh>>,
    /// Frames the request has stayed the same (a slider's drag rebuilds once it rests).
    settled: u32,
}

impl FloorState {
    /// Whether a floor is still loading or being built (a `--frames` capture waits for it).
    pub fn busy(&self) -> bool {
        !self.loads.is_empty() || self.task.is_some() || self.mesh_task.is_some()
    }

    /// Whether a textured floor is shown.
    pub fn shown(&self) -> bool {
        self.current.set.is_some() && self.material.is_some() && !self.busy()
    }
}

/// The textures folder as an asset source; added before Bevy's `AssetPlugin` (SFX-204). Made
/// absolute: Bevy reads a relative source path from the executable's folder, the editor's
/// folders are the working directory's.
pub fn register_source(app: &mut App, dir: &Path) {
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    app.register_asset_source(
        TEXTURES_SOURCE,
        AssetSourceBuilder::platform_default(&dir.to_string_lossy(), None),
    );
}

fn shape(r: &FloorRequest) -> FloorShape {
    FloorShape {
        tile: r.tile,
        relief: r.relief,
        ..FloorShape::default()
    }
}

/// The floor's mesh with tangents for the normal map.
fn floor_mesh(m: FloorMesh) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.uvs)
    .with_inserted_indices(Indices::U32(m.indices));
    if let Err(e) = mesh.generate_tangents() {
        warn!("simple_effects_editor: the floor's tangents: {e}");
    }
    mesh
}

/// A loaded image's texels as linear RGBA (a base colour stored without sRGB, e.g. a 16-bit
/// PNG, decoded as sRGB), read at the first halving that fits `max_side` (each texel the
/// average of its block, sides rounded down as the core's halving), then made to fit by the
/// core (`Pixels::downscaled`).
fn pixels_of(image: &Image, max_side: u32, role: Role) -> Result<Pixels, String> {
    let (w, h) = (image.width(), image.height());
    if w == 0 || h == 0 {
        return Err("an empty image".into());
    }
    let format = image.texture_descriptor.format;
    let srgb_stored = role.srgb() && !format.is_srgb();
    let mut f = 1;
    while (w / f).max(1) > max_side || (h / f).max(1) > max_side {
        f *= 2;
    }
    let (ow, oh) = ((w / f).max(1), (h / f).max(1));
    let span = |i: u32, out: u32, len: u32| {
        let a = (i as u64 * len as u64 / out as u64) as u32;
        let b = ((i as u64 + 1) * len as u64 / out as u64) as u32;
        a..b.max(a + 1)
    };
    let mut data = Vec::with_capacity((ow * oh) as usize);
    for y in 0..oh {
        for x in 0..ow {
            let mut sum = [0.0f32; 4];
            let mut n = 0.0;
            for sy in span(y, oh, h) {
                for sx in span(x, ow, w) {
                    let c = image
                        .get_color_at(sx, sy)
                        .map_err(|e| format!("{e:?} ({format:?})"))?
                        .to_linear();
                    let mut t = [c.red, c.green, c.blue, c.alpha];
                    if srgb_stored {
                        for v in &mut t[..3] {
                            *v = floor::srgb_decode(*v);
                        }
                    }
                    for (s, v) in sum.iter_mut().zip(t) {
                        *s += v;
                    }
                    n += 1.0;
                }
            }
            data.push(sum.map(|s| s / n));
        }
    }
    Ok(Pixels::new(ow, oh, data).downscaled(max_side, role == Role::Normal))
}

/// The set's maps made ready (SFX-205) and its floor (SFX-206), off the main thread.
fn prepare(
    set: TextureSet,
    maps: Vec<(Role, Loaded)>,
    shape: FloorShape,
) -> Result<Prepared, String> {
    let get = |role: Role, side: u32| -> Result<Option<Pixels>, String> {
        maps.iter()
            .find(|(r, _)| *r == role)
            .map(|(_, map)| match map {
                Loaded::Image(image) => {
                    pixels_of(image, side, role).map_err(|e| format!("{role:?} map: {e}"))
                }
                Loaded::Pixels(p) => Ok(p.downscaled(side, role == Role::Normal)),
            })
            .transpose()
    };
    let plan = floor::material_plan(&set);
    let dx = set.normal.as_ref().is_some_and(|n| n.dx);
    let base = get(Role::BaseColor, MAX_SIDE)?.ok_or("no base colour map")?;
    let normal = get(Role::Normal, MAX_SIDE)?.map(|p| (mip_chain(p.normalised(), true), dx));
    let arm = get(Role::Arm, MAX_SIDE)?;
    let metallic_roughness = match plan.metallic_roughness {
        Some(floor::MetallicRoughness::Arm) => arm.clone(),
        Some(floor::MetallicRoughness::Packed) => pack_metallic_roughness(
            get(Role::Roughness, MAX_SIDE)?.as_ref(),
            get(Role::Metallic, MAX_SIDE)?.as_ref(),
        ),
        None => None,
    }
    .map(|p| mip_chain(p, false));
    let ao = match plan.occlusion {
        Some(floor::Occlusion::Ao) => get(Role::Ao, MAX_SIDE)?,
        Some(floor::Occlusion::Arm) => arm,
        None => None,
    }
    .map(|p| mip_chain(p, false));
    let height = get(Role::Height, HEIGHT_SIDE)?.map(Arc::new);
    let mesh = floor_mesh(floor::heightfield(height.as_deref(), shape));
    Ok(Prepared {
        name: set.name,
        base: mip_chain(base, false),
        normal,
        metallic_roughness,
        ao,
        plan,
        height,
        mesh,
        shape,
    })
}

/// A mip chain as one repeating, anisotropically filtered 8-bit image.
fn gpu_image(levels: &[Pixels], srgb: bool) -> Image {
    let mut data = Vec::new();
    for level in levels {
        data.extend(to_rgba8(level, srgb));
    }
    let (w, h) = (levels[0].width, levels[0].height);
    let format = if srgb {
        TextureFormat::Rgba8UnormSrgb
    } else {
        TextureFormat::Rgba8Unorm
    };
    let mut image = Image::new_uninit(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels.len() as u32;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    image
}

/// The set's maps to load, by role.
fn maps(set: &TextureSet) -> Vec<(Role, &Path)> {
    let mut maps = vec![(Role::BaseColor, set.base_color.as_path())];
    if let Some(n) = &set.normal {
        maps.push((Role::Normal, &n.path));
    }
    for (role, path) in [
        (Role::Roughness, &set.roughness),
        (Role::Metallic, &set.metallic),
        (Role::Height, &set.height),
        (Role::Arm, &set.arm),
        (Role::Ao, &set.ao),
    ] {
        if let Some(p) = path {
            maps.push((role, p));
        }
    }
    maps
}

/// Follows the request (SFX-207): loads a new set's maps, prepares them when all are loaded,
/// rebuilds the mesh for another tile or relief once the request rests, builds the material,
/// and reports a map that fails.
#[allow(clippy::too_many_arguments)]
pub fn build_floor(
    request: Res<FloorRequest>,
    mut state: ResMut<FloorState>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut exr_maps: ResMut<Assets<ExrMap>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut floors: Query<(&Floor, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>)>,
    mut actions: ResMut<crate::Actions>,
) {
    let state = &mut *state;
    if *request != state.current {
        state.settled = 0;
        let new_set = request.set != state.current.set;
        state.current = request.clone();
        if new_set {
            // A new set (or flat): drop the old one's images and work.
            state.loads.clear();
            state.task = None;
            state.mesh_task = None;
            state.height = None;
            state.material = None;
            state.mesh = None;
            state.built = None;
            if let Some(set) = &request.set {
                state.loads = maps(set)
                    .into_iter()
                    .map(|(role, path)| {
                        let srgb = role.srgb();
                        let source = format!(
                            "{TEXTURES_SOURCE}://{}",
                            path.to_string_lossy().replace('\\', "/")
                        );
                        // EXR through the editor's own loader (any channels, linear);
                        // other images read on the CPU only, never drawn as loaded.
                        let exr = path
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("exr"));
                        let handle = if exr {
                            MapHandle::Exr(server.load(source))
                        } else {
                            MapHandle::Image(
                                server
                                    .load_builder()
                                    .with_settings(move |s: &mut ImageLoaderSettings| {
                                        s.is_srgb = srgb;
                                        s.asset_usage = RenderAssetUsages::MAIN_WORLD;
                                    })
                                    .load(source),
                            )
                        };
                        (role, handle)
                    })
                    .collect();
            }
        }
    } else {
        state.settled = state.settled.saturating_add(1);
    }

    // The maps loaded: prepare them on the compute pool.
    if !state.loads.is_empty() {
        for (role, handle) in &state.loads {
            if let bevy::asset::LoadState::Failed(e) = server.load_state(handle.id()) {
                let name = state.current.set.as_ref().map_or("?", |s| &s.name);
                actions.send(crate::EditorAction::FloorFailed(format!(
                    "floor {name}: its {role:?} map: {e}"
                )));
                state.loads.clear();
                return;
            }
        }
        if state
            .loads
            .iter()
            .all(|(_, h)| server.load_state(h.id()).is_loaded())
        {
            // Taken out of the assets: the task owns them, the large originals go with it.
            let loaded: Vec<(Role, Loaded)> = state
                .loads
                .drain(..)
                .filter_map(|(role, h)| match h {
                    MapHandle::Image(h) => images.remove(&h).map(|i| (role, Loaded::Image(i))),
                    MapHandle::Exr(h) => exr_maps.remove(&h).map(|m| (role, Loaded::Pixels(m.0))),
                })
                .collect();
            let set = state.current.set.clone().unwrap_or_else(|| unreachable!());
            let shape = shape(&state.current);
            state.task =
                Some(AsyncComputeTaskPool::get().spawn(async move { prepare(set, loaded, shape) }));
        }
    }

    if let Some(task) = state.task.as_mut()
        && let Some(result) = check_ready(task)
    {
        state.task = None;
        match result {
            Ok(p) => {
                let image = |images: &mut Assets<Image>, levels: &[Pixels], srgb| {
                    images.add(gpu_image(levels, srgb))
                };
                let mut material = StandardMaterial {
                    base_color_texture: Some(image(&mut images, &p.base, true)),
                    perceptual_roughness: p.plan.roughness,
                    metallic: p.plan.metallic,
                    ..default()
                };
                if let Some((levels, dx)) = &p.normal {
                    material.normal_map_texture = Some(image(&mut images, levels, false));
                    material.flip_normal_map_y = *dx;
                }
                if let Some(levels) = &p.metallic_roughness {
                    material.metallic_roughness_texture = Some(image(&mut images, levels, false));
                }
                if let Some(levels) = &p.ao {
                    material.occlusion_texture = Some(image(&mut images, levels, false));
                }
                state.material = Some(materials.add(material));
                state.mesh = Some(meshes.add(p.mesh));
                state.built = Some(p.shape);
                state.height = p.height;
                info!("simple_effects_editor: floor {} ready", p.name);
            }
            Err(e) => {
                let name = state.current.set.as_ref().map_or("?", |s| &s.name);
                actions.send(crate::EditorAction::FloorFailed(format!(
                    "floor {name}: {e}"
                )));
                return;
            }
        }
        state.settled = 0;
    }

    // Another tile or relief for the shown set: rebuild the mesh once the request has rested
    // a few frames (a slider's drag builds once).
    let wanted = shape(&state.current);
    if state.material.is_some()
        && state.task.is_none()
        && state.mesh_task.is_none()
        && state.settled >= 6
        && state.built != Some(wanted)
    {
        let height = state.height.clone();
        state.mesh_task = Some(AsyncComputeTaskPool::get().spawn(async move {
            (
                floor_mesh(floor::heightfield(height.as_deref(), wanted)),
                wanted,
            )
        }));
    }
    if let Some(task) = state.mesh_task.as_mut()
        && let Some((mesh, built)) = check_ready(task)
    {
        state.mesh_task = None;
        state.mesh = Some(meshes.add(mesh));
        state.built = Some(built);
    }

    // The textured floors take the built mesh and material, or let the old ones go (flat or
    // another set loading), so their images leave the GPU.
    let (mesh, material) = match (&state.mesh, &state.material) {
        (Some(mesh), Some(material)) => (mesh.clone(), material.clone()),
        _ => (Handle::default(), Handle::default()),
    };
    for (floor, mut m, mut mat) in &mut floors {
        if floor.textured {
            if m.0 != mesh {
                m.0 = mesh.clone();
            }
            if mat.0 != material {
                mat.0 = material.clone();
            }
        }
    }
}

/// Each floor shown in its own scene: the textured one when it is built, the flat one
/// otherwise (SFX-207).
pub fn show_floors(
    model: Res<crate::Model>,
    state: Res<FloorState>,
    mut floors: Query<(&Floor, &mut Visibility)>,
) {
    let textured = state.material.is_some() && state.mesh.is_some();
    for (floor, mut v) in &mut floors {
        let on = floor.scene == model.0.scene && floor.textured == textured;
        let want = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    }
}
