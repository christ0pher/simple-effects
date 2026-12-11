//! The effects' particle events as Bevy messages (spec docs/spec.md SFX-190): what the
//! emitters that report them (SFX-189) did this frame.

use crate::EffectState;
use bevy::prelude::*;
use simple_effects::ParticleEvent;

/// One particle event of an effect this frame (SFX-190): read it with
/// `MessageReader<ParticleEventMessage>` after `SimpleEffectsSystems::Update`.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct ParticleEventMessage {
    /// The effect's entity.
    pub effect: Entity,
    /// The emitter's index in the effect and its name.
    pub emitter: usize,
    pub name: String,
    /// What happened, where in the world (`simple_effects` vectors).
    pub event: ParticleEvent,
}

/// SFX-190: each effect's events of this update, in order; SFX-293: not an idle one's.
pub(crate) fn send_particle_events(
    effects: Query<(Entity, &EffectState), Without<crate::EffectIdle>>,
    mut out: MessageWriter<ParticleEventMessage>,
) {
    for (entity, state) in &effects {
        let events = state.0.events();
        if events.is_empty() {
            continue;
        }
        let def = state.0.running();
        for event in events {
            out.write(ParticleEventMessage {
                effect: entity,
                emitter: event.emitter,
                name: def
                    .emitters
                    .get(event.emitter)
                    .map(|e| e.name.clone())
                    .unwrap_or_default(),
                event: *event,
            });
        }
    }
}
