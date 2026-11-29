//! Moving obstacles in Bevy (spec `docs/spec.md` SFX-216): an [`EffectObstacle`] on any entity
//! makes it a shape that pushes the particles of emitters that opt in (`EmitterDef::obstacles`,
//! SFX-215) out of its way and drags them in its wake. Each frame, before the effects update,
//! every effect is handed the obstacles near it (`EffectInstance::set_obstacles`, SFX-214); the
//! arithmetic is the core's (`simple_effects::obstacle`).

use crate::{EffectState, SimpleEffectsSystems};
use bevy::prelude::*;
use simple_effects::obstacle::{MAX_OBSTACLES, Obstacle};

/// How far (units) beyond an effect's origin an obstacle is handed to it, besides its emitters'
/// largest obstacle reach (SFX-216).
pub const OBSTACLE_REACH: f32 = 4.0;

/// An obstacle's shape in its entity's frame (SFX-216).
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Debug, PartialEq)]
pub enum ObstacleShape3d {
    Sphere {
        radius: f32,
    },
    /// Along the entity's local Y: the points within `radius` of the segment from
    /// `−half_length` to `+half_length`.
    Capsule {
        half_length: f32,
        radius: f32,
    },
}

/// Makes this entity a moving obstacle for nearby effects (SFX-216). Its velocity is how far its
/// translation moved over the frame (zero the first frame), or with the `avian` feature its
/// Avian `LinearVelocity` when it has one.
#[derive(Component, Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
#[require(ObstacleTrack)]
pub struct EffectObstacle {
    pub shape: ObstacleShape3d,
}

impl EffectObstacle {
    pub fn sphere(radius: f32) -> Self {
        EffectObstacle {
            shape: ObstacleShape3d::Sphere { radius },
        }
    }

    pub fn capsule(half_length: f32, radius: f32) -> Self {
        EffectObstacle {
            shape: ObstacleShape3d::Capsule {
                half_length,
                radius,
            },
        }
    }

    /// The obstacle in the world at `at`, moving at `velocity`: its points through the
    /// transform, its radius times the transform's largest scale.
    pub fn in_world(&self, at: &GlobalTransform, velocity: Vec3) -> Obstacle {
        let o = match self.shape {
            ObstacleShape3d::Sphere { radius } => Obstacle::sphere(
                simple_effects::glam::Vec3::ZERO,
                radius,
                simple_effects::glam::Vec3::ZERO,
            ),
            ObstacleShape3d::Capsule {
                half_length,
                radius,
            } => Obstacle::capsule(
                simple_effects::glam::Vec3::new(0.0, -half_length, 0.0),
                simple_effects::glam::Vec3::new(0.0, half_length, 0.0),
                radius,
                simple_effects::glam::Vec3::ZERO,
            ),
        };
        let mut o = o.through(&at.affine());
        o.velocity = velocity;
        o
    }
}

/// Where an obstacle was last frame, for its velocity (SFX-216).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct ObstacleTrack {
    pub last: Option<Vec3>,
    /// Its velocity this frame.
    pub velocity: Vec3,
}

pub(crate) fn build(app: &mut App) {
    app.register_type::<EffectObstacle>()
        .register_type::<ObstacleTrack>()
        .add_systems(
            PostUpdate,
            (track_obstacles, feed_obstacles)
                .chain()
                .after(crate::refresh_effects)
                .before(crate::update_effects)
                .in_set(SimpleEffectsSystems::Update),
        );
}

/// The velocity [`track_obstacles`] takes: Avian's when the entity has one (with the `avian`
/// feature), else none.
#[cfg(feature = "avian")]
type PhysicsVelocity = Option<&'static avian3d::prelude::LinearVelocity>;
#[cfg(not(feature = "avian"))]
type PhysicsVelocity = ();

#[cfg(feature = "avian")]
fn physics_velocity(v: Option<&avian3d::prelude::LinearVelocity>) -> Option<Vec3> {
    v.map(|v| v.0)
}
#[cfg(not(feature = "avian"))]
fn physics_velocity(_: ()) -> Option<Vec3> {
    None
}

/// SFX-216: each obstacle's velocity this frame.
fn track_obstacles(
    time: Res<Time>,
    mut obstacles: Query<
        (&GlobalTransform, &mut ObstacleTrack, PhysicsVelocity),
        With<EffectObstacle>,
    >,
) {
    let dt = time.delta_secs();
    for (at, mut track, physics) in &mut obstacles {
        let here = at.translation();
        track.velocity = match (physics_velocity(physics), track.last) {
            (Some(v), _) => v,
            (None, Some(last)) if dt > 0.0 => (here - last) / dt,
            _ => Vec3::ZERO,
        };
        track.last = Some(here);
    }
}

/// SFX-216: every effect whose emitters react to obstacles gets those within reach, nearest
/// first, at most eight (ties by entity); the others get none.
fn feed_obstacles(
    obstacles: Query<(Entity, &EffectObstacle, &GlobalTransform, &ObstacleTrack)>,
    mut effects: Query<(&mut EffectState, &GlobalTransform)>,
) {
    let all: Vec<(Entity, Obstacle)> = obstacles
        .iter()
        .map(|(e, o, at, track)| (e, o.in_world(at, track.velocity)))
        .collect();
    for (mut state, at) in &mut effects {
        let reach = state
            .0
            .running()
            .emitters
            .iter()
            .filter_map(|e| e.obstacles)
            .map(|r| r.reach.max(0.0))
            .fold(None, |m: Option<f32>, r| Some(m.map_or(r, |m| m.max(r))));
        let Some(reach) = reach.filter(|_| !all.is_empty()) else {
            if !state.0.obstacles().is_empty() {
                state.0.set_obstacles(&[]);
            }
            continue;
        };
        let origin = at.translation();
        let mut near: Vec<(f32, Entity, Obstacle)> = all
            .iter()
            .filter_map(|(e, o)| {
                let (d, _) = simple_effects::obstacle::distance(o, origin);
                (d <= OBSTACLE_REACH + reach).then_some((d, *e, *o))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        near.truncate(MAX_OBSTACLES);
        let list: Vec<Obstacle> = near.into_iter().map(|(_, _, o)| o).collect();
        if state.0.obstacles() != list.as_slice() {
            state.0.set_obstacles(&list);
        }
    }
}
