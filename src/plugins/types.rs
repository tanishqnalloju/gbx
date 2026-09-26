//! Normalized plugin record (Cursor / Claude plugin packs).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::skills::types::SkillTrust;

/// Author block from Cursor / Claude plugin.json (name may be string or object).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct PluginAuthor {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

/// Parsed `.cursor-plugin/plugin.json` / `.claude-plugin/plugin.json` fields we care about.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct PluginManifest {
    pub name: String,
    #[serde(default, rename = "displayName")]
    pub display_name: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub author: Option<PluginAuthor>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub repository: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Relative path to skills dir (e.g. "./skills/").
    #[serde(default)]
    pub skills: Option<String>,
    #[serde(default)]
    pub agents: Option<String>,
    #[serde(default)]
    pub rules: Option<String>,
    /// Present when plugin declares MCP servers (object or path string) — trust-gated.
    #[serde(default, rename = "mcpServers")]
    pub mcp_servers: Option<serde_json::Value>,
    /// Preserve unknown top-level keys lightly (not required for round-trip).
    #[serde(default, skip_serializing)]
    pub raw: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginOrigin {
    /// path | marketplace | repo
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marketplace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
}

impl Default for PluginOrigin {
    fn default() -> Self {
        Self {
            kind: "path".into(),
            path: None,
            marketplace: None,
            repo: None,
        }
    }
}

/// Installed plugin under `~/.gbx/plugins/<source>/<id>/`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plugin {
    /// Plugin id (manifest name), e.g. `pstack`.
    pub id: String,
    /// Install namespace: `cursor` | `claude` | `local`.
    pub source: String,
    /// Skill list source tag used in `~/.gbx/skills/`, e.g. `plugin:pstack`.
    pub skill_source: String,
    pub root: PathBuf,
    pub manifest: PluginManifest,
    /// Skill names imported from this plugin.
    #[serde(default)]
    pub skill_names: Vec<String>,
    #[serde(default)]
    pub origin: PluginOrigin,
    #[serde(default)]
    pub trust: SkillTrust,
    /// Whether the plugin is enabled (listed skills active). Always true on import for now.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}
