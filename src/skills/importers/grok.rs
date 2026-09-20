//! Grok: `.grok/skills`, `.grok-plugin/marketplace.json`.

use anyhow::Result;
use std::fs;
use std::path::Path;

use crate::skills::store;
use crate::skills::types::Skill;

pub fn import_grok(path: &Path, trust: bool) -> Result<Vec<Skill>> {
    let mut out = Vec::new();
    if path.join("SKILL.md").is_file() || path.is_file() {
        out.push(store::import_local(path, "grok", trust)?);
        return Ok(out);
    }
    if let Ok(rd) = fs::read_dir(path) {
        for ent in rd.flatten() {
            if ent.path().is_dir() && ent.path().join("SKILL.md").is_file() {
                out.push(store::import_local(&ent.path(), "grok", trust)?);
            }
        }
    }
    let _ = path.join(".grok-plugin").join("marketplace.json");
    Ok(out)
}
