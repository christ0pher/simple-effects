//! Particles as physics bodies (spec `docs/spec.md` SFX-218, SFX-219): an emitter that opts in
//! hands its particles' motion to the caller (the adapter's physics world), which collides each
//! particle as a sphere of its own. The core keeps emitting, ageing and colouring them and lets
//! the fields change their velocity; see [`crate::EffectInstance::set_bodies`].

/// How an emitter's particles behave as bodies (SFX-218). Off (`None` on the emitter, the
/// default) they move as the core steps them.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct ParticleBodies {
    /// Each particle's collision sphere (units, > 0).
    pub radius: f32,
    /// How much of its speed into a surface it keeps bouncing off, `0..=1`.
    pub restitution: f32,
    /// How much it slows sliding along a surface (>= 0).
    pub friction: f32,
    /// Whether the particles collide with each other (this emitter's and every other effect's).
    pub each_other: bool,
}

impl Default for ParticleBodies {
    fn default() -> Self {
        ParticleBodies {
            radius: 0.03,
            restitution: 0.5,
            friction: 0.3,
            each_other: true,
        }
    }
}

/// One body particle as the caller sees it (SFX-219): its id and, in the world, its place and
/// velocity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyParticle {
    pub id: u64,
    pub position: glam::Vec3,
    pub velocity: glam::Vec3,
}
