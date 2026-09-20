//! Codex: `.agents/skills`, plugins, `marketplace.json`.

use anyhow::Result;
use std::fs;
use std::path::Path;

use crate::skills::store;
use crate::skills::types::Skill;

pub fn import_codex(path: &Path, trust: bool) -> Result<Vec<Skill>> {
    let mut out = Vec::new();
    if path.join("SKILL.md").is_file() || path.is_file() {
        out.push(store::import_local(path, "codex", trust)?);
        return Ok(out);
    }
    // Directory of skills or `.agents/skills`
    let root = if path.join("skills").is_dir() {
        path.join("skills")
    } else {
        path.to_path_buf()
    };
    if let Ok(rd) = fs::read_dir(&root) {
        for ent in rd.flatten() {
            if ent.path().is_dir() && ent.path().join("SKILL.md").is_file() {
                out.push(store::import_local(&ent.path(), "codex", trust)?);
            }
        }
    }
    if out.is_empty() && path.join("SKILL.md").is_file() {
        out.push(store::import_local(path, "codex", trust)?);
    }
    // marketplace.json is informational only for now
    let _ = path.join("marketplace.json");
    let _ = path.join(".agents").join("skills");
    Ok(out)
}
