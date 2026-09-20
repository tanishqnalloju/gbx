//! Harness YAML — pluggable agent loop definitions.
//! Full execution engine is out of scope for phase-1 (types + load + list only).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::sandbox::SandboxMode;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Jev,
    Prompt,
    Tool,
    Subagent,
    Parallel,
    Gate,
    Human,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub kind: StepKind,
    pub name: Option<String>,
    #[serde(default)]
    pub config: serde_yaml::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Harness {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub entry_mode: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub steps: Vec<Step>,
    pub stop_when: Option<String>,
    #[serde(default)]
    pub sandbox: SandboxMode,
}

pub fn load_harness(path: &Path) -> Result<Harness> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("read harness {}", path.display()))?;
    let h: Harness = serde_yaml::from_str(&text)
        .with_context(|| format!("parse harness {}", path.display()))?;
    Ok(h)
}

pub fn discover_harnesses(_config: &Config) -> Result<Vec<(String, PathBuf)>> {
    let mut dirs = vec![
        Config::project_harnesses_dir(),
        PathBuf::from("examples/.gbx/harnesses"),
    ];
    if let Some(user) = Config::user_harnesses_dir() {
        dirs.push(user);
    }
    let mut out = Vec::new();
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
    let items = discover_harnesses(config)?;
    if let Some(n) = name {
        let found = items.iter().find(|(name, _)| name == n);
        match found {
            Some((_, path)) => {
                let h = load_harness(path)?;
                println!("{}", serde_yaml::to_string(&h)?);
            }
            None => anyhow::bail!("harness not found: {n}"),
        }
    } else {
        if items.is_empty() {
            println!("(no harnesses found)");
        }
        for (name, path) in items {
            println!("{name}\t{}", path.display());
        }
        println!("default harness: {}", config.default_harness);
    }
    Ok(())
}
