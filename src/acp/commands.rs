//! CLI handlers for `gbx acp …`.

use anyhow::{anyhow, Result};
use std::time::Duration;
use tokio::time::timeout;

use crate::acp::backends::{backend_by_id, effective_backend_config};
use crate::acp::client::AcpSession;
use crate::acp::doctor::{run_doctor, run_list};
use crate::acp::reverse::AllowPolicy;
use crate::config::Config;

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
    let cfg = effective_backend_config(config, backend.id());
    if !cfg.enabled {
        return Err(anyhow!("backend `{}` is disabled in config", backend.id()));
    }

    let policy = if always_approve {
        AllowPolicy::Allow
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

    let session = match timeout(Duration::from_secs(120), AcpSession::spawn(spec, policy)).await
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

    if let Some(text) = prompt {
        let cwd = std::env::current_dir()
            .ok()
            .and_then(|p| p.to_str().map(|s| s.to_string()));
        let new_sess = session.session_new(cwd.as_deref()).await?;
        println!("session/new → {}", new_sess.session_id);
        // Drain updates in background briefly
        let prompt_result = session.session_prompt(&new_sess.session_id, text).await?;
        println!(
            "session/prompt result: {}",
            serde_json::to_string_pretty(&prompt_result).unwrap_or_default()
        );
        let _ = session.session_cancel(&new_sess.session_id).await;
    }

    session.shutdown().await?;
    println!("disconnected cleanly");
    Ok(())
}
