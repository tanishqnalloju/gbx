//! Grok ACP backend — `grok [--no-auto-update] agent [--always-approve] [-m MODEL] stdio`
//!
//! Flag order matters (xAI CLI):
//! - `--no-auto-update` is a *global* flag (before `agent`)
//! - `--always-approve` and `-m` sit between `agent` and `stdio`
//!
//! Auth: `XAI_API_KEY` or `grok login` (cached_token).

use crate::acp::backends::{forward_env_keys, AcpBackend};
use crate::acp::client::LaunchSpec;
use crate::config::AcpBackendConfig;

pub struct GrokBackend;

impl AcpBackend for GrokBackend {
    fn id(&self) -> &'static str {
        "grok"
    }

    fn launch_spec(&self, cfg: &AcpBackendConfig) -> LaunchSpec {
        let program = cfg.command.clone().unwrap_or_else(|| "grok".into());
        let args = if !cfg.args.is_empty() {
            // User override wins entirely.
            cfg.args.clone()
        } else {
            let mut args: Vec<String> = Vec::new();
            if cfg.no_auto_update.unwrap_or(false) {
                args.push("--no-auto-update".into());
            }
            args.push("agent".into());
            if cfg.always_approve.unwrap_or(false) {
                args.push("--always-approve".into());
            }
            if let Some(model) = cfg.model.as_ref().filter(|m| !m.is_empty()) {
                args.push("-m".into());
                args.push(model.clone());
            }
            args.push("stdio".into());
            args
        };
        let mut env = cfg.env.clone();
        forward_env_keys(&mut env, self.env_keys());
        LaunchSpec {
            program,
            args,
            env,
            cwd: cfg.cwd.clone(),
        }
    }

    fn env_keys(&self) -> &'static [&'static str] {
        &["XAI_API_KEY", "OPENAI_API_KEY"]
    }

    fn notes(&self) -> &'static str {
        "Launch: grok [--no-auto-update] agent [--always-approve] [-m MODEL] stdio. Auth via XAI_API_KEY or `grok login`."
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AcpBackendConfig;

    #[test]
    fn flag_order_always_approve_and_model() {
        let mut cfg = AcpBackendConfig::defaults_for("grok");
        cfg.always_approve = Some(true);
        cfg.no_auto_update = Some(true);
        cfg.model = Some("grok-4.7".into());
        let spec = GrokBackend.launch_spec(&cfg);
        assert_eq!(
            spec.args,
            vec![
                "--no-auto-update".to_string(),
                "agent".to_string(),
                "--always-approve".to_string(),
                "-m".to_string(),
                "grok-4.7".to_string(),
                "stdio".to_string(),
            ]
        );
    }

    #[test]
    fn plain_stdio() {
        let cfg = AcpBackendConfig::defaults_for("grok");
        let spec = GrokBackend.launch_spec(&cfg);
        assert_eq!(spec.args, vec!["agent".to_string(), "stdio".to_string()]);
    }
}
