//! Claude: `.claude/skills`, `.claude-plugin/plugin.json`.

use anyhow::Result;
use std::fs;
use std::path::Path;

use crate::skills::store;
use crate::skills::types::Skill;

pub fn import_claude(path: &Path, trust: bool) -> Result<Vec<Skill>> {
    let mut out = Vec::new();
    if path.join("SKILL.md").is_file() || path.is_file() {
        out.push(store::import_local(path, "claude", trust)?);
        return Ok(out);
    }
    let root = path.to_path_buf();
    if let Ok(rd) = fs::read_dir(&root) {
        for ent in rd.flatten() {
            if ent.path().is_dir() && ent.path().join("SKILL.md").is_file() {
                out.push(store::import_local(&ent.path(), "claude", trust)?);
            }
        }
    }
    let _ = path.join(".claude-plugin").join("plugin.json");
    Ok(out)
}
