//! simple_effects_editor's tests: the functional core without an app, the shell on a headless
//! app, its frame cap and its control server (spec docs/spec.md SFX-029,
//! SFX-030, SFX-032, SFX-035..SFX-039, SFX-068..SFX-072).

mod authoring;
mod authoring_ctl;
mod bake;
mod config;
mod control;
mod control_tcp;
mod curve_modes;
mod drafts;
mod files;
mod files_tcp;
mod floor;
mod fps;
mod gizmos;
mod gpu;
mod harness;
mod kit;
mod kit_text;
mod model;
mod scripts;
mod sheet;
mod shell;
mod simple;
mod ui_authoring;
mod ui_wiring;
mod wiring;
