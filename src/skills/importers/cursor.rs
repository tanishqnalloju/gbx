//! Cursor: `.cursor/skills`, `.cursor-plugin/`.

use anyhow::Result;
use std::fs;
use std::path::Path;

use crate::skills::store;
use crate::skills::types::Skill;

pub fn import_cursor(path: &Path, trust: bool) -> Result<Vec<Skill>> {
    let mut out = Vec::new();
    if path.join("SKILL.md").is_file() || path.is_file() {
        out.push(store::import_local(path, "cursor", trust)?);
        return Ok(out);
    }
    if let Ok(rd) = fs::read_dir(path) {
        for ent in rd.flatten() {
            if ent.path().is_dir() && ent.path().join("SKILL.md").is_file() {
                out.push(store::import_local(&ent.path(), "cursor", trust)?);
            }
        }
    }
    let _ = path.join(".cursor-plugin");
    Ok(out)
}
