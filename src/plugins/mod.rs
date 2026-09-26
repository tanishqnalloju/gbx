//! Plugin packs — Cursor / Claude marketplace layouts with bundled skills.
//!
//! Import a local `.cursor-plugin/` tree into `~/.gbx/plugins/<source>/<id>/`.
//! Bundled skills are also registered under `~/.gbx/skills/plugin:<id>/`.

pub mod commands;
pub mod manifest;
pub mod marketplaces;
pub mod store;
pub mod types;

pub use types::Plugin;
