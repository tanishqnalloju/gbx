//! CLI handlers for `gbx acp …`.

use anyhow::{anyhow, Result};
use std::time::Duration;
use tokio::time::timeout;
use tracing::warn;

use crate::acp::backends::{backend_by_id, effective_backend_config};
use crate::acp::client::AcpSession;
use crate::acp::doctor::{run_doctor, run_list};
use crate::acp::reverse::AllowPolicy;
use crate::config::Config;
use crate::session::{self, SessionMemory};

pub fn list(config: &Config) -> Result<()> {
    run_list(config)
}

pub fn doctor(config: &Config) -> Result<()> {
    run_doctor(config)
}

pub async fn connect(
    config: &Config,
    backend_id: &str,
    prompt: Option<&str>,
    always_approve: bool,
) -> Result<()> {
    let backend = backend_by_id(backend_id)
        .ok_or_else(|| anyhow!("unknown backend `{backend_id}` (codex|claude|grok)"))?;
    let mut cfg = effective_backend_config(config, backend.id());
    if !cfg.enabled {
        return Err(anyhow!("backend `{}` is disabled in config", backend.id()));
    }
    if cfg.model.is_none() && !config.model.is_empty() && backend.id() == "grok" {
        cfg.model = Some(config.model.clone());
    }
    if always_approve {
        cfg.always_approve = Some(true);
    }

    let policy = if always_approve || cfg.always_approve.unwrap_or(false) {
        AllowPolicy::AllowMutating
    } else {
        AllowPolicy::Deny
    };

    let spec = backend.launch_spec(&cfg);
    println!(
        "connecting to {} via `{} {}` …",
        backend.id(),
        spec.program,
        spec.args.join(" ")
    );

    let mut session = match timeout(Duration::from_secs(120), AcpSession::spawn(spec, policy)).await
    {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => return Err(e),
        Err(_) => return Err(anyhow!("timed out spawning ACP agent")),
    };

    let init = timeout(Duration::from_secs(60), session.initialize())
        .await
        .map_err(|_| anyhow!("timed out during initialize"))??;

    println!("initialize ok");
    println!("  negotiated protocolVersion: {}", init.protocol_version);
    println!(
        "  agentCapabilities: {}",
        serde_json::to_string_pretty(&init.agent_capabilities).unwrap_or_default()
    );
    if !init.agent_info.is_null() {
        println!(
            "  agentInfo: {}",
            serde_json::to_string_pretty(&init.agent_info).unwrap_or_default()
        );
    }
    if !init.auth_methods.is_null()
        && init
            .auth_methods
            .as_array()
            .map(|a| !a.is_empty())
            .unwrap_or(true)
    {
        println!(
            "  authMethods: {}",
            serde_json::to_string_pretty(&init.auth_methods).unwrap_or_default()
        );
    }

    let prefer_api = std::env::var_os("XAI_API_KEY").is_some()
        || std::env::var_os("OPENAI_API_KEY").is_some()
        || std::env::var_os("ANTHROPIC_API_KEY").is_some()
        || std::env::var_os("CODEX_API_KEY").is_some();
    if let Some(method_id) = AcpSession::pick_auth_method(&init.auth_methods, prefer_api) {
        let headless = backend.id() == "grok";
        println!("  authenticate → {method_id} (headless={headless})");
        if let Err(e) = session.authenticate(&method_id, headless).await {
            warn!(error = %e, "authenticate failed; continuing");
        }
    }

    if let Some(text) = prompt {
        let cwd = std::env::current_dir()
            .ok()
            .and_then(|p| p.to_str().map(|s| s.to_string()));
        let new_sess = session.session_new(cwd.as_deref()).await?;
        println!("session/new → {}", new_sess.session_id);

        let session_id = new_sess.session_id.clone();
        // Shared prompt path: prepend LLM-managed memory/context instruction + blobs.
        let mut mem = SessionMemory::default();
        let enriched = session::prepend_memory_context_to_prompt(text, &mem);
        let prompt_result = session.session_prompt(&session_id, &enriched).await?;
        while let Ok(n) = session.notify_rx.try_recv() {
            print_update_stripping(&n, &mut mem);
        }
        // Brief extra drain for late updates.
        tokio::time::sleep(Duration::from_millis(200)).await;
        while let Ok(n) = session.notify_rx.try_recv() {
            print_update_stripping(&n, &mut mem);
        }
        let result_str = serde_json::to_string_pretty(&prompt_result).unwrap_or_default();
        // If the result embeds assistant text, strip a trailing trailer for display.
        let display = session::extract_trailer(&result_str);
        mem.merge(&display.update);
        println!("session/prompt result: {}", display.prose);
        if !mem.is_empty() {
            println!(
                "  session memory/context (in-memory): memory={:?} context={:?}",
                mem.memory, mem.context
            );
        }

        let _ = session.session_cancel(&session_id).await;
    }

    session.shutdown().await?;
    println!("disconnected cleanly");
    Ok(())
}

fn print_update_stripping(
    n: &crate::acp::protocol::JsonRpcNotification,
    mem: &mut SessionMemory,
) {
    let snippet = n
        .params
        .as_ref()
        .map(|p| {
            // Prefer agent message text when present; strip JSON trailer for display.
            // Only merge into session memory when the chunk looks like a complete trailer
            // (full object at end) — avoid mutating on mid-stream partials.
            if let Some(text) = extract_agent_message_text(p) {
                let extracted = session::extract_trailer(&text);
                if !extracted.update.is_empty() {
                    mem.merge(&extracted.update);
                }
                let visible = extracted.prose;
                if visible.chars().count() > 240 {
                    let t: String = visible.chars().take(240).collect();
                    format!("{t}…")
                } else {
                    visible
                }
            } else {
                let s = p.to_string();
                if s.chars().count() > 240 {
                    let t: String = s.chars().take(240).collect();
                    format!("{t}…")
                } else {
                    s
                }
            }
        })
        .unwrap_or_default();
    println!("  [{}]: {snippet}", n.method);
}

fn extract_agent_message_text(params: &serde_json::Value) -> Option<String> {
    // Common ACP session/update shapes: update.content.text / message / text
    let candidates = [
        params.pointer("/update/content/text"),
        params.pointer("/update/text"),
        params.pointer("/content/text"),
        params.pointer("/text"),
        params.pointer("/message"),
    ];
    for c in candidates {
        if let Some(s) = c.and_then(|v| v.as_str()) {
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    // content array of text parts
    if let Some(arr) = params
        .pointer("/update/content")
        .or_else(|| params.get("content"))
        .and_then(|v| v.as_array())
    {
        let mut out = String::new();
        for block in arr {
            if block.get("type").and_then(|t| t.as_str()) == Some("text") {
                if let Some(t) = block.get("text").and_then(|t| t.as_str()) {
                    out.push_str(t);
                }
            }
        }
        if !out.is_empty() {
            return Some(out);
        }
    }
    None
}
