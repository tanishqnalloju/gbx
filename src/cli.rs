//! CLI surface (clap).

use clap::{Parser, Subcommand, ValueEnum};
use crate::sandbox::SandboxMode;

#[derive(Debug, Clone, Parser)]
#[command(
    name = "gbx",
    version,
    about = "gbx — ACP hub + skill federation + YAML harnesses / Jev gates"
)]
pub struct Cli {
    #[arg(short = 'p', long = "prompt", global = true)]
    pub prompt: Option<String>,
    #[arg(long, global = true)]
    pub mode: Option<String>,
    #[arg(long, global = true)]
    pub harness: Option<String>,
    #[arg(long, global = true)]
    pub always_approve: bool,
    #[arg(long, value_enum, default_value_t = SandboxMode::Workspace, global = true)]
    pub sandbox: SandboxMode,
    /// text (default) or json final result; streaming-json is TODO
    #[arg(long, value_enum, default_value_t = OutputFormat::Text, global = true)]
    pub output_format: OutputFormat,
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Clone, Subcommand)]
pub enum Commands {
    /// Connect to Codex / Claude / Grok over Agent Client Protocol (ACP)
    Acp {
        #[command(subcommand)]
        command: AcpCommands,
    },
    /// Import and list skills from Codex / Claude / Grok / Cursor marketplaces
    Skills {
        #[command(subcommand)]
        command: SkillsCommands,
    },
    /// Discover / import Cursor (and Claude) plugin packs with bundled skills
    Plugins {
        #[command(subcommand)]
        command: PluginsCommands,
    },
    /// Agent protocol / stdio (legacy alias)
    Agent {
        #[command(subcommand)]
        command: AgentCommands,
    },
    /// List built-in / project modes, or show one by name
    #[command(visible_alias = "mode")]
    Modes { name: Option<String> },
    /// List built-in / project harnesses, or show one by name
    #[command(visible_alias = "harness")]
    Harnesses { name: Option<String> },
    Jev {
        #[command(subcommand)]
        command: JevCommands,
    },
    /// Show configured model providers (never prints API key values)
    Models {
        /// Call provider list-models API when a key is set
        #[arg(long)]
        probe: bool,
    },
    /// Interactive line-oriented TUI (transcript + prompt + slash commands)
    Tui,
}

#[derive(Debug, Clone, Subcommand)]
pub enum AcpCommands {
    /// Show configured backends and whether binaries resolve
    List,
    /// Check npx/node/grok and env key presence (never prints secrets)
    Doctor,
    /// Spawn backend, run initialize handshake, print capabilities
    Connect {
        backend: String,
        #[arg(long)]
        prompt: Option<String>,
        #[arg(long)]
        always_approve: bool,
    },
}

#[derive(Debug, Clone, Subcommand)]
pub enum SkillsCommands {
    List,
    Import {
        path_or_url: String,
        #[arg(long)]
        trust: bool,
    },
    Marketplaces,
}

#[derive(Debug, Clone, Subcommand)]
pub enum PluginsCommands {
    /// List plugins installed under ~/.gbx/plugins/
    List,
    /// Import a local .cursor-plugin / .claude-plugin pack
    Import {
        path: String,
        /// Allow scripts / hooks / MCP declared by the plugin (disabled by default)
        #[arg(long)]
        trust: bool,
    },
    /// Show one installed plugin by id (e.g. pstack)
    Show {
        id: String,
    },
    /// Known Cursor / Claude / Codex plugin marketplace notes
    Marketplaces,
}

#[derive(Debug, Clone, Subcommand)]
pub enum AgentCommands {
    Stdio,
}

#[derive(Debug, Clone, Subcommand)]
pub enum JevCommands {
    /// Report key / CLI / packs presence (never prints secrets)
    Doctor {
        /// Dry-run one noul via typesafe SDK when TYPESAFE_API_KEY is set
        #[arg(long)]
        probe: bool,
    },
}

/// Headless / interactive output shape.
///
/// `streaming-json` (NDJSON events) is TODO — use `json` for one final object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    /// Clean human-readable text (default).
    Text,
    /// One JSON object for the final run result.
    Json,
}
