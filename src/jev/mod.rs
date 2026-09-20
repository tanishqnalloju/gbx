//! Jev — TypeSafe System One typed questions (noul / choice / score).
//!
//! Invoke `typesafe` CLI first; HTTP fallback POST https://api.typesafe.ai/v1/systemone
//! with TYPESAFE_API_KEY. Thresholds live in gbx config, not the service.
//! State/questions under $TMPDIR; never print or commit secrets.

pub mod client;
pub mod doctor;
pub mod packs;
pub mod types;

pub use client::{JevClient, JevError, JevSource};
pub use packs::load_pack;
pub use types::*;
