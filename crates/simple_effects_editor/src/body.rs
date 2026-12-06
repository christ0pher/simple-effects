//! The editor's test body (spec docs/spec.md SFX-217, SFX-221), the shell: a grey sphere and
//! `EffectObstacle` that sweeps or orbits through copy 0 of the effect along
//! [`crate::model::body::place`] (with the `avian` feature also a kinematic Avian collider moving
//! at its path's velocity), or (with the `avian` feature) an Avian ball dropped onto the scene's
//! floor again and again. It follows the model's `body` setting. With the `avian` feature the
//! scene's floor is a static Avian half-space, for the ball and for particle bodies (SFX-220).

use crate::Model;
use crate::config::{BodyConfig, BodyMode, SceneView};
use crate::model::body::{self, DROP_EVERY, DROP_HEIGHT};
use crate::scene::EffectCopy;
use bevy::prelude::*;
use bevy_simple_effects::EffectObstacle;

/// The test body, with the setting it was made for and when it started.
#[derive(Component, Debug, Clone, Copy)]
pub struct TestBody {
    pub config: BodyConfig,
    /// The scene it was made in (its floor).
    pub scene: SceneView,
    pub since: f32,
}

/// The floor's height a dropped body lands on, per scene (the point scene's at 0, the others'
/// at −1.2, as `scene` places them; SFX-221). Not `model::floor_height`: the wire scene's
/// grid, which a preview height counts from (SFX-280), is no floor a ball lands on.
pub fn floor_height(scene: SceneView) -> f32 {
    match scene {
        SceneView::Point => 0.0,
        _ => -1.2,
    }
}

/// The floor a dropped body and particle bodies land on (with the `avian` feature), in the
/// scene it was made for.
#[derive(Component, Debug, Clone, Copy)]
pub struct BodyFloor(pub SceneView);

pub(crate) fn build(app: &mut App) {
    app.add_systems(Update, drive_body.in_set(crate::EditorSystems::Scene));
}

/// SFX-217: the body made, replaced or removed as the setting says, and moved along its path.
#[allow(clippy::too_many_arguments)]
fn drive_body(
    model: Res<Model>,
    time: Res<Time>,
    mut bodies: Query<(Entity, &mut TestBody, &mut Transform), Without<EffectCopy>>,
    floors: Query<(Entity, &BodyFloor)>,
    copies: Query<(&EffectCopy, &GlobalTransform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let want = model.0.body;
    let scene = model.0.scene;
    let now = time.elapsed_secs();
    let origin = copies
        .iter()
        .find(|(c, _)| c.0 == 0)
        .map_or(Vec3::ZERO, |(_, at)| at.translation());
    let mut have = None;
    for (entity, b, _) in &bodies {
        if want.mode == BodyMode::Off || b.config != want || b.scene != scene {
            commands.entity(entity).despawn();
        } else {
            have = Some(entity);
        }
    }
    // SFX-221: one floor for the scene shown, whenever Avian is in.
    let mut floor = false;
    for (f, made) in &floors {
        if made.0 == scene && crate::config::PHYSICS {
            floor = true;
        } else {
            commands.entity(f).despawn();
        }
    }
    if !floor && crate::config::PHYSICS {
        commands
            .spawn((
                BodyFloor(scene),
                Transform::from_xyz(0.0, floor_height(scene), 0.0),
            ))
            .queue(physics_floor);
    }
    if want.mode == BodyMode::Off {
        return;
    }
    let Some(entity) = have else {
        let start = body::place(want.mode, want.speed, 0.0)
            .map_or(origin + Vec3::Y * DROP_HEIGHT, |p| origin + p);
        let mut e = commands.spawn((
            TestBody {
                config: want,
                scene,
                since: now,
            },
            EffectObstacle::sphere(1.0),
            Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(24, 16))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.55, 0.56, 0.6),
                perceptual_roughness: 0.6,
                ..default()
            })),
            Transform::from_translation(start).with_scale(Vec3::splat(want.size)),
        ));
        if want.mode == BodyMode::Drop {
            physics_ball(&mut e);
        } else {
            moving_collider(&mut e);
        }
        return;
    };
    let Ok((_, mut b, mut at)) = bodies.get_mut(entity) else {
        return;
    };
    let t = now - b.since;
    match body::place(want.mode, want.speed, t) {
        Some(p) => {
            at.translation = origin + p;
            // SFX-221: its path's velocity, for the collisions.
            if let Some(v) = body::velocity(want.mode, want.speed, t) {
                commands
                    .entity(entity)
                    .queue(move |e: EntityWorldMut| set_velocity(e, v));
            }
        }
        // Drop: again from the top every few seconds.
        None if t >= DROP_EVERY => {
            b.since = now;
            at.translation = origin + Vec3::Y * DROP_HEIGHT;
            commands.entity(entity).queue(reset_velocity);
        }
        None => {}
    }
}

#[cfg(feature = "avian")]
fn physics_ball(e: &mut EntityCommands) {
    use bevy_simple_effects::avian3d::prelude::{Collider, Restitution, RigidBody};
    e.insert((
        RigidBody::Dynamic,
        Collider::sphere(1.0),
        Restitution::new(0.45),
    ));
}
#[cfg(not(feature = "avian"))]
fn physics_ball(_: &mut EntityCommands) {}

/// SFX-221: a kinematic Avian sphere (the entity's scale sizes it) along the path.
#[cfg(feature = "avian")]
fn moving_collider(e: &mut EntityCommands) {
    use bevy_simple_effects::avian3d::prelude::{Collider, RigidBody};
    e.insert((RigidBody::Kinematic, Collider::sphere(1.0)));
}
#[cfg(not(feature = "avian"))]
fn moving_collider(_: &mut EntityCommands) {}

#[cfg(feature = "avian")]
fn set_velocity(mut e: EntityWorldMut, v: Vec3) {
    use bevy_simple_effects::avian3d::prelude::LinearVelocity;
    e.insert(LinearVelocity(v));
}
#[cfg(not(feature = "avian"))]
fn set_velocity(_: EntityWorldMut, _: Vec3) {}

#[cfg(feature = "avian")]
fn physics_floor(mut e: EntityWorldMut) {
    use bevy_simple_effects::avian3d::prelude::{Collider, RigidBody};
    e.insert((RigidBody::Static, Collider::half_space(Vec3::Y)));
}
#[cfg(not(feature = "avian"))]
fn physics_floor(_: EntityWorldMut) {}

#[cfg(feature = "avian")]
fn reset_velocity(mut e: EntityWorldMut) {
    use bevy_simple_effects::avian3d::prelude::{AngularVelocity, LinearVelocity};
    e.insert((LinearVelocity::ZERO, AngularVelocity::ZERO));
}
#[cfg(not(feature = "avian"))]
fn reset_velocity(_: EntityWorldMut) {}
