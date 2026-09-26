//! CLI handlers for `gbx plugins …`.

use anyhow::{bail, Result};
use std::path::Path;

use super::marketplaces::print_marketplaces;
use super::store;

pub fn list() -> Result<()> {
    let plugins = store::list_installed()?;
    if plugins.is_empty() {
        println!("No plugins installed under ~/.gbx/plugins/");
        println!("Import with: gbx plugins import <path> [--trust]");
        println!("Catalogs:    gbx plugins marketplaces");
        return Ok(());
    }
    println!("Installed plugins ({})", plugins.len());
    for p in plugins {
        let trust = if p.trust.trusted {
            "trusted"
        } else if p.trust.has_scripts || p.trust.has_hooks || p.trust.has_mcp {
            "UNTRUSTED (scripts/hooks/mcp present)"
        } else {
            "no-scripts"
        };
        let enabled = if p.enabled { "enabled" } else { "disabled" };
        println!(
            "  {source}/{id}  ({enabled}, {trust})",
            source = p.source,
            id = p.id
        );
        if let Some(desc) = &p.manifest.description {
            println!("    {desc}");
        }
        if let Some(ver) = &p.manifest.version {
            println!("    version: {ver}");
        }
        println!(
            "    skills:  {} ({})",
            p.skill_names.len(),
            p.skill_source
        );
        println!("    path:    {}", p.root.display());
    }
    Ok(())
}

pub fn import(path: &str, trust: bool) -> Result<()> {
    let path = Path::new(path);
    let plugin = store::import_local(path, trust)?;
    println!(
        "imported {}/{} → {}",
        plugin.source,
        plugin.id,
        plugin.root.display()
    );
    println!(
        "  skills: {} under source `{}`",
        plugin.skill_names.len(),
        plugin.skill_source
    );
    for name in &plugin.skill_names {
        println!("    - {name}");
    }
    if (plugin.trust.has_scripts || plugin.trust.has_hooks || plugin.trust.has_mcp)
        && !plugin.trust.trusted
    {
        println!(
            "  warning: plugin has scripts/hooks/mcp but was imported without --trust; they stay disabled"
        );
    }
    println!("List skills: gbx skills list");
    Ok(())
}

pub fn show(id: &str) -> Result<()> {
    let Some(p) = store::find_by_id(id)? else {
        bail!("plugin not found: {id} (try `gbx plugins list`)");
    };
    println!("{}/{}", p.source, p.id);
    if let Some(dn) = &p.manifest.display_name {
        println!("  display:     {dn}");
    }
    if let Some(ver) = &p.manifest.version {
        println!("  version:     {ver}");
    }
    if let Some(desc) = &p.manifest.description {
        println!("  description: {desc}");
    }
    if let Some(lic) = &p.manifest.license {
        println!("  license:     {lic}");
    }
    if let Some(author) = &p.manifest.author {
        if let Some(n) = &author.name {
            println!("  author:      {n}");
        }
    }
    println!("  enabled:     {}", p.enabled);
    println!("  skill_source:{}", p.skill_source);
    println!("  trusted:     {}", p.trust.trusted);
    println!(
        "  trust flags: scripts={} hooks={} mcp={}",
        p.trust.has_scripts, p.trust.has_hooks, p.trust.has_mcp
    );
    println!("  root:        {}", p.root.display());
    if let Some(origin_path) = &p.origin.path {
        println!("  imported from: {origin_path}");
    }
    println!("  skills ({}):", p.skill_names.len());
    for name in &p.skill_names {
        println!("    - {name}");
    }
    Ok(())
}

pub fn marketplaces() -> Result<()> {
    print_marketplaces();
    Ok(())
}
