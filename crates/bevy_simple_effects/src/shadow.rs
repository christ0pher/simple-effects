//! Self-shadowing particles, the main world's side (spec `docs/spec.md` SFX-211): each
//! self-shadowing draw's shadow buffer and the frames the compute pass runs. The pass itself
//! is [`crate::compat::self_shadow`] and `self_shadow.wesl`; its arithmetic
//! `simple_effects::self_shadow`.

use crate::compat::ShaderBuffer;
use crate::compat::self_shadow::{ShadowFrame, ShadowFrames, ShadowUniform};
use crate::material::{NO_SHADOW, NO_SHADOW_LEN, ParticleParams};
use crate::render::ParticleBuffer;
use crate::{EffectState, EmitterDraw, EmitterDraws, SimpleEffectsSystems};
use bevy::prelude::*;

/// A self-shadowing draw's shadow buffer (SFX-211): one transmittance per slot, ones when made.
#[derive(Component, Debug, Clone)]
pub struct ShadowBuffer {
    pub buffer: Handle<ShaderBuffer>,
    /// Its slots.
    pub len: u32,
    /// Whether the pass wrote it since it last held ones.
    pub written: bool,
}

impl ShadowBuffer {
    /// `len` slots of ones.
    pub fn make(len: u32, buffers: &mut Assets<ShaderBuffer>) -> Self {
        ShadowBuffer {
            buffer: buffers.add(ones(len.max(1))),
            len: len.max(1),
            written: false,
        }
    }
}

/// `len` ones.
fn ones(len: u32) -> ShaderBuffer {
    ShaderBuffer::from(vec![1.0f32; len as usize])
}

/// Whether the shadow pass runs (SFX-211): a rendering app whose device runs compute shaders.
/// Off, shadow buffers stay ones (unshadowed).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Resource, Debug, PartialEq)]
pub struct EffectShadows(pub bool);

pub(crate) fn build(app: &mut App, render: bool) {
    app.register_type::<EffectShadows>()
        .insert_resource(EffectShadows(render));
    if !render {
        return;
    }
    bevy::asset::embedded_asset!(app, "self_shadow.wesl");
    let shader: Handle<Shader> = bevy::asset::load_embedded_asset!(app, "self_shadow.wesl");
    crate::compat::self_shadow::build(app, shader);
    app.add_systems(
        PostUpdate,
        gather_shadows
            .in_set(SimpleEffectsSystems::Upload)
            .after(crate::render::upload_batches),
    );
}

/// Once the renderer is there: the shared buffer of ones, and no pass without compute shaders.
pub(crate) fn finish(app: &mut App) {
    if !app.world().resource::<EffectShadows>().0 {
        return;
    }
    if let Some(mut buffers) = app.world_mut().get_resource_mut::<Assets<ShaderBuffer>>() {
        let _ = buffers.insert(&NO_SHADOW, ShaderBuffer::from(vec![1.0f32; NO_SHADOW_LEN]));
    }
    if !crate::compat::simulate::supported(app) {
        app.insert_resource(EffectShadows(false));
    }
}

/// SFX-211: this frame's self-shadowing draws, their light in the world; a draw no longer
/// shaded (made unlit, sized in pixels) gets its buffer back to ones.
fn gather_shadows(
    effects: Query<
        (&EffectState, &EmitterDraws, Option<&GlobalTransform>),
        Without<crate::EffectAsleep>,
    >,
    mut draws: Query<(&EmitterDraw, &ParticleBuffer, &mut ShadowBuffer)>,
    on: Res<EffectShadows>,
    mut frames: ResMut<ShadowFrames>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    frames.0.clear();
    if !on.0 {
        return;
    }
    for (state, list, transform) in &effects {
        let affine = transform.map_or(default(), GlobalTransform::affine);
        for entity in list.iter() {
            let Ok((draw, particles, mut shadow)) = draws.get_mut(entity) else {
                continue;
            };
            let Some(emitter) = state.0.running().emitters.get(draw.emitter) else {
                continue;
            };
            let shaded = emitter
                .appearance
                .self_shadow
                .filter(|_| simple_effects::self_shadow::shades(&emitter.appearance));
            let Some(s) = shaded else {
                if shadow.written {
                    if let Some(mut b) = buffers.get_mut(&shadow.buffer) {
                        *b = ones(shadow.len);
                    }
                    shadow.written = false;
                }
                continue;
            };
            shadow.written = true;
            let stride =
                ParticleParams::new(emitter.custom.len(), emitter.appearance.facing).stride;
            frames.0.push(ShadowFrame {
                particles: particles.buffer.id(),
                shadow: shadow.buffer.id(),
                params: ShadowUniform::new(s.light.world(&affine), &s, stride, shadow.len),
            });
        }
    }
}
