//! `gbx jev doctor` — report CLI / env key presence without printing secrets.
//! Optional `--probe` dry-runs one noul via the typesafe SDK when a key is set.

use anyhow::Result;
use crate::config::Config;
use crate::jev::client::{JevClient, JevSource};
use crate::jev::packs;

pub async fn run_doctor(config: &Config, probe: bool) -> Result<()> {
    println!("gbx jev doctor");
    println!("──────────────");

    match JevClient::typesafe_cli_path() {
        Some(p) => println!("typesafe CLI:    found ({})", p.display()),
        None => println!("typesafe CLI:    not found on PATH"),
    }

    if JevClient::has_api_key() {
        println!("TYPESAFE_API_KEY: set (value not shown)");
        println!("live client:     typesafe-rust-sdk (System One)");
    } else {
        println!("TYPESAFE_API_KEY: not set");
        println!("live client:     unavailable → conservative plan+ask defaults");
    }

    let packs_dir = config.packs_dir();
    match packs::list_packs(&packs_dir) {
        Ok(names) if !names.is_empty() => {
            println!(
                "packs dir:       {} ({})",
                packs_dir.display(),
                names.join(", ")
            );
        }
        Ok(_) => println!("packs dir:       {} (no packs found)", packs_dir.display()),
        Err(e) => println!("packs dir:       {} (error: {e})", packs_dir.display()),
    }

    println!(
        "thresholds:      noul_allow>={:.2} noul_deny>={:.2} choice_confidence_min={:.2}",
        config.jev.noul_allow, config.jev.noul_deny, config.jev.choice_confidence_min
    );
    println!("SDK endpoint:    https://api.typesafe.ai/v1/systemone");
    println!("SDK crate:       typesafe (path ../typesafe-rust-sdk; git fallback documented)");

    if probe {
        run_probe(config).await?;
    } else {
        println!("probe:           skipped (pass --probe to dry-run one noul)");
    }
    Ok(())
}

async fn run_probe(config: &Config) -> Result<()> {
    if !JevClient::has_api_key() {
        println!("probe:           skipped (no TYPESAFE_API_KEY)");
        return Ok(());
    }
    println!("probe:           running one noul via typesafe SDK…");
    let mut client = JevClient::with_packs(config.jev.clone(), config.packs_dir());
    match client.probe_noul().await {
        Ok((resp, src)) => {
            let kind = match &resp.answer {
                crate::jev::types::Answer::Noul(n) => {
                    format!("noul yes={} conf={:.3}", n.yes, n.confidence)
                }
                other => format!("{other:?}"),
            };
            match src {
                JevSource::Sdk => println!("probe:           ok (sdk) → {kind}"),
                other => println!("probe:           reached source={other:?} → {kind}"),
            }
        }
        Err(e) => {
            // Never include secrets in error paths from our side; SDK errors are sanitized.
            println!("probe:           failed ({e})");
        }
    }
    Ok(())
}
