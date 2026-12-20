//! The camera blended particles are sorted for (spec docs/spec.md SFX-187): one a frame, its
//! view handed to `write_batches`, which writes the draws whose emitters sort (SFX-186) in
//! their back-to-front order.

use crate::SimpleEffectsSystems;
use bevy::prelude::*;
use simple_effects::SortView;
use simple_effects::glam;

/// Marks the camera effects sort their particles for (SFX-187); without one, the active
/// `Camera3d` of the highest order.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct ParticleSortCamera;

/// The view this frame's draws are sorted for; `None` without a camera (SFX-187).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct ParticleSortView(pub Option<SortView>);

/// Whether a draw's particles were last uploaded back to front (SFX-187): set by
/// `write_batches`, a GPU draw's by the frame it hands the compute pass (SFX-188).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct DrawSorted(pub bool);

/// A camera [`pick_sort_camera`] chooses from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortCandidate {
    pub entity: Entity,
    pub active: bool,
    pub marked: bool,
    pub is_3d: bool,
    pub order: isize,
}

/// SFX-187: the active marked camera, else the active 3D camera of the highest order; ties by
/// the lowest entity index (`Entity::index_u32`).
pub fn pick_sort_camera(cameras: &[SortCandidate]) -> Option<Entity> {
    let best = |marked: bool| {
        cameras
            .iter()
            .filter(|c| c.active && if marked { c.marked } else { c.is_3d })
            .min_by(|a, b| {
                b.order
                    .cmp(&a.order)
                    .then(a.entity.index_u32().cmp(&b.entity.index_u32()))
            })
            .map(|c| c.entity)
    };
    best(true).or_else(|| best(false))
}

/// SFX-187: a camera's view: by its depth along its forward for an orthographic projection,
/// else by the distance from its place.
pub fn camera_sort_view(transform: &GlobalTransform, projection: Option<&Projection>) -> SortView {
    if let Some(Projection::Orthographic(_)) = projection {
        SortView::Orthographic {
            forward: glam::Vec3::from_array(transform.forward().as_vec3().to_array()),
        }
    } else {
        SortView::Perspective {
            eye: glam::Vec3::from_array(transform.translation().to_array()),
        }
    }
}

/// Where the sort camera stands and looks (SFX-352): the merged draws' distance steps.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct SortPlace(Option<(Vec3, Vec3)>);

impl SortPlace {
    /// How far `point` lies along the camera's forward, as Bevy sorts transparent draws; 0
    /// without a camera.
    pub(crate) fn depth(&self, point: Vec3) -> f32 {
        self.0.map_or(0.0, |(eye, ahead)| ahead.dot(point - eye))
    }

    /// The point `depth` in front of the camera.
    pub(crate) fn at(&self, depth: f32) -> Vec3 {
        self.0
            .map_or(Vec3::ZERO, |(eye, ahead)| eye + ahead * depth)
    }
}

type SortCamera = (
    Entity,
    &'static Camera,
    &'static GlobalTransform,
    Option<&'static Projection>,
    Has<ParticleSortCamera>,
    Has<Camera3d>,
);

/// SFX-187: this frame's sort view, from the camera [`pick_sort_camera`] chooses.
pub(crate) fn pick_sort_view(
    cameras: Query<SortCamera>,
    mut view: ResMut<ParticleSortView>,
    mut place: ResMut<SortPlace>,
) {
    let list: Vec<SortCandidate> = cameras
        .iter()
        .map(|(entity, camera, _, _, marked, is_3d)| SortCandidate {
            entity,
            active: camera.is_active,
            marked,
            is_3d,
            order: camera.order,
        })
        .collect();
    let chosen = pick_sort_camera(&list);
    place.0 = chosen.and_then(|e| {
        let (_, _, transform, _, _, _) = cameras.get(e).ok()?;
        Some((transform.translation(), transform.forward().as_vec3()))
    });
    let want = chosen.and_then(|e| {
        let (_, _, transform, projection, _, _) = cameras.get(e).ok()?;
        Some(camera_sort_view(transform, projection))
    });
    if view.0 != want {
        view.0 = want;
    }
}

pub(crate) fn build(app: &mut App) {
    app.register_type::<ParticleSortCamera>()
        .register_type::<DrawSorted>()
        .init_resource::<ParticleSortView>()
        .init_resource::<SortPlace>()
        .add_systems(
            PostUpdate,
            pick_sort_view.in_set(SimpleEffectsSystems::Upload),
        );
}
