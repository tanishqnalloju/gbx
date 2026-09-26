//! HTTP model client (OpenAI-compatible + Anthropic Messages).

use anyhow::{anyhow, bail, Context, Result};
use reqwest::Client;
use serde_json::{json, Value};

use super::provider::{api_key_present, resolve_api_key, ProviderKind};
use super::types::{ChatMessage, ChatOptions, ChatResponse, ModelInfo, ToolCall};
use crate::config::Config;

#[derive(Debug, Clone)]
pub struct ModelClient {
    pub provider: ProviderKind,
    pub base_url: String,
    pub model: String,
    http: Client,
}

impl ModelClient {
    pub fn from_config(config: &Config) -> Result<Self> {
        let provider: ProviderKind = config.model_provider.parse()?;
        let base_url = if config.model_base_url.trim().is_empty() {
            provider.default_base_url().to_string()
        } else {
            config.model_base_url.trim_end_matches('/').to_string()
        };
        let model = if config.model.trim().is_empty() {
            provider.default_model().to_string()
        } else {
            config.model.clone()
        };
        Ok(Self {
            provider,
            base_url,
            model,
            http: Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .build()
                .context("build reqwest client")?,
        })
    }

    pub fn api_key_set(&self) -> bool {
        api_key_present(self.provider)
    }

    fn require_key(&self) -> Result<String> {
        resolve_api_key(self.provider).ok_or_else(|| {
            let envs = self.provider.api_key_envs().join(" or ");
            anyhow!(
                "no API key for provider `{}` (set {envs}; values are never printed)",
                self.provider
            )
        })
    }

    pub async fn chat(
        &self,
        messages: &[ChatMessage],
        opts: &ChatOptions,
    ) -> Result<ChatResponse> {
        let key = self.require_key()?;
        match self.provider {
            ProviderKind::Xai | ProviderKind::Openai => {
                self.chat_openai_compat(&key, messages, opts).await
            }
            ProviderKind::Anthropic => self.chat_anthropic(&key, messages, opts).await,
        }
    }

    async fn chat_openai_compat(
        &self,
        key: &str,
        messages: &[ChatMessage],
        opts: &ChatOptions,
    ) -> Result<ChatResponse> {
        let url = format!("{}/chat/completions", self.base_url);
        let mut body = json!({
            "model": self.model,
            "messages": messages,
        });
        if let Some(tools) = &opts.tools {
            body["tools"] = serde_json::to_value(tools)?;
        }
        if let Some(t) = opts.temperature {
            body["temperature"] = json!(t);
        }
        if let Some(m) = opts.max_tokens {
            body["max_tokens"] = json!(m);
        }

        let resp = self
            .http
            .post(&url)
            .bearer_auth(key)
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
            .with_context(|| format!("POST {url}"))?;

        let status = resp.status();
        let raw: Value = resp.json().await.context("decode chat response JSON")?;
        if !status.is_success() {
            let msg = raw
                .pointer("/error/message")
                .and_then(|v| v.as_str())
                .unwrap_or("chat request failed");
            bail!("{} chat HTTP {}: {}", self.provider, status.as_u16(), msg);
        }

        parse_openai_chat_response(&raw, &self.model, self.provider.as_str())
    }

    async fn chat_anthropic(
        &self,
        key: &str,
        messages: &[ChatMessage],
        opts: &ChatOptions,
    ) -> Result<ChatResponse> {
        let url = format!("{}/v1/messages", self.base_url.trim_end_matches('/'));
        let mut system = String::new();
        let mut anth_msgs: Vec<Value> = Vec::new();
        for m in messages {
            match m.role.as_str() {
                "system" => {
                    if !system.is_empty() {
                        system.push('\n');
                    }
                    system.push_str(&m.content);
                }
                "assistant" => {
                    anth_msgs.push(json!({
                        "role": "assistant",
                        "content": m.content,
                    }));
                }
                _ => {
                    anth_msgs.push(json!({
                        "role": "user",
                        "content": m.content,
                    }));
                }
            }
        }
        let max_tokens = opts.max_tokens.unwrap_or(4096);
        let mut body = json!({
            "model": self.model,
            "max_tokens": max_tokens,
            "messages": anth_msgs,
        });
        if !system.is_empty() {
            body["system"] = json!(system);
        }
        if let Some(t) = opts.temperature {
            body["temperature"] = json!(t);
        }

        let resp = self
            .http
            .post(&url)
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
            .with_context(|| format!("POST {url}"))?;

        let status = resp.status();
        let raw: Value = resp.json().await.context("decode anthropic JSON")?;
        if !status.is_success() {
            let msg = raw
                .pointer("/error/message")
                .and_then(|v| v.as_str())
                .unwrap_or("anthropic request failed");
            bail!("anthropic HTTP {}: {}", status.as_u16(), msg);
        }

        parse_anthropic_response(&raw, &self.model)
    }

    pub async fn list_models(&self) -> Result<Vec<ModelInfo>> {
        let key = self.require_key()?;
        match self.provider {
            ProviderKind::Anthropic => Ok(vec![ModelInfo {
                id: self.model.clone(),
                owned_by: Some("anthropic".into()),
            }]),
            ProviderKind::Xai | ProviderKind::Openai => {
                let url = format!("{}/models", self.base_url);
                let resp = self
                    .http
                    .get(&url)
                    .bearer_auth(&key)
                    .send()
                    .await
                    .with_context(|| format!("GET {url}"))?;
                let status = resp.status();
                let raw: Value = resp.json().await.context("decode models JSON")?;
                if !status.is_success() {
                    bail!("models HTTP {}", status.as_u16());
                }
                let mut out = Vec::new();
                if let Some(arr) = raw.get("data").and_then(|d| d.as_array()) {
                    for item in arr {
                        if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                            out.push(ModelInfo {
                                id: id.to_string(),
                                owned_by: item
                                    .get("owned_by")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string()),
                            });
                        }
                    }
                }
                Ok(out)
            }
        }
    }
}

pub fn parse_openai_chat_response(
    raw: &Value,
    fallback_model: &str,
    provider: &str,
) -> Result<ChatResponse> {
    let choice = raw
        .pointer("/choices/0/message")
        .ok_or_else(|| anyhow!("missing choices[0].message in chat response"))?;
    let content = choice
        .get("content")
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .to_string();
    let tool_calls: Vec<ToolCall> = choice
        .get("tool_calls")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let model = raw
        .get("model")
        .and_then(|m| m.as_str())
        .unwrap_or(fallback_model)
        .to_string();
    Ok(ChatResponse {
        content,
        model,
        provider: provider.into(),
        tool_calls,
        raw: Some(raw.clone()),
    })
}

pub fn parse_anthropic_response(raw: &Value, fallback_model: &str) -> Result<ChatResponse> {
    let mut content = String::new();
    if let Some(arr) = raw.get("content").and_then(|c| c.as_array()) {
        for block in arr {
            if block.get("type").and_then(|t| t.as_str()) == Some("text") {
                if let Some(t) = block.get("text").and_then(|t| t.as_str()) {
                    content.push_str(t);
                }
            }
        }
    }
    let model = raw
        .get("model")
        .and_then(|m| m.as_str())
        .unwrap_or(fallback_model)
        .to_string();
    Ok(ChatResponse {
        content,
        model,
        provider: "anthropic".into(),
        tool_calls: vec![],
        raw: Some(raw.clone()),
    })
}

pub fn openai_request_body_preview(
    model: &str,
    messages: &[ChatMessage],
    opts: &ChatOptions,
) -> Result<Value> {
    let mut body = json!({
        "model": model,
        "messages": messages,
    });
    if let Some(tools) = &opts.tools {
        body["tools"] = serde_json::to_value(tools)?;
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_openai_text() {
        let raw = json!({
            "model": "grok-4.7",
            "choices": [{
                "message": { "role": "assistant", "content": "hello" }
            }]
        });
        let r = parse_openai_chat_response(&raw, "fallback", "xai").unwrap();
        assert_eq!(r.content, "hello");
        assert_eq!(r.model, "grok-4.7");
        assert!(r.tool_calls.is_empty());
    }

    #[test]
    fn parse_openai_tool_calls() {
        let raw = json!({
            "model": "gpt-4o",
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [{
                        "id": "call_1",
                        "type": "function",
                        "function": { "name": "read", "arguments": "{\"path\":\"a\"}" }
                    }]
                }
            }]
        });
        let r = parse_openai_chat_response(&raw, "fallback", "openai").unwrap();
        assert_eq!(r.tool_calls.len(), 1);
        assert_eq!(r.tool_calls[0].function.name, "read");
    }

    #[test]
    fn parse_anthropic_text_blocks() {
        let raw = json!({
            "model": "claude-sonnet-4-5",
            "content": [
                { "type": "text", "text": "hi " },
                { "type": "text", "text": "there" }
            ]
        });
        let r = parse_anthropic_response(&raw, "fallback").unwrap();
        assert_eq!(r.content, "hi there");
    }

    #[test]
    fn body_includes_tools() {
        use crate::model::types::{ToolDef, ToolFunction};
        let opts = ChatOptions {
            tools: Some(vec![ToolDef {
                kind: "function".into(),
                function: ToolFunction {
                    name: "grep".into(),
                    description: Some("search".into()),
                    parameters: Some(json!({"type":"object"})),
                },
            }]),
            ..Default::default()
        };
        let body = openai_request_body_preview(
            "grok-4.7",
            &[ChatMessage::user("x")],
            &opts,
        )
        .unwrap();
        assert_eq!(body["tools"][0]["function"]["name"], "grep");
    }
}
