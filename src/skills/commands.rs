//! CLI handlers for `gbx skills …`.

use anyhow::Result;
use std::path::Path;

use super::importers::{import_path, import_url};
use super::marketplaces::print_marketplaces;
use super::store;

pub fn list() -> Result<()> {
    let skills = store::list_installed()?;
    if skills.is_empty() {
        println!("No skills installed under ~/.gbx/skills/");
        println!("Import with: gbx skills import <path> [--trust]");
        println!("Catalogs:    gbx skills marketplaces");
        return Ok(());
    }
    println!("Installed skills ({})", skills.len());
    for sk in skills {
        let trust = if sk.trust.trusted {
            "trusted"
        } else if sk.trust.has_scripts || sk.trust.has_hooks || sk.trust.has_mcp {
            "UNTRUSTED (scripts/hooks/mcp present)"
        } else {
            "no-scripts"
        };
        println!(
            "  {source}/{name}  ({trust})",
            source = sk.source,
            name = sk.name
        );
        if let Some(desc) = &sk.frontmatter.description {
            println!("    {desc}");
        }
        println!("    path: {}", sk.skill_md_path.display());
    }
    Ok(())
}

pub fn import(path_or_url: &str, trust: bool) -> Result<()> {
    if path_or_url.starts_with("http://") || path_or_url.starts_with("https://") {
        let _ = import_url(path_or_url, trust)?;
        return Ok(());
    }
    let path = Path::new(path_or_url);
    let skills = import_path(path, trust)?;
    for sk in &skills {
        println!(
            "imported {}/{} → {}",
            sk.source,
            sk.name,
            sk.skill_md_path.display()
        );
        if (sk.trust.has_scripts || sk.trust.has_hooks || sk.trust.has_mcp) && !sk.trust.trusted {
            println!(
                "  warning: skill has scripts/hooks/mcp but was imported without --trust; they stay disabled"
            );
        }
    }
    if skills.is_empty() {
        println!("no skills found at {}", path.display());
    }
    Ok(())
}

pub fn marketplaces() -> Result<()> {
    print_marketplaces();
    Ok(())
}
