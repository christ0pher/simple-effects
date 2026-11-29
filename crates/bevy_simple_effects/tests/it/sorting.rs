//! The camera blended particles are sorted for (spec docs/spec.md SFX-187), headless; the drawn
//! order is in the GPU tests (gpu.rs).

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::simple_effects::SortView;
use bevy_simple_effects::simple_effects::glam;
use bevy_simple_effects::sorting::{SortCandidate, camera_sort_view, pick_sort_camera};
use bevy_simple_effects::{ParticleSortCamera, ParticleSortView, SimpleEffectsPlugin};
use std::time::Duration;

fn candidate(index: u32, active: bool, marked: bool, is_3d: bool, order: isize) -> SortCandidate {
    SortCandidate {
        entity: Entity::from_raw_u32(index).unwrap(),
        active,
        marked,
        is_3d,
        order,
    }
}

// spec: SFX-187
#[test]
fn the_marked_camera_wins_else_the_highest_ordered_3d_camera() {
    let e = |i| Entity::from_raw_u32(i).unwrap();
    // None at all, or none active.
    assert_eq!(pick_sort_camera(&[]), None);
    assert_eq!(
        pick_sort_camera(&[candidate(1, false, true, true, 0)]),
        None
    );
    // The highest order of the 3D cameras (a probe's are below the app's); 2D ones do not count.
    let list = [
        candidate(1, true, false, true, -10),
        candidate(2, true, false, true, 0),
        candidate(3, true, false, false, 5),
    ];
    assert_eq!(pick_sort_camera(&list), Some(e(2)));
    // An inactive one is skipped.
    let list = [
        candidate(1, true, false, true, -10),
        candidate(2, false, false, true, 0),
    ];
    assert_eq!(pick_sort_camera(&list), Some(e(1)));
    // Equal orders: the lower entity.
    let list = [
        candidate(7, true, false, true, 0),
        candidate(4, true, false, true, 0),
    ];
    assert_eq!(pick_sort_camera(&list), Some(e(4)));
    // A marked active camera wins over any order, 2D or 3D; an inactive mark does not.
    let list = [
        candidate(1, true, false, true, 9),
        candidate(2, true, true, false, -3),
    ];
    assert_eq!(pick_sort_camera(&list), Some(e(2)));
    let list = [
        candidate(1, true, false, true, 9),
        candidate(2, false, true, true, -3),
    ];
    assert_eq!(pick_sort_camera(&list), Some(e(1)));
}

// spec: SFX-187
#[test]
fn a_perspective_camera_sorts_from_its_place_and_an_orthographic_one_along_its_forward() {
    let t = GlobalTransform::from(
        Transform::from_xyz(1.0, 2.0, 3.0).looking_at(Vec3::new(1.0, 2.0, -7.0), Vec3::Y),
    );
    let perspective = Projection::Perspective(PerspectiveProjection::default());
    assert_eq!(
        camera_sort_view(&t, Some(&perspective)),
        SortView::Perspective {
            eye: glam::Vec3::new(1.0, 2.0, 3.0)
        }
    );
    assert_eq!(
        camera_sort_view(&t, None),
        SortView::Perspective {
            eye: glam::Vec3::new(1.0, 2.0, 3.0)
        }
    );
    let ortho = Projection::Orthographic(OrthographicProjection::default_3d());
    let SortView::Orthographic { forward } = camera_sort_view(&t, Some(&ortho)) else {
        panic!("not orthographic");
    };
    assert!((forward - glam::Vec3::NEG_Z).length() < 1e-6, "{forward}");
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app
}

// spec: SFX-187
#[test]
fn the_sort_view_follows_the_chosen_camera_each_frame() {
    let mut app = app();
    app.update();
    assert_eq!(app.world().resource::<ParticleSortView>().0, None);
    let main = app
        .world_mut()
        .spawn((Camera3d::default(), Transform::from_xyz(0.0, 0.0, 5.0)))
        .id();
    app.world_mut().spawn((
        Camera3d::default(),
        Camera {
            order: -1,
            ..default()
        },
        Transform::from_xyz(9.0, 9.0, 9.0),
    ));
    app.update();
    assert_eq!(
        app.world().resource::<ParticleSortView>().0,
        Some(SortView::Perspective {
            eye: glam::Vec3::new(0.0, 0.0, 5.0)
        })
    );
    // It moves: this frame's place.
    app.world_mut()
        .entity_mut(main)
        .insert(Transform::from_xyz(1.0, 0.0, 5.0));
    app.update();
    assert_eq!(
        app.world().resource::<ParticleSortView>().0,
        Some(SortView::Perspective {
            eye: glam::Vec3::new(1.0, 0.0, 5.0)
        })
    );
    // A marked camera takes over.
    app.world_mut().spawn((
        Camera3d::default(),
        Camera {
            order: -5,
            ..default()
        },
        ParticleSortCamera,
        Transform::from_xyz(-4.0, 0.0, 0.0),
    ));
    app.update();
    assert_eq!(
        app.world().resource::<ParticleSortView>().0,
        Some(SortView::Perspective {
            eye: glam::Vec3::new(-4.0, 0.0, 0.0)
        })
    );
}
