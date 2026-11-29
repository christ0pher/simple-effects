//! The control interface for agents (spec `simple_effects.md` SFX-037..SFX-039; the crate's
//! `AGENTS.md`): `simple_effects_editor --control ADDR` serves JSON lines over TCP and
//! `simple_effects_editor ctl …` is its command line. Requests run through the same
//! `EditorAction` → `update` → effects path as the windows; every applied action is tagged with
//! its [`Source`] and can be watched.
//!
//! * [`protocol`]: pure: requests, plans, replies, value forms, snapshots and their diffs.
//! * [`server`]: the listener, the connections, and the systems that move requests and replies.
//! * [`cli`]: the `ctl` command line.

pub mod cli;
pub mod protocol;
pub mod server;

pub use protocol::{Request, Source, WatchSource};
