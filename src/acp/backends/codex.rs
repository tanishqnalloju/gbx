//! Codex ACP backend — `npx -y @agentclientprotocol/codex-acp`
//!
//! Env (document; never print values):
//! - `CODEX_API_KEY` or `OPENAI_API_KEY`
//! - `CODEX_PATH` (optional path to codex binary)
//! - `OPENAI_BASE_URL` (optional)

use crate::acp::backends::{empty_env, AcpBackend};
use crate::acp::client::LaunchSpec;
use crate::config::AcpBackendConfig;

pub struct CodexBackend;

impl AcpBackend for CodexBackend {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn launch_spec(&self, cfg: &AcpBackendConfig) -> LaunchSpec {
        let program = cfg
            .command
            .clone()
            .unwrap_or_else(|| "npx".into());
        let args = if cfg.args.is_empty() {
            vec!["-y".into(), "@agentclientprotocol/codex-acp".into()]
        } else {
            cfg.args.clone()
        };
        LaunchSpec {
            program,
            args,
            env: cfg.env.clone().into_iter().chain(empty_env()).collect(),
            cwd: cfg.cwd.clone(),
        }
    }

    fn env_keys(&self) -> &'static [&'static str] {
        &["CODEX_API_KEY", "OPENAI_API_KEY", "CODEX_PATH", "OPENAI_BASE_URL"]
    }

    fn notes(&self) -> &'static str {
        "Launch: npx -y @agentclientprotocol/codex-acp (alt package name if registry differs: @zed-industries/codex-acp). Needs Node/npx + Codex/OpenAI credentials."
    }
}
