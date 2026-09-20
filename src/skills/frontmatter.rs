//! Parse agentskills-style SKILL.md (YAML frontmatter + markdown body).

use anyhow::{anyhow, Result};
use serde_json::{Map, Value};

use super::types::SkillFrontmatter;

/// Split `---\nyaml\n---\nbody` frontmatter. Returns (frontmatter, body).
pub fn parse_skill_md(text: &str) -> Result<(SkillFrontmatter, String)> {
    let text = text.trim_start_matches('\u{feff}');
    if !text.starts_with("---") {
        return Ok((SkillFrontmatter::default(), text.to_string()));
    }
    let after = &text[3..];
    let after = after.strip_prefix('\n').unwrap_or(after);
    let end = after
        .find("\n---")
        .ok_or_else(|| anyhow!("SKILL.md: missing closing --- frontmatter delimiter"))?;
    let yaml = &after[..end];
    let rest = &after[end + 4..]; // skip \n---
    let body = rest.strip_prefix('\n').unwrap_or(rest).to_string();

    let fm = parse_yaml_frontmatter(yaml)?;
    Ok((fm, body))
}

fn parse_yaml_frontmatter(yaml: &str) -> Result<SkillFrontmatter> {
    if yaml.trim().is_empty() {
        return Ok(SkillFrontmatter::default());
    }
    let value: Value = serde_yaml::from_str(yaml)
        .map_err(|e| anyhow!("SKILL.md frontmatter YAML: {e}"))?;
    let obj = value
        .as_object()
        .cloned()
        .unwrap_or_default();

    let mut fm = SkillFrontmatter::default();
    let mut extra = Map::new();
    for (k, v) in obj {
        match k.as_str() {
            "name" => fm.name = v.as_str().map(|s| s.to_string()),
            "description" => fm.description = v.as_str().map(|s| s.to_string()),
            "license" => fm.license = v.as_str().map(|s| s.to_string()),
            "compatibility" => fm.compatibility = v.as_str().map(|s| s.to_string()),
            "metadata" => {
                if let Some(m) = v.as_object() {
                    fm.metadata = m.clone();
                } else {
                    fm.metadata.insert("_".into(), v);
                }
            }
            other => {
                extra.insert(other.to_string(), v);
            }
        }
    }
    fm.extra = extra;
    Ok(fm)
}

/// Detect trust flags from a skill directory tree listing.
pub fn detect_trust_flags(paths: &[std::path::PathBuf]) -> (bool, bool, bool) {
    let mut has_scripts = false;
    let mut has_hooks = false;
    let mut has_mcp = false;
    for p in paths {
        let s = p.to_string_lossy().to_lowercase();
        if s.contains("script") || s.ends_with(".sh") || s.ends_with(".py") || s.ends_with(".js")
        {
            // Only count under scripts/ or hooks/ to avoid false positives on docs
            if s.contains("/scripts/") || s.contains("\\scripts\\") || s.contains("/script/") {
                has_scripts = true;
            }
        }
        if s.contains("/hooks/") || s.contains("\\hooks\\") || s.ends_with("hooks.json") {
            has_hooks = true;
        }
        if s.contains("mcp") && (s.ends_with(".json") || s.contains("/mcp")) {
            has_mcp = true;
        }
    }
    // Also: any .sh/.py in tree under common dirs
    for p in paths {
        let s = p.to_string_lossy();
        if s.contains("scripts/") {
            has_scripts = true;
        }
    }
    (has_scripts, has_hooks, has_mcp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic_frontmatter() {
        let text = r#"---
name: demo-skill
description: A demo
license: MIT
metadata:
  author: gbx
---
# Demo

Hello body.
"#;
        let (fm, body) = parse_skill_md(text).unwrap();
        assert_eq!(fm.name.as_deref(), Some("demo-skill"));
        assert_eq!(fm.description.as_deref(), Some("A demo"));
        assert_eq!(fm.license.as_deref(), Some("MIT"));
        assert!(body.contains("Hello body"));
        assert_eq!(
            fm.metadata.get("author").and_then(|v| v.as_str()),
            Some("gbx")
        );
    }

    #[test]
    fn no_frontmatter() {
        let (fm, body) = parse_skill_md("# Just markdown\n").unwrap();
        assert!(fm.name.is_none());
        assert!(body.starts_with("# Just markdown"));
    }
}
