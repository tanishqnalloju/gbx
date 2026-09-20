//! `gbx acp doctor` / `gbx acp list` helpers.

use anyhow::Result;
use crate::acp::backends::{
    all_backends, effective_backend_config, env_key_present, resolve_status, which_bin,
};
use crate::config::Config;

pub fn run_list(config: &Config) -> Result<()> {
    println!("ACP backends");
    println!();
    for backend in all_backends() {
        let id = backend.id();
        let cfg = effective_backend_config(config, id);
        let spec = backend.launch_spec(&cfg);
        let status = resolve_status(&spec);
        let enabled = if cfg.enabled { "enabled" } else { "disabled" };
        let found = if status.program_found {
            "resolvable"
        } else {
            "NOT FOUND on PATH"
        };
        println!(
            "  {id:8}  [{enabled}]  {prog} {args}  ({found})",
            prog = status.program,
            args = status.args.join(" "),
        );
        println!("           {}", backend.notes());
        println!();
    }
    Ok(())
}

pub fn run_doctor(config: &Config) -> Result<()> {
    println!("gbx acp doctor");
    println!();

    println!("Toolchain");
    for bin in ["node", "npx", "grok"] {
        let ok = which_bin(bin);
        println!("  {bin:8}  {}", if ok { "ok" } else { "missing" });
    }
    println!();

    println!("Backends");
    for backend in all_backends() {
        let id = backend.id();
        let cfg = effective_backend_config(config, id);
        let spec = backend.launch_spec(&cfg);
        let status = resolve_status(&spec);
        println!(
            "  [{id}] enabled={} program={} found={}",
            cfg.enabled, status.program, status.program_found
        );
        println!("    args: {}", status.args.join(" "));
        for (key, present) in env_key_present(backend.env_keys()) {
            // Never print secret values — presence only.
            println!(
                "    env {key}: {}",
                if present { "set" } else { "unset" }
            );
        }
        println!("    note: {}", backend.notes());
        println!();
    }

    println!("Tips");
    println!("  - Secrets are never printed. Use `echo $VAR` locally to inspect values.");
    println!("  - Codex npm: @agentclientprotocol/codex-acp");
    println!("  - Claude npm: @agentclientprotocol/claude-agent-acp");
    println!("  - Grok: install Grok CLI and run `grok login` or set XAI_API_KEY");
    Ok(())
}
