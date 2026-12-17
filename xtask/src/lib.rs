//! Library half of `xtask`: pure helpers (web-app bun wiring, whether the optional
//! api exists, proxy routing) and the
//! in-process preview server, kept here so they can be unit tested.

pub mod api;
pub mod preview;
pub mod process;
pub mod skills;
pub mod web;
