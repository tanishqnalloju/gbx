//! Claude Code ACP backend — `npx -y @agentclientprotocol/claude-agent-acp`
//!
//! Env (document; never print values):
//! - `ANTHROPIC_API_KEY`
//! - `CLAUDE_CODE_EXECUTABLE` (optional path to `claude`)
//! - `CLAUDE_CONFIG_DIR` (optional)

use crate::acp::backends::{empty_env, AcpBackend};
use crate::acp::client::LaunchSpec;
use crate::config::AcpBackendConfig;

pub struct ClaudeBackend;

impl AcpBackend for ClaudeBackend {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn launch_spec(&self, cfg: &AcpBackendConfig) -> LaunchSpec {
        let program = cfg
            .command
            .clone()
            .unwrap_or_else(|| "npx".into());
        let args = if cfg.args.is_empty() {
            vec!["-y".into(), "@agentclientprotocol/claude-agent-acp".into()]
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
        &[
            "ANTHROPIC_API_KEY",
            "CLAUDE_CODE_EXECUTABLE",
            "CLAUDE_CONFIG_DIR",
        ]
    }

    fn notes(&self) -> &'static str {
        "Launch: npx -y @agentclientprotocol/claude-agent-acp. Needs Node/npx + ANTHROPIC_API_KEY (and optionally Claude Code CLI)."
    }
}
