//! Grok ACP backend — `grok agent stdio`
//!
//! Optional flags from config: `--always-approve`, `--no-auto-update`.
//! Env / auth: `XAI_API_KEY` or `grok login`.

use crate::acp::backends::AcpBackend;
use crate::acp::client::LaunchSpec;
use crate::config::AcpBackendConfig;

pub struct GrokBackend;

impl AcpBackend for GrokBackend {
    fn id(&self) -> &'static str {
        "grok"
    }

    fn launch_spec(&self, cfg: &AcpBackendConfig) -> LaunchSpec {
        let program = cfg.command.clone().unwrap_or_else(|| "grok".into());
        let mut args = if cfg.args.is_empty() {
            vec!["agent".into(), "stdio".into()]
        } else {
            cfg.args.clone()
        };
        if cfg.always_approve.unwrap_or(false) && !args.iter().any(|a| a == "--always-approve") {
            args.push("--always-approve".into());
        }
        if cfg.no_auto_update.unwrap_or(false) && !args.iter().any(|a| a == "--no-auto-update") {
            args.push("--no-auto-update".into());
        }
        LaunchSpec {
            program,
            args,
            env: cfg.env.clone(),
            cwd: cfg.cwd.clone(),
        }
    }

    fn env_keys(&self) -> &'static [&'static str] {
        &["XAI_API_KEY", "OPENAI_API_KEY"]
    }

    fn notes(&self) -> &'static str {
        "Launch: grok agent stdio [--always-approve] [--no-auto-update]. Auth via XAI_API_KEY or `grok login`."
    }
}
