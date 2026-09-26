//! Codex ACP backend — `npx -y @agentclientprotocol/codex-acp`
//!
//! Env (document; never print values):
//! - `CODEX_API_KEY` or `OPENAI_API_KEY`
//! - `CODEX_PATH`, `OPENAI_BASE_URL`, `CODEX_CONFIG`
//! - `MODEL_PROVIDER`, `INITIAL_AGENT_MODE`, `NO_BROWSER`
//! - `DEFAULT_AUTH_REQUEST`, `APP_SERVER_LOGS`

use crate::acp::backends::{forward_env_keys, AcpBackend};
use crate::acp::client::LaunchSpec;
use crate::config::AcpBackendConfig;

pub struct CodexBackend;

impl AcpBackend for CodexBackend {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn launch_spec(&self, cfg: &AcpBackendConfig) -> LaunchSpec {
        let program = cfg.command.clone().unwrap_or_else(|| "npx".into());
        let args = if cfg.args.is_empty() {
            vec!["-y".into(), "@agentclientprotocol/codex-acp".into()]
        } else {
            cfg.args.clone()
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
        &[
            "CODEX_API_KEY",
            "OPENAI_API_KEY",
            "CODEX_PATH",
            "OPENAI_BASE_URL",
            "CODEX_CONFIG",
            "MODEL_PROVIDER",
            "INITIAL_AGENT_MODE",
            "NO_BROWSER",
            "DEFAULT_AUTH_REQUEST",
            "APP_SERVER_LOGS",
        ]
    }

    fn notes(&self) -> &'static str {
        "Launch: npx -y @agentclientprotocol/codex-acp (npm ~1.13+). Needs Node/npx + Codex/OpenAI credentials. Optional: CODEX_CONFIG, MODEL_PROVIDER, INITIAL_AGENT_MODE, NO_BROWSER."
    }
}
