//! Load Jev question packs from packs/jev/*.json

use anyhow::{Context, Result};
use std::path::Path;

use super::types::Pack;

pub fn load_pack(dir: &Path, name: &str) -> Result<Pack> {
    let path = dir.join(format!("{name}.json"));
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("read jev pack {}", path.display()))?;
    let pack: Pack = serde_json::from_str(&text)
        .with_context(|| format!("parse jev pack {}", path.display()))?;
    Ok(pack)
}

pub fn list_packs(dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    if !dir.exists() {
        return Ok(names);
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                names.push(stem.to_string());
            }
        }
    }
    names.sort();
    Ok(names)
}
