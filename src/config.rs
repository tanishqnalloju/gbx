//! Config merge: ~/.gbx/config.toml + .gbx/config.toml

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Jev decision thresholds (owned by gbx, not the TypeSafe service).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JevThresholds {
    /// Minimum confidence to accept a noul "allow/yes" answer
    #[serde(default = "default_noul_allow")]
    pub noul_allow: f64,
    /// Minimum confidence to accept a noul "deny/no" answer
    #[serde(default = "default_noul_deny")]
    pub noul_deny: f64,
    /// Minimum confidence for choice answers
    #[serde(default = "default_choice_confidence_min")]
    pub choice_confidence_min: f64,
}

fn default_noul_allow() -> f64 { 0.85 }
fn default_noul_deny() -> f64 { 0.85 }
fn default_choice_confidence_min() -> f64 { 0.6 }
fn default_harness() -> String { "auto-router".into() }

impl Default for JevThresholds {
    fn default() -> Self {
        Self {
            noul_allow: default_noul_allow(),
            noul_deny: default_noul_deny(),
            choice_confidence_min: default_choice_confidence_min(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_harness")]
    pub default_harness: String,

    #[serde(default)]
    pub jev: JevThresholds,

    /// OpenAI-compatible base URL (default xAI)
    #[serde(default = "default_model_base")]
    pub model_base_url: String,

    #[serde(default = "default_model_name")]
    pub model: String,

    /// Path override for bundled jev packs (defaults to packs/jev next to CWD or install)
    pub packs_dir: Option<PathBuf>,
}

fn default_model_base() -> String { "https://api.x.ai/v1".into() }
fn default_model_name() -> String { "grok-4".into() }

impl Default for Config {
    fn default() -> Self {
        Self {
            default_harness: default_harness(),
            jev: JevThresholds::default(),
            model_base_url: default_model_base(),
            model: default_model_name(),
            packs_dir: None,
        }
    }
}

impl Config {
    pub fn load() -> Result<Self> {
        let mut cfg = Config::default();
        if let Some(home) = dirs::home_dir() {
            let user = home.join(".gbx").join("config.toml");
            if user.exists() {
                cfg = merge_file(&cfg, &user)?;
            }
        }
        let project = PathBuf::from(".gbx").join("config.toml");
        if project.exists() {
            cfg = merge_file(&cfg, &project)?;
        }
        Ok(cfg)
    }

    pub fn packs_dir(&self) -> PathBuf {
        self.packs_dir
            .clone()
            .unwrap_or_else(|| PathBuf::from("packs/jev"))
    }

    pub fn project_modes_dir() -> PathBuf {
        PathBuf::from(".gbx").join("modes")
    }

    pub fn project_harnesses_dir() -> PathBuf {
        PathBuf::from(".gbx").join("harnesses")
    }

    pub fn user_harnesses_dir() -> Option<PathBuf> {
        dirs::home_dir().map(|h| h.join(".gbx").join("harnesses"))
    }
}

fn merge_file(base: &Config, path: &Path) -> Result<Config> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("read config {}", path.display()))?;
    let overlay: ConfigOverlay = toml::from_str(&text)
        .with_context(|| format!("parse config {}", path.display()))?;
    Ok(overlay.apply(base))
}

#[derive(Debug, Default, Deserialize)]
struct ConfigOverlay {
    default_harness: Option<String>,
    jev: Option<JevThresholds>,
    model_base_url: Option<String>,
    model: Option<String>,
    packs_dir: Option<PathBuf>,
}

impl ConfigOverlay {
    fn apply(self, base: &Config) -> Config {
        Config {
            default_harness: self.default_harness.unwrap_or_else(|| base.default_harness.clone()),
            jev: self.jev.unwrap_or_else(|| base.jev.clone()),
            model_base_url: self.model_base_url.unwrap_or_else(|| base.model_base_url.clone()),
            model: self.model.unwrap_or_else(|| base.model.clone()),
            packs_dir: self.packs_dir.or_else(|| base.packs_dir.clone()),
        }
    }
}
