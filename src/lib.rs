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

/// Test-only helpers shared across modules.
#[cfg(test)]
pub mod test_support {
    use std::sync::{Mutex, MutexGuard};

    static CWD_LOCK: Mutex<()> = Mutex::new(());

    /// Serialize tests that mutate process cwd or resolve relative discovery paths.
    ///
    /// `std::env::set_current_dir` is process-global; without this lock, ACP reverse
    /// tests that chdir into a tempdir race with harness/modes discovery (relative
    /// `examples/.gbx/…` / `.gbx/…`) and flake with ENOENT.
    pub fn cwd_lock() -> MutexGuard<'static, ()> {
        CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }
}
