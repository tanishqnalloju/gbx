//! Model provider kinds and defaults.

use std::str::FromStr;

use anyhow::{bail, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Xai,
    Openai,
    Anthropic,
}

impl ProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Xai => "xai",
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::Xai => "https://api.x.ai/v1",
            Self::Openai => "https://api.openai.com/v1",
            Self::Anthropic => "https://api.anthropic.com",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Xai => "grok-4.7",
            Self::Openai => "gpt-4o",
            Self::Anthropic => "claude-sonnet-4-5",
        }
    }

    pub fn api_key_envs(self) -> &'static [&'static str] {
        match self {
            Self::Xai => &["XAI_API_KEY"],
            Self::Openai => &["OPENAI_API_KEY"],
            Self::Anthropic => &["ANTHROPIC_API_KEY"],
        }
    }
}

impl FromStr for ProviderKind {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "xai" | "grok" => Ok(Self::Xai),
            "openai" | "oai" => Ok(Self::Openai),
            "anthropic" | "claude" => Ok(Self::Anthropic),
            other => bail!("unknown model provider `{other}` (xai|openai|anthropic)"),
        }
    }
}

impl std::fmt::Display for ProviderKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Resolve API key from env for a provider. Never log the value.
pub fn resolve_api_key(provider: ProviderKind) -> Option<String> {
    for key in provider.api_key_envs() {
        if let Ok(v) = std::env::var(key) {
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    // xAI sometimes documented with OPENAI_API_KEY against api.x.ai — only for xai as soft fallback
    if provider == ProviderKind::Xai {
        if let Ok(v) = std::env::var("OPENAI_API_KEY") {
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

pub fn api_key_present(provider: ProviderKind) -> bool {
    resolve_api_key(provider).is_some()
}
