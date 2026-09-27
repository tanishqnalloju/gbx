//! gbx library — ACP backends, skill federation, and four orchestration layers.
//!
//! Layers: model, harness, mode, jev (plus acp client + skills importers).

pub mod acp;
pub mod cli;
pub mod config;
pub mod harness;
pub mod jev;
pub mod model;
pub mod modes;
pub mod output;
pub mod plugins;
pub mod permission;
pub mod policy;
pub mod sandbox;
pub mod session;
pub mod skills;
pub mod tools;
pub mod tui;
