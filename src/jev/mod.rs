//! Jev — TypeSafe System One typed questions (noul / choice / score).
//!
//! Live path: [`typesafe`](https://github.com/tanishqnalloju/typesafe-rust-sdk) Rust SDK
//! when `TYPESAFE_API_KEY` is set. Optional `typesafe` CLI fallback. Thresholds live in
//! gbx config, not the service. State/questions under `$TMPDIR`; never print or commit secrets.
//!
//! Jev **never** generates text, patches, or tool args — only noul / choice / score.

pub mod client;
pub mod doctor;
pub mod packs;
pub mod types;

pub use client::{JevClient, JevError, JevSource};
pub use packs::load_pack;
pub use types::*;
