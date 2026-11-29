//! Mesh-surface emitters from Bevy meshes (spec `simple_effects.md` SFX-089): an emitter whose
//! shape is `Shape::Mesh` emits from the triangles of a `Mesh` asset, given per effect entity
//! ([`EmitterMeshes`], by emitter name) or named by the shape's `mesh` path (loaded through the
//! asset server). The core keeps the triangles as data ([`simple_effects::MeshSurface`]); this
//! module fills them into the definition the effect runs once the mesh is loaded, and again
//! when the mesh asset changes or the definition is swapped.

use crate::EffectState;
use crate::compat::{Mesh, mesh_surface};
use bevy::prelude::*;
use simple_effects::{EffectDef, Shape};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The meshes an effect entity's mesh-shape emitters emit from, by emitter name (SFX-089). A
/// shape whose `mesh` path is set and has no entry here gets one from the asset server.
#[derive(Component, Debug, Clone, Default, Reflect)]
#[reflect(Component, Debug, Default)]
pub struct EmitterMeshes(pub BTreeMap<String, Handle<Mesh>>);

impl EmitterMeshes {
    /// One emitter's mesh.
    pub fn one(emitter: impl Into<String>, mesh: Handle<Mesh>) -> Self {
        EmitterMeshes(BTreeMap::from([(emitter.into(), mesh)]))
    }
}

/// The definition `fill_mesh_shapes` last gave an instance, so it fills again only when the
/// instance was given another one or a mesh changed.
#[derive(Component, Debug, Clone)]
pub struct FilledMeshes(pub Arc<EffectDef>);

/// SFX-089: every mesh-shape emitter of a running effect takes its mesh's triangles once the
/// mesh is loaded (the instance keeps its particles: the layout is the same).
pub(crate) fn fill_mesh_shapes(
    mut effects: Query<(
        Entity,
        &mut EffectState,
        Option<&mut EmitterMeshes>,
        Option<&FilledMeshes>,
    )>,
    meshes: Option<Res<Assets<Mesh>>>,
    server: Option<Res<AssetServer>>,
    mut events: MessageReader<AssetEvent<Mesh>>,
    mut commands: Commands,
) {
    let changed: Vec<AssetId<Mesh>> = events
        .read()
        .filter_map(|e| match e {
            AssetEvent::Added { id }
            | AssetEvent::Modified { id }
            | AssetEvent::LoadedWithDependencies { id } => Some(*id),
            _ => None,
        })
        .collect();
    let Some(meshes) = meshes else {
        return;
    };
    for (entity, mut state, mut given, filled) in &mut effects {
        let def = state.0.def().clone();
        if !def
            .emitters
            .iter()
            .any(|e| matches!(e.shape, Shape::Mesh { .. }))
        {
            continue;
        }
        // The shapes' paths through the asset server, once.
        let mut added = BTreeMap::new();
        for e in &def.emitters {
            if let Shape::Mesh { mesh, .. } = &e.shape
                && !mesh.is_empty()
                && !given.as_ref().is_some_and(|g| g.0.contains_key(&e.name))
                && let Some(server) = &server
            {
                added.insert(e.name.clone(), server.load::<Mesh>(mesh.clone()));
            }
        }
        if !added.is_empty() {
            match given.as_mut() {
                Some(g) => g.0.extend(added.clone()),
                None => {
                    commands.entity(entity).insert(EmitterMeshes(added.clone()));
                }
            }
        }
        let handles: BTreeMap<String, Handle<Mesh>> = given
            .as_ref()
            .map(|g| g.0.clone())
            .unwrap_or_default()
            .into_iter()
            .chain(added)
            .collect();
        let fresh = filled.is_some_and(|f| Arc::ptr_eq(&f.0, &def))
            && !handles.values().any(|h| changed.contains(&h.id()));
        if fresh {
            continue;
        }
        let mut next = (*def).clone();
        let mut any = false;
        for e in &mut next.emitters {
            let (Shape::Mesh { surface, .. }, Some(handle)) = (&mut e.shape, handles.get(&e.name))
            else {
                continue;
            };
            let Some(mesh) = meshes.get(handle) else {
                continue;
            };
            match mesh_surface(mesh) {
                Ok(s) => {
                    if *surface != s {
                        *surface = s;
                        any = true;
                    }
                }
                Err(why) => warn!(
                    "bevy_simple_effects: `{}`'s mesh has no triangles to emit from: {why}",
                    e.name
                ),
            }
        }
        let run = if any {
            let next = Arc::new(next);
            state.0.set_def(next.clone());
            next
        } else {
            def
        };
        // Loaded meshes all filled: remember the definition; still loading: try again.
        let loaded = handles.values().all(|h| meshes.get(h).is_some());
        if loaded {
            commands.entity(entity).insert(FilledMeshes(run));
        }
    }
}
