# Effect files

An effect file is `NAME.effect.ron`: one `EffectDef` written as
[RON](https://github.com/ron-rs/ron), a notation that reads like Rust literals. The file in
[Concepts](concepts.md), `embers.effect.ron`, is a complete one. The effect's name is the
`name` inside the file; by convention the file is called the same.

The adapter keeps the definitions it knows, by name, in a resource: the `EffectRegistry`,
called the registry below. `ParticleEffect::named` looks an effect up there. The built-in
presets are in it from the start, and every effect file that loads is added under its
effect's name, replacing what was there under that name.

## The simplest way: your assets folder

The adapter registers a loader for `*.effect.ron`, so an effect file is an asset like any
other. Put `embers.effect.ron` into your game's `assets/effects/` and spawn it by its path:

```rust,ignore
fn spawn_embers(mut commands: Commands, server: Res<AssetServer>) {
    commands.spawn((
        // assets/effects/embers.effect.ron
        ParticleEffect::from_path(&server, "effects/embers.effect.ron"),
        EffectInputs::intensity(1.0),
        // Its cone throws the embers along -Z: turned so that -Z points up.
        Transform::default().looking_to(Vec3::Y, Vec3::Z),
    ));
}
```

The effect is built once the file has loaded. From then on it is also in the registry, so
other entities can spawn it as `embers` by name.

## A directory of effect files

`EffectFilesPlugin` goes further. It makes one directory the asset source `effects://`,
loads every `*.effect.ron` in it at start, whether or not anything spawns it yet, and can
reload the files when they change. The example below loads the shipped presets' directory.
Its imports and its app:

```rust
{{#include ../../../crates/bevy_simple_effects/examples/code_effect.rs:imports}}
```

```rust
{{#include ../../../crates/bevy_simple_effects/examples/code_effect.rs:main}}
```

The `register_effect(fountain())` line adds an effect that is written in Rust; the last
section of this chapter comes back to it. For your own files, name your own directory,
relative to the working directory:

```rust,ignore
App::new()
    .add_plugins(EffectFilesPlugin::new("assets/effects").hot_reload(true))
    .add_plugins((DefaultPlugins, SimpleEffectsPlugin::default()))
```

Two things to get right:

- `EffectFilesPlugin` must be added before `DefaultPlugins`. Bevy fixes its asset sources
  when its asset plugin is added, so the other order panics with a message that says so.
- A directory that does not exist loads nothing and says nothing. If no effect appears,
  check the path first.

## Spawn from a directory's file

Spawn an effect by its name or by its file's path in the source:

```rust
{{#include ../../../crates/bevy_simple_effects/examples/code_effect.rs:setup}}
```

The first effect, `streak_fountain`, is the one written in Rust. The second is a preset's
file. By path, the entity plays that file's definition whatever the registry holds under its
name. By name, it plays what the registry holds: the last file or Rust definition that was
registered under the name.

## Hot reload

With `.hot_reload(true)` the directory is polled every 250 ms. A changed file is read again
and the running effects of it take the new definition. They keep their particles when the
change leaves the effect's structure as it was: the same emitters by name and order with the
same capacities, the same looks and the same kinds of lights. That is the usual case while
tuning numbers. Another change builds the effect anew.

So you can leave the game running, edit a file in a text editor or in the effect editor, and
watch the change.

## When a file is wrong

Files are checked when they load: the curves, the whole definition, the looks' names, and
any field the format does not know. An error names the file and the line
(`FILE:LINE[:COL]: …`), is logged, and is sent as the message `EffectFileEvent::Failed`.
Nothing panics. A file that stops reading during a hot reload leaves the running effect as
it was.

Fields added to the format later have defaults, so an older file keeps reading the same.

## Effects in Rust

A definition can also be built in code and registered by name. Nothing is loaded then, and
the effect is part of your binary:

```rust
{{#include ../../../crates/bevy_simple_effects/examples/code_effect.rs:def}}
```

`register_effect` puts it into the registry. It is a method of the trait
`SimpleEffectsApp`, which the imports above bring into scope. The core is re-exported by the
adapter as `bevy_simple_effects::simple_effects`, so one dependency is enough.

You need not write this by hand. The editor exports any effect as Rust: its export (the `E`
key) writes `NAME.ron` and `NAME.rs` into its export directory. The `.rs` file holds a
function `def()` that returns the definition as struct literals, the same definition bit for
bit as the file's.

Files and Rust mix freely. A common split is files while an effect is being tuned, because
they reload, and either form once it is done.

The four blocks from the example are the whole of
[`code_effect.rs`](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/examples/code_effect.rs).

## Read on

- [Making an effect in the editor](editor.md): how to make and save a file.
- The adapter's
  [README](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/README.md#the-file-format)
  lists every field of the format, which ones are optional, and the shapes and fields in
  their RON forms.
