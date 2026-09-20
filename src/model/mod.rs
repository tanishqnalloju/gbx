//! OpenAI-compatible model client stub (default: xAI Grok).
//!
//! NEVER use Jev to generate text, patches, or tool arguments.
//! The model layer owns plan/code/tool-arg generation.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct ModelClient {
    pub base_url: String,
    pub model: String,
    /// API key from env; never logged.
    api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub content: String,
    pub stub: bool,
}

impl ModelClient {
    pub fn from_config(base_url: &str, model: &str) -> Self {
        let api_key = std::env::var("XAI_API_KEY")
            .or_else(|_| std::env::var("OPENAI_API_KEY"))
            .ok();
        Self {
            base_url: base_url.to_string(),
            model: model.to_string(),
            api_key,
        }
    }

    /// Phase-1: returns a stub response. Real streaming is out of scope.
    pub async fn chat(&self, messages: &[ChatMessage]) -> Result<ChatResponse> {
        if self.api_key.is_none() {
            tracing::warn!("no XAI_API_KEY/OPENAI_API_KEY; model client returning stub");
        }
        let last = messages
            .last()
            .map(|m| m.content.as_str())
            .unwrap_or("");
        Ok(ChatResponse {
            content: format!("[stub model={}] echo: {}", self.model, truncate(last, 120)),
            stub: true,
        })
    }

    pub async fn stream_stub(&self, _messages: &[ChatMessage]) -> Result<()> {
        bail!("model streaming not implemented in phase-1")
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect::<String>() + "…"
    }
}
