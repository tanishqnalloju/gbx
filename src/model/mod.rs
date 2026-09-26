//! Model layer — OpenAI-compatible + Anthropic clients.
//!
//! NEVER use Jev to generate text, patches, or tool arguments.
//! The model layer owns plan/code/tool-arg generation.

mod client;
mod provider;
mod types;

pub use client::{openai_request_body_preview, parse_anthropic_response, parse_openai_chat_response, ModelClient};
pub use provider::{api_key_present, resolve_api_key, ProviderKind};
pub use types::*;

use anyhow::Result;

use crate::config::Config;

/// Print configured providers / active selection (never prints secrets).
pub fn print_models(config: &Config, probe: bool) -> Result<()> {
    let active: ProviderKind = config.model_provider.parse()?;
    println!("gbx models");
    println!();
    println!("Active");
    println!("  provider:  {}", active);
    println!("  model:     {}", if config.model.is_empty() { active.default_model() } else { config.model.as_str() });
    println!(
        "  base_url:  {}",
        if config.model_base_url.is_empty() {
            active.default_base_url()
        } else {
            config.model_base_url.as_str()
        }
    );
    println!(
        "  api_key:   {}",
        if api_key_present(active) {
            "set"
        } else {
            "unset"
        }
    );
    println!();
    println!("Known providers");
    for p in [ProviderKind::Xai, ProviderKind::Openai, ProviderKind::Anthropic] {
        let mark = if p == active { "*" } else { " " };
        println!(
            "  {mark} {:10}  default={}  key={}",
            p.as_str(),
            p.default_model(),
            if api_key_present(p) { "set" } else { "unset" }
        );
        println!("               base {}", p.default_base_url());
        println!("               env  {}", p.api_key_envs().join(", "));
    }
    println!();
    println!("Tips: set model_provider / model / model_base_url in ~/.gbx/config.toml");
    println!("      coding on xAI: grok-4.7 (default) or grok-build-0.1");

    if probe {
        println!();
        println!("Probe (--probe): listing models via API …");
        let rt = tokio::runtime::Handle::try_current();
        // sync helper for CLI when already in tokio runtime from main
        let _ = rt;
        println!("  use `gbx models --probe` from async main path");
    }
    Ok(())
}

pub async fn print_models_async(config: &Config, probe: bool) -> Result<()> {
    print_models(config, false)?;
    if probe {
        println!();
        println!("Probe: GET models …");
        let client = ModelClient::from_config(config)?;
        match client.list_models().await {
            Ok(list) => {
                if list.is_empty() {
                    println!("  (empty list)");
                }
                for m in list.into_iter().take(40) {
                    println!("  - {}", m.id);
                }
            }
            Err(e) => println!("  probe failed: {e}"),
        }
    }
    Ok(())
}
