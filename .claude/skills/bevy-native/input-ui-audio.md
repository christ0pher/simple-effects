# Input, UI, picking, audio, windows (Bevy 0.20.1, client side)

All of this is client-only. The client turns input into `fl_proto::Intent`s (ADR 0008); it
never changes server state directly. Crates: `bevy_input`, `bevy_window`, `bevy_winit`,
`bevy_ui`, `bevy_ui_widgets`, `bevy_input_focus`, `bevy_text`, `bevy_picking`, `bevy_audio`.
Feature collections (since 0.19): `ui` and `audio` are no longer implied by `3d`; `fl-client` uses
`default` (= `2d`, `3d`, `ui`, `audio`) so it has them.

## Need → API

| Need | Bevy 0.20 API | Usage | Read |
|---|---|---|---|
| Key/mouse state | `Res<ButtonInput<KeyCode>>`, `ButtonInput<MouseButton>` (`pressed`, `just_pressed`, `just_released`); logical keys `Key` via `KeyboardInput` messages; `AccumulatedMouseMotion`, `AccumulatedMouseScroll`; raw `MouseMotion`, `MouseWheel`, `CursorMoved` messages | | `examples/input/keyboard_input.rs`, `mouse_input.rs`, `keyboard_input_events.rs` |
| Gamepads | `Gamepad` **component** per pad (`pressed(GamepadButton::South)`, `get(GamepadAxis::LeftStickX)`), `GilrsPlugin` | | `examples/input/gamepad_input.rs` |
| Text typed | `KeyboardInput` text, IME; 0.20 splits the text field: `EditableText` (state, `bevy_text`) + `TextInput` (the widget behaviour, `bevy_ui_widgets`), with `InputFocus`, `TabNavigationPlugin`, `TabIndex`; `Escape` now blurs the field and propagates | chat, pilot name | `examples/input/char_input_events.rs`, release note and migration `text_input.md` |
| Input mapping (retail key bindings) | Bevy has **no action-mapping layer**, and third-party mappers are not allowed. Port retail's key map (`interface\KeyMap.ini` + `UserKeyMap.ini`, `docs/ini/client-ui-config.md`, `src/freelancer/Client/menu_keymap.cpp`) as data (`fl-data` resource from SQL) + one client system in `PreUpdate`/`Update` that reads `ButtonInput`/`Gamepad` and writes `Intent`s, ordered before the fixed loop (`RunFixedMainLoopSystems::BeforeFixedMainLoop`) | M4 flight controls | `examples/movement/physics_in_fixed_timestep.rs` (input → fixed step) |
| Cursor | `CursorOptions` component on the window (`grab_mode: CursorGrabMode`, `visible`), `CursorIcon` | mouse flight | `examples/input/mouse_grab.rs` |
| Windows | `Window`, `PrimaryWindow`, `WindowPlugin { primary_window, exit_condition, .. }`, `WindowResized`; window exit systems now run in `Last` | `client_app` | `examples/window/window_settings.rs` |
| UI layout | `Node` (flexbox/grid: `width: px(..)`/`percent(..)`/`Val::Px`, `position_type`, …), `ComputedNode`, `BackgroundColor`, `BorderColor`, `Outline`, `ZIndex`, `GlobalZIndex`, `UiScale`, `UiTransform`, `ScrollPosition`, `UiTargetCamera`, `ViewportNode` (camera is `Option<Entity>`), `RelativeCursorPosition`; 0.20: `Val::Em`/`Val::Rem` (`em(..)`, `rem(..)`, `RemSize` resource, `EmSize` on nodes), `BorderRadius` corners are `CornerRadius` (elliptical) | HUD, base screens (Phase 3) | `examples/ui/layout/`, `styling/`, `ui_scaling.rs`, `ui_target_camera.rs` |
| Text | `Text`, `TextSpan`, `TextFont` (`font: FontSource`, `font_size: FontSize`; 0.20 default size `FontSize::Rem(1.)`, generic families `FontSource::sans_serif()` / `GenericFontFamily`), `TextColor`, `TextLayout`; fonts as `Handle<Font>` (`Font::from_bytes` takes no family name in 0.20); layout by Parley; `InlineBox` (0.20) | infocards (Windows-1252 → `String` only here, at the UI) | `examples/ui/text/`, migrations `default_font_size_is_rem.md`, `font_source_generic_families.md` |
| Images in UI | `ImageNode` | retail HUD textures | `examples/ui/images/` |
| Buttons & widgets | headless widgets (`bevy_ui_widgets`, in `DefaultPlugins`): `Button` (widget; `bevy::ui_widgets::Button`), `Activate` event, `Checkbox`, `RadioButton`, `Slider` + `SliderValue`, `Scrollbar`, `TabList`/`Tab`/`SelectedTab` (0.20); observe `On<Activate>`; hover/press state from the `Hovered` and `Pressed` components. 0.20 deprecates `bevy::ui::widget::Button` and `Interaction` polling | menus | `examples/ui/widgets/`, migration `deprecate_button_and_interaction.md` |
| Focus / keyboard navigation | `InputFocus`, `AutoFocus`, `TabIndex`, `TabNavigationPlugin`, directional navigation | | `examples/ui/navigation/` |
| Render UI into a texture | `examples/ui/render_ui_to_texture.rs` | cockpit screens | |
| Picking (click objects/UI) | `PickingPlugin` (default), `Pickable`, observers on flat pointer events (0.20, was `On<Pointer<Click>>`): `On<PointerClick>`, `PointerOver`, `PointerOut`, `PointerPress`, `PointerRelease`, `PointerDrag*`, `PointerScroll` (pointer data in `event.pointer`, generic code via the `PointerEvent` trait); cursor icons `bevy::picking::cursor` (moved from feathers); mesh backend `MeshPickingPlugin` (not default) + `MeshPickingSettings`; direct ray casts `MeshRayCast` + `MeshRayCastSettings`; Avian backend `PhysicsPickingPlugin` | target selection by click (client: then send `Intent::SetTarget`) | `examples/picking/simple_picking.rs`, `mesh_picking.rs`, `$AVIAN/examples/picking.rs` |
| Sound | `AudioPlayer(handle)` + `PlaybackSettings::{ONCE, LOOP, DESPAWN, REMOVE}` (`PlaybackMode::{Once, Loop, Despawn, Remove}`), `AudioSource` (wav/ogg/flac/mp3 by feature), `AudioSink`/`AudioSinkPlayback` (`pause`, `play`, `stop`, `set_volume`), `GlobalVolume`, `Volume::Linear(f)` / `Volume::Decibels(db)`, `Pitch` | retail `.wav` via an asset source; retail dB attenuation → `Volume::Decibels` | `examples/audio/audio.rs`, `audio_control.rs`, `soundtrack.rs` |
| 3D sound | `SpatialListener` on the camera/ship, `PlaybackSettings { spatial: true, .. }`, `SpatialAudioSink`, `SpatialScale` | engine/weapon sounds; retail rolloff numbers if Bevy's model matches, else compute volume per tick in a client system | `examples/audio/spatial_audio_3d.rs` |
| Custom decoders | `Decodable` | retail compressed audio if needed | `examples/audio/decodable.rs` |

## Rules

- Input systems read Bevy input resources/components; never poll the OS. Mapping tables are
  data from content, the logic is a client system that emits `Intent`s.
- UI state that is game state (credits shown, cargo) comes from replicated data or
  `ServerEvent`s (`ClientEvents`), never from the session db.
- Strings from game data stay bytes until they reach `Text` (CLAUDE.md conventions).
