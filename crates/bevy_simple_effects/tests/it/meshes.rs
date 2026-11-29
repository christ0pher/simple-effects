//! Mesh-surface emitters from Bevy meshes (spec simple_effects.md SFX-089).

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::simple_effects::{
    Aim, EffectDef, EmitterDef, MeshSurface, Shape, glam::Vec3,
};
use bevy_simple_effects::{
    EffectState, EmitterMeshes, ParticleEffect, SimpleEffectsApp, SimpleEffectsPlugin, compat,
};
use std::time::Duration;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        TransformPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .init_asset::<Mesh>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app.register_effect(
        EffectDef::new("hull").emitter(
            EmitterDef::new("skin")
                .shape(Shape::Mesh {
                    mesh: String::new(),
                    surface: MeshSurface::octahedron(),
                    aim: Aim::Outward,
                })
                .rate(600.0)
                .speed(0.0, 0.0)
                .lifetime(10.0, 0.0)
                .capacity(4096),
        ),
    );
    app.update();
    app
}

// spec: SFX-089
#[test]
fn a_mesh_emitter_emits_from_its_bevy_mesh() {
    let mut app = app();
    let half = Vec3::new(2.0, 0.5, 1.0);
    let mesh = app
        .world_mut()
        .resource_mut::<Assets<Mesh>>()
        .add(Mesh::from(Cuboid::new(4.0, 1.0, 2.0)));
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("hull"),
            EmitterMeshes::one("skin", mesh.clone()),
        ))
        .id();
    for _ in 0..30 {
        app.update();
    }
    let state = app.world().get::<EffectState>(fx).unwrap();
    let pool = state.0.pool(0);
    assert!(pool.len() > 100);
    // Every particle on the cuboid's faces (not the octahedron the definition starts with).
    for p in &pool.position {
        let d = (p.abs() - half).max_element();
        assert!(d.abs() < 1e-4, "{p} not on the box's surface");
    }
    let Shape::Mesh { surface, .. } = &state.0.def().emitters[0].shape else {
        panic!("a mesh shape");
    };
    let want = compat::mesh_surface(&Mesh::from(Cuboid::new(4.0, 1.0, 2.0))).unwrap();
    assert_eq!(surface, &want);
    assert!((surface.area() - 2.0 * (4.0 * 1.0 + 4.0 * 2.0 + 1.0 * 2.0)).abs() < 1e-3);
    // A changed mesh is taken again.
    let sphere = Mesh::from(Sphere::new(3.0));
    *app.world_mut()
        .resource_mut::<Assets<Mesh>>()
        .get_mut(&mesh)
        .unwrap() = sphere.clone();
    app.update();
    app.update();
    let state = app.world().get::<EffectState>(fx).unwrap();
    let Shape::Mesh { surface, .. } = &state.0.def().emitters[0].shape else {
        panic!("a mesh shape");
    };
    assert_eq!(surface, &compat::mesh_surface(&sphere).unwrap());
}

// spec: SFX-089
#[test]
fn a_mesh_without_triangles_is_refused() {
    let points = Mesh::new(
        compat::PrimitiveTopology::PointList,
        compat::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32, 0.0, 0.0]]);
    assert!(compat::mesh_surface(&points).is_err());
}
