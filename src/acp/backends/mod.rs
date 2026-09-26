//! ACP backend adapters: Codex, Claude Code, Grok.

mod claude;
mod codex;
mod grok;

pub use claude::ClaudeBackend;
pub use codex::CodexBackend;
pub use grok::GrokBackend;

use std::collections::HashMap;

use crate::acp::client::LaunchSpec;
use crate::config::{AcpBackendConfig, Config};

/// Trait for ACP agent backends (sync launch_spec; connect via AcpSession::spawn).
pub trait AcpBackend: Send + Sync {
    fn id(&self) -> &'static str;
    fn launch_spec(&self, cfg: &AcpBackendConfig) -> LaunchSpec;
    /// Env var names relevant for doctor (never print values).
    fn env_keys(&self) -> &'static [&'static str];
    /// Short install / launch notes for doctor + README.
    fn notes(&self) -> &'static str;
}

pub fn all_backends() -> Vec<Box<dyn AcpBackend>> {
    vec![
        Box::new(CodexBackend),
        Box::new(ClaudeBackend),
        Box::new(GrokBackend),
    ]
}

pub fn backend_by_id(id: &str) -> Option<Box<dyn AcpBackend>> {
    all_backends().into_iter().find(|b| b.id() == id)
}

#[derive(Debug, Clone)]
pub struct BackendResolveStatus {
    pub program: String,
    pub program_found: bool,
    pub args: Vec<String>,
}

pub fn resolve_status(spec: &LaunchSpec) -> BackendResolveStatus {
    BackendResolveStatus {
        program: spec.program.clone(),
        program_found: which_bin(&spec.program),
        args: spec.args.clone(),
    }
}

pub fn which_bin(name: &str) -> bool {
    if name.contains('/') {
        return std::path::Path::new(name).is_file();
    }
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                let p = dir.join(name);
                p.is_file()
            })
        })
        .unwrap_or(false)
}

pub fn env_key_present(keys: &[&str]) -> Vec<(String, bool)> {
    keys.iter()
        .map(|k| ((*k).to_string(), std::env::var_os(k).is_some()))
        .collect()
}

/// Merge config overlay onto built-in defaults.
pub fn effective_backend_config(config: &Config, id: &str) -> AcpBackendConfig {
    let defaults = AcpBackendConfig::defaults_for(id);
    if let Some(overlay) = config.acp.backends.get(id) {
        AcpBackendConfig {
            enabled: overlay.enabled,
            command: overlay.command.clone().or(defaults.command),
            args: if overlay.args.is_empty() {
                defaults.args
            } else {
                overlay.args.clone()
            },
            env: {
                let mut e = defaults.env;
                e.extend(overlay.env.clone());
                e
            },
            cwd: overlay.cwd.clone().or(defaults.cwd),
            always_approve: overlay.always_approve.or(defaults.always_approve),
            no_auto_update: overlay.no_auto_update.or(defaults.no_auto_update),
            model: overlay.model.clone().or(defaults.model),
        }
    } else {
        defaults
    }
}

pub fn empty_env() -> HashMap<String, String> {
    HashMap::new()
}

/// Copy process env values for `keys` into `env` when set (never log values).
pub fn forward_env_keys(env: &mut HashMap<String, String>, keys: &[&str]) {
    for k in keys {
        if env.contains_key(*k) {
            continue;
        }
        if let Ok(v) = std::env::var(k) {
            if !v.is_empty() {
                env.insert((*k).to_string(), v);
            }
        }
    }
}
