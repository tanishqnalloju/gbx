//! Config merge: ~/.gbx/config.toml + .gbx/config.toml

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Jev decision thresholds (owned by gbx, not the TypeSafe service).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JevThresholds {
    #[serde(default = "default_noul_allow")]
    pub noul_allow: f64,
    #[serde(default = "default_noul_deny")]
    pub noul_deny: f64,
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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AcpConfig {
    #[serde(default)]
    pub backends: HashMap<String, AcpBackendConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcpBackendConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub always_approve: Option<bool>,
    #[serde(default)]
    pub no_auto_update: Option<bool>,
    /// Optional model id for backends that accept `-m` (e.g. Grok).
    #[serde(default)]
    pub model: Option<String>,
}

fn default_true() -> bool { true }

impl Default for AcpBackendConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            command: None,
            args: vec![],
            env: HashMap::new(),
            cwd: None,
            always_approve: None,
            no_auto_update: None,
            model: None,
        }
    }
}

impl AcpBackendConfig {
    pub fn defaults_for(id: &str) -> Self {
        match id {
            "codex" => Self {
                enabled: true,
                command: Some("npx".into()),
                args: vec!["-y".into(), "@agentclientprotocol/codex-acp".into()],
                ..Default::default()
            },
            "claude" => Self {
                enabled: true,
                command: Some("npx".into()),
                args: vec!["-y".into(), "@agentclientprotocol/claude-agent-acp".into()],
                ..Default::default()
            },
            "grok" => Self {
                enabled: true,
                command: Some("grok".into()),
                // Empty args → GrokBackend builds correct flag order.
                args: vec![],
                ..Default::default()
            },
            _ => Self::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_harness")]
    pub default_harness: String,
    #[serde(default)]
    pub jev: JevThresholds,
    #[serde(default = "default_model_provider")]
    pub model_provider: String,
    #[serde(default = "default_model_base")]
    pub model_base_url: String,
    #[serde(default = "default_model_name")]
    pub model: String,
    pub packs_dir: Option<PathBuf>,
    #[serde(default)]
    pub acp: AcpConfig,
}

fn default_model_base() -> String { "https://api.x.ai/v1".into() }
fn default_model_provider() -> String { "xai".into() }
fn default_model_name() -> String { "grok-4.7".into() }

impl Default for Config {
    fn default() -> Self {
        Self {
            default_harness: default_harness(),
            jev: JevThresholds::default(),
            model_provider: default_model_provider(),
            model_base_url: default_model_base(),
            model: default_model_name(),
            packs_dir: None,
            acp: AcpConfig::default(),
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
        self.packs_dir.clone().unwrap_or_else(|| PathBuf::from("packs/jev"))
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
    model_provider: Option<String>,
    model_base_url: Option<String>,
    model: Option<String>,
    packs_dir: Option<PathBuf>,
    acp: Option<AcpConfig>,
}

impl ConfigOverlay {
    fn apply(self, base: &Config) -> Config {
        let acp = match self.acp {
            Some(overlay) => {
                let mut backends = base.acp.backends.clone();
                for (k, v) in overlay.backends {
                    backends.insert(k, v);
                }
                AcpConfig { backends }
            }
            None => base.acp.clone(),
        };
        Config {
            default_harness: self.default_harness.unwrap_or_else(|| base.default_harness.clone()),
            jev: self.jev.unwrap_or_else(|| base.jev.clone()),
            model_provider: self.model_provider.unwrap_or_else(|| base.model_provider.clone()),
            model_base_url: self.model_base_url.unwrap_or_else(|| base.model_base_url.clone()),
            model: self.model.unwrap_or_else(|| base.model.clone()),
            packs_dir: self.packs_dir.or_else(|| base.packs_dir.clone()),
            acp,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_defaults_codex_claude_grok() {
        let codex = AcpBackendConfig::defaults_for("codex");
        assert_eq!(codex.command.as_deref(), Some("npx"));
        assert!(codex.args.iter().any(|a| a.contains("codex-acp")));
        let claude = AcpBackendConfig::defaults_for("claude");
        assert!(claude.args.iter().any(|a| a.contains("claude-agent-acp")));
        let grok = AcpBackendConfig::defaults_for("grok");
        assert_eq!(grok.command.as_deref(), Some("grok"));
        assert!(grok.args.is_empty());
    }

    #[test]
    fn parse_acp_toml_overlay() {
        let text = r#"
[acp.backends.codex]
enabled = true
command = "npx"
args = ["-y", "@agentclientprotocol/codex-acp"]

[acp.backends.grok]
command = "grok"
args = ["agent", "stdio"]
always_approve = true
"#;
        let overlay: ConfigOverlay = toml::from_str(text).unwrap();
        let cfg = overlay.apply(&Config::default());
        assert!(cfg.acp.backends.contains_key("codex"));
        assert_eq!(cfg.acp.backends["grok"].always_approve, Some(true));
    }
}
