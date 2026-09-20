//! `gbx jev doctor` — report CLI / env key presence without printing secrets.

use anyhow::Result;
use crate::config::Config;
use crate::jev::client::JevClient;
use crate::jev::packs;

pub fn run_doctor(config: &Config) -> Result<()> {
    println!("gbx jev doctor");
    println!("──────────────");

    match JevClient::typesafe_cli_path() {
        Some(p) => println!("typesafe CLI:  found ({})", p.display()),
        None => println!("typesafe CLI:  not found on PATH"),
    }

    if JevClient::has_api_key() {
        println!("TYPESAFE_API_KEY: set (value not shown)");
    } else {
        println!("TYPESAFE_API_KEY: not set");
    }

    let packs_dir = config.packs_dir();
    match packs::list_packs(&packs_dir) {
        Ok(names) if !names.is_empty() => {
            println!("packs dir:     {} ({})", packs_dir.display(), names.join(", "));
        }
        Ok(_) => println!("packs dir:     {} (no packs found)", packs_dir.display()),
        Err(e) => println!("packs dir:     {} (error: {e})", packs_dir.display()),
    }

    println!(
        "thresholds:    noul_allow>={:.2} noul_deny>={:.2} choice_confidence_min={:.2}",
        config.jev.noul_allow, config.jev.noul_deny, config.jev.choice_confidence_min
    );
    println!("HTTP fallback: https://api.typesafe.ai/v1/systemone");
    Ok(())
}
