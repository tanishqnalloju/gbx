//! Skill importers for marketplace / IDE layouts.
//!
//! Each importer parses real on-disk formats when given a path.
//! Remote marketplace HTTP fetch is stubbed (documented URLs).

mod agentskills;
mod claude;
mod codex;
mod cursor;
mod grok;

pub use agentskills::import_agentskills;
pub use claude::import_claude;
pub use codex::import_codex;
pub use cursor::import_cursor;
pub use grok::import_grok;

use anyhow::{bail, Result};
use std::path::Path;

use super::store;
use super::types::Skill;

/// Detect layout and import from a local path.
pub fn import_path(path: &Path, trust: bool) -> Result<Vec<Skill>> {
    if !path.exists() {
        bail!("path not found: {}", path.display());
    }

    // Single SKILL.md or dir containing it → agentskills
    if path.is_file()
        || path.join("SKILL.md").is_file()
        || looks_like_skill_dir(path)
    {
        let source = detect_source_namespace(path);
        match source.as_str() {
            "codex" => return import_codex(path, trust),
            "claude" => return import_claude(path, trust),
            "grok" => return import_grok(path, trust),
            "cursor" => return import_cursor(path, trust),
            _ => {
                let sk = import_agentskills(path, trust)?;
                return Ok(vec![sk]);
            }
        }
    }

    // Workspace roots with nested skill dirs
    let mut found = Vec::new();
    for (ns, rel) in [
        ("codex", ".agents/skills"),
        ("claude", ".claude/skills"),
        ("grok", ".grok/skills"),
        ("cursor", ".cursor/skills"),
    ] {
        let p = path.join(rel);
        if p.is_dir() {
            let mut batch = match ns {
                "codex" => import_codex(&p, trust)?,
                "claude" => import_claude(&p, trust)?,
                "grok" => import_grok(&p, trust)?,
                "cursor" => import_cursor(&p, trust)?,
                _ => vec![],
            };
            found.append(&mut batch);
        }
    }
    if found.is_empty() {
        // fallback single
        let sk = store::import_local(path, "local", trust)?;
        found.push(sk);
    }
    Ok(found)
}

fn looks_like_skill_dir(path: &Path) -> bool {
    path.join("SKILL.md").is_file()
}

fn detect_source_namespace(path: &Path) -> String {
    let s = path.to_string_lossy();
    if s.contains(".agents") || s.contains("codex") {
        "codex".into()
    } else if s.contains(".claude") {
        "claude".into()
    } else if s.contains(".grok") {
        "grok".into()
    } else if s.contains(".cursor") {
        "cursor".into()
    } else {
        "agentskills".into()
    }
}

/// Remote URL import — stub.
pub fn import_url(url: &str, _trust: bool) -> Result<Vec<Skill>> {
    bail!(
        "remote skill import not implemented yet (TODO).\n\
         URL: {url}\n\
         Clone or download the skill locally, then: gbx skills import <path> [--trust]\n\
         See: gbx skills marketplaces"
    )
}
