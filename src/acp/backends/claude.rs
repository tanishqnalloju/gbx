//! Claude Code ACP backend — `npx -y @agentclientprotocol/claude-agent-acp`
//!
//! Env (document; never print values):
//! - `ANTHROPIC_API_KEY`
//! - `CLAUDE_CODE_EXECUTABLE`, `CLAUDE_CONFIG_DIR`
//!
//! Optional: override args to include `--cli` to gateway the Claude Code CLI.

use crate::acp::backends::{forward_env_keys, AcpBackend};
use crate::acp::client::LaunchSpec;
use crate::config::AcpBackendConfig;

pub struct ClaudeBackend;

impl AcpBackend for ClaudeBackend {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn launch_spec(&self, cfg: &AcpBackendConfig) -> LaunchSpec {
        let program = cfg.command.clone().unwrap_or_else(|| "npx".into());
        let args = if cfg.args.is_empty() {
            vec!["-y".into(), "@agentclientprotocol/claude-agent-acp".into()]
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
            "ANTHROPIC_API_KEY",
            "CLAUDE_CODE_EXECUTABLE",
            "CLAUDE_CONFIG_DIR",
        ]
    }

    fn notes(&self) -> &'static str {
        "Launch: npx -y @agentclientprotocol/claude-agent-acp (npm ~0.81+). Optional args override with `--cli` for Claude Code CLI gateway. Needs ANTHROPIC_API_KEY."
    }
}
