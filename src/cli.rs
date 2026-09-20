//! CLI surface (clap).

use clap::{Parser, Subcommand, ValueEnum};
use crate::sandbox::SandboxMode;

#[derive(Debug, Clone, Parser)]
#[command(name = "gbx", version, about = "gbx — terminal coding agent")]
pub struct Cli {
    /// Non-interactive prompt (stub run)
    #[arg(short = 'p', long = "prompt")]
    pub prompt: Option<String>,

    /// Session/permission mode name
    #[arg(long)]
    pub mode: Option<String>,

    /// Harness name (default from config: auto-router)
    #[arg(long)]
    pub harness: Option<String>,

    /// Approve all tool calls without asking
    #[arg(long)]
    pub always_approve: bool,

    /// Sandbox policy
    #[arg(long, value_enum, default_value_t = SandboxMode::Workspace)]
    pub sandbox: SandboxMode,

    /// Output format
    #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
    pub output_format: OutputFormat,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Clone, Subcommand)]
pub enum Commands {
    /// Agent protocol / stdio
    Agent {
        #[command(subcommand)]
        command: AgentCommands,
    },
    /// List or show modes
    Modes {
        /// Optional mode name to show
        name: Option<String>,
    },
    /// List or show harnesses
    Harnesses {
        /// Optional harness name to show
        name: Option<String>,
    },
    /// Jev / TypeSafe System One utilities
    Jev {
        #[command(subcommand)]
        command: JevCommands,
    },
}

#[derive(Debug, Clone, Subcommand)]
pub enum AgentCommands {
    /// Stdio ACP-style loop (stub)
    Stdio,
}

#[derive(Debug, Clone, Subcommand)]
pub enum JevCommands {
    /// Report typesafe CLI / API key presence (never prints secrets)
    Doctor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Text,
    Json,
}
