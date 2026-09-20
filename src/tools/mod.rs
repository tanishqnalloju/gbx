//! Tool stubs: read write edit glob grep bash web_fetch todo subagent.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolName {
    Read,
    Write,
    Edit,
    Glob,
    Grep,
    Bash,
    WebFetch,
    Todo,
    Subagent,
}

impl ToolName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Edit => "edit",
            Self::Glob => "glob",
            Self::Grep => "grep",
            Self::Bash => "bash",
            Self::WebFetch => "web_fetch",
            Self::Todo => "todo",
            Self::Subagent => "subagent",
        }
    }

    pub fn all() -> &'static [ToolName] {
        &[
            Self::Read,
            Self::Write,
            Self::Edit,
            Self::Glob,
            Self::Grep,
            Self::Bash,
            Self::WebFetch,
            Self::Todo,
            Self::Subagent,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub name: ToolName,
    pub args: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub ok: bool,
    pub output: String,
    pub stub: bool,
}

pub async fn execute_stub(call: &ToolCall) -> Result<ToolResult> {
    Ok(ToolResult {
        ok: true,
        output: format!("[stub tool={}] args={}", call.name.as_str(), call.args),
        stub: true,
    })
}

pub async fn execute_real_not_implemented(_call: &ToolCall) -> Result<ToolResult> {
    bail!("real tool execution not implemented in phase-1")
}
