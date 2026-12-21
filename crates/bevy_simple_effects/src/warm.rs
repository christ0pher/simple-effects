//! Effects warmed up before they are needed (spec docs/spec.md SFX-290, SFX-291): their draws are
//! drawn, empty, until every camera that sees them has compiled their pipelines, so the first
//! one fired in play is drawn in the frame it is fired.

use crate::{EffectState, EffectsRender, EmitterDraws, RemakeMaterial, SimpleEffectsSystems};
use bevy::ecs::query::Allow;
use bevy::prelude::*;
use bevy::render::RenderApp;

/// Warms its effect up (SFX-290): while it is on the effect entity, the effect's draws are drawn
/// even when they draw nothing (or the effect is hidden or idle), so the cameras that see them
/// compile their pipelines. Removed once the effect is warm ([`EffectWarmed`] is triggered
/// then); [`effects_warm`] is true while no entity has it.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct EffectWarmUp;

/// A warming effect's draw (SFX-291): `ready` once the render world has compiled its pipelines.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct DrawWarmUp {
    pub ready: bool,
    /// Its material is being made again this frame (SFX-291): the next report reads the render
    /// world from before the change, so it is skipped.
    pub settling: bool,
}

/// Triggered on an effect entity when it is warm (SFX-290): its [`EffectWarmUp`] has just been
/// removed.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectWarmed {
    pub entity: Entity,
}

/// Whether a warm-up waits for the render world's pipelines (SFX-290): an app that renders, with
/// a render app; else an effect is warm once it is built.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WarmByPipelines(pub bool);

/// A run condition (SFX-290): true while no entity has [`EffectWarmUp`] (a `Disabled` one
/// included), so every effect warmed up is warm (a loading screen waits for it).
pub fn effects_warm(
    warming: Query<
        (),
        (
            With<EffectWarmUp>,
            Allow<bevy::ecs::entity_disabling::Disabled>,
        ),
    >,
) -> bool {
    warming.is_empty()
}

pub(crate) fn build(app: &mut App) {
    app.register_type::<EffectWarmUp>()
        .register_type::<DrawWarmUp>()
        .init_resource::<WarmByPipelines>()
        .add_systems(
            PostUpdate,
            warm_effects
                .in_set(SimpleEffectsSystems::Upload)
                .before(crate::sleep_effects),
        );
}

pub(crate) fn finish(app: &mut App) {
    let rendered =
        app.world().resource::<EffectsRender>().0 && app.get_sub_app(RenderApp).is_some();
    app.insert_resource(WarmByPipelines(rendered));
    if rendered {
        crate::compat::warm::build(app);
    }
}

/// A warming effect, `Disabled` ones included.
type Warming = (
    With<EffectWarmUp>,
    Allow<bevy::ecs::entity_disabling::Disabled>,
);

/// What [`warm_effects`] reads of an effect.
type WarmParts = (
    Entity,
    &'static EffectState,
    Option<&'static EmitterDraws>,
    Option<&'static crate::MergedEmitters>,
);

/// SFX-290: a warming effect with its instance and its draws is warm when every draw is ready
/// (SFX-291; at once without rendering): its [`EffectWarmUp`] and its draws' [`DrawWarmUp`] are
/// removed and [`EffectWarmed`] triggered. A draw without [`DrawWarmUp`] gets one; a draw whose
/// material is made again this frame (SFX-079) is not ready, and settling.
fn warm_effects(
    by_pipelines: Res<WarmByPipelines>,
    effects: Query<WarmParts, Warming>,
    draws: Query<(Option<&DrawWarmUp>, Has<RemakeMaterial>)>,
    mut looks: Option<ResMut<crate::merged::MergedLooks>>,
    mut commands: Commands,
) {
    for (entity, state, list, merged) in &effects {
        let mut list: Vec<Entity> = list.iter().flat_map(|l| l.iter()).collect();
        let merged = merged.map_or(&[][..], |m| &m.0);
        // The draws are made with the instance; a definition with no emitter has none.
        if list.len() + merged.len() != state.0.def().emitters.len() {
            continue;
        }
        let mut ready = true;
        // SFX-352: a merged emitter is warm when the draw of its look is.
        if let Some(looks) = &mut looks {
            for m in merged {
                let group = looks.warm(m.look);
                ready &= group.is_some();
                list.extend(group);
            }
        }
        if by_pipelines.0 {
            for &draw in &list {
                match draws.get(draw) {
                    Ok((_, true)) => {
                        commands.entity(draw).try_insert(DrawWarmUp {
                            ready: false,
                            settling: true,
                        });
                        ready = false;
                    }
                    Ok((Some(warm), false)) => ready &= warm.ready,
                    Ok((None, false)) => {
                        commands.entity(draw).try_insert(DrawWarmUp::default());
                        ready = false;
                    }
                    Err(_) => ready = false,
                }
            }
        }
        if ready {
            commands.entity(entity).remove::<EffectWarmUp>();
            for draw in list {
                commands.entity(draw).try_remove::<DrawWarmUp>();
            }
            commands.trigger(EffectWarmed { entity });
        }
    }
}
