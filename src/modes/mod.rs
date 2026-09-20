//! Mode YAML — session/permission/capability.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::permission::PermissionDefault;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Ask,
    Plan,
    Implement,
    Review,
    Research,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToolPolicy {
    #[serde(default)]
    pub allow: Vec<String>,
    #[serde(default)]
    pub deny: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct JevGates {
    #[serde(default = "default_true")]
    pub router: bool,
    #[serde(default = "default_true")]
    pub tool_gate: bool,
    #[serde(default = "default_true")]
    pub done_gate: bool,
}

fn default_true() -> bool { true }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mode {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub capability: Capability,
    #[serde(default)]
    pub tools: ToolPolicy,
    #[serde(default)]
    pub permission_default: PermissionDefault,
    #[serde(default)]
    pub jev_gates: JevGates,
    pub model: Option<String>,
    pub system_prompt_extra: Option<String>,
    #[serde(default)]
    pub plan_required: bool,
}

pub fn load_mode(path: &Path) -> Result<Mode> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("read mode {}", path.display()))?;
    let mode: Mode = serde_yaml::from_str(&text)
        .with_context(|| format!("parse mode {}", path.display()))?;
    Ok(mode)
}

pub fn discover_modes(_config: &Config) -> Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    let dirs = [
        Config::project_modes_dir(),
        PathBuf::from("examples/.gbx/modes"),
    ];
    for dir in dirs {
        if !dir.exists() {
            continue;
        }
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("yaml") | Some("yml")
            ) {
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown")
                    .to_string();
                out.push((name, path));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.dedup_by(|a, b| a.0 == b.0);
    Ok(out)
}

pub fn list_or_show(config: &Config, name: Option<&str>) -> Result<()> {
    let modes = discover_modes(config)?;
    if let Some(n) = name {
        let found = modes.iter().find(|(name, _)| name == n);
        match found {
            Some((_, path)) => {
                let mode = load_mode(path)?;
                println!("{}", serde_yaml::to_string(&mode)?);
            }
            None => {
                anyhow::bail!("mode not found: {n}");
            }
        }
    } else {
        if modes.is_empty() {
            println!("(no modes found under .gbx/modes or examples/.gbx/modes)");
        }
        for (name, path) in modes {
            println!("{name}\t{}", path.display());
        }
    }
    Ok(())
}
