//! Sandbox policy (stub — no real isolation in phase-1).

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SandboxMode {
    Off,
    #[default]
    Workspace,
    ReadOnly,
    Strict,
}

impl SandboxMode {
    pub fn description(self) -> &'static str {
        match self {
            Self::Off => "no sandbox (full host access — stub)",
            Self::Workspace => "workspace-scoped writes (stub)",
            Self::ReadOnly => "read-only filesystem (stub)",
            Self::Strict => "strict isolation (stub)",
        }
    }
}
