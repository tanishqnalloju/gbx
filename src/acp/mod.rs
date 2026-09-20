//! Agent Client Protocol (ACP) — stdio JSON-RPC client + backends.
//!
//! Official `agent-client-protocol` crates require rustc ≥ 1.88; gbx targets
//! rustc 1.85, so this module is a minimal hand-rolled client.

pub mod backends;
pub mod client;
pub mod commands;
pub mod doctor;
pub mod protocol;
pub mod reverse;

pub use client::{AcpSession, LaunchSpec};
pub use protocol::PROTOCOL_VERSION;
pub use reverse::AllowPolicy;
