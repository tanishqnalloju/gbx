//! Parse Cursor / Claude plugin manifests from on-disk layouts.

use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

use super::types::{PluginAuthor, PluginManifest};

/// Locate a plugin root and which layout it uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginLayout {
    Cursor,
    Claude,
}

/// Find `.cursor-plugin/plugin.json` or `.claude-plugin/plugin.json` under `path`
/// (or treat `path` itself as the plugin root).
pub fn find_plugin_manifest(path: &Path) -> Result<(PathBuf, PathBuf, PluginLayout)> {
    if !path.exists() {
        bail!("path not found: {}", path.display());
    }
    let root = if path.is_file() {
        path.parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    } else {
        path.to_path_buf()
    };

    let cursor = root.join(".cursor-plugin").join("plugin.json");
    if cursor.is_file() {
        return Ok((root, cursor, PluginLayout::Cursor));
    }
    let claude = root.join(".claude-plugin").join("plugin.json");
    if claude.is_file() {
        return Ok((root, claude, PluginLayout::Claude));
    }

    // path might be the `.cursor-plugin` dir itself
    if root.file_name().and_then(|s| s.to_str()) == Some(".cursor-plugin") {
        let pj = root.join("plugin.json");
        if pj.is_file() {
            let plugin_root = root.parent().unwrap_or(&root).to_path_buf();
            return Ok((plugin_root, pj, PluginLayout::Cursor));
        }
    }
    if root.file_name().and_then(|s| s.to_str()) == Some(".claude-plugin") {
        let pj = root.join("plugin.json");
        if pj.is_file() {
            let plugin_root = root.parent().unwrap_or(&root).to_path_buf();
            return Ok((plugin_root, pj, PluginLayout::Claude));
        }
    }

    bail!(
        "no plugin manifest found under {} (expected .cursor-plugin/plugin.json or .claude-plugin/plugin.json)",
        path.display()
    )
}

pub fn parse_plugin_json(text: &str) -> Result<PluginManifest> {
    let raw: Value = serde_json::from_str(text).context("plugin.json is not valid JSON")?;
    let obj = raw
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("plugin.json root must be an object"))?;

    let name = obj
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("plugin.json missing required string field `name`"))?
        .to_string();

    let author = match obj.get("author") {
        Some(Value::String(s)) => Some(PluginAuthor {
            name: Some(s.clone()),
            ..Default::default()
        }),
        Some(Value::Object(m)) => Some(PluginAuthor {
            name: m.get("name").and_then(|v| v.as_str()).map(str::to_string),
            email: m.get("email").and_then(|v| v.as_str()).map(str::to_string),
            url: m.get("url").and_then(|v| v.as_str()).map(str::to_string),
        }),
        _ => None,
    };

    let string_list = |key: &str| -> Vec<String> {
        obj.get(key)
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };

    Ok(PluginManifest {
        name,
        display_name: obj
            .get("displayName")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        version: obj
            .get("version")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        description: obj
            .get("description")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        author,
        homepage: obj
            .get("homepage")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        repository: obj
            .get("repository")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        license: obj
            .get("license")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        keywords: string_list("keywords"),
        category: obj
            .get("category")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        tags: string_list("tags"),
        skills: obj
            .get("skills")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        agents: obj
            .get("agents")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        rules: obj
            .get("rules")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        mcp_servers: obj.get("mcpServers").cloned(),
        raw: Some(raw),
    })
}

pub fn load_manifest(path: &Path) -> Result<PluginManifest> {
    let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    parse_plugin_json(&text)
}

/// Resolve the skills directory relative to the plugin root.
pub fn skills_dir(plugin_root: &Path, manifest: &PluginManifest) -> PathBuf {
    let rel = manifest
        .skills
        .as_deref()
        .unwrap_or("./skills/")
        .trim_start_matches("./");
    plugin_root.join(rel)
}

/// True when the plugin declares MCP servers (object, non-empty, or path string).
pub fn manifest_declares_mcp(manifest: &PluginManifest) -> bool {
    match &manifest.mcp_servers {
        None => false,
        Some(Value::Null) => false,
        Some(Value::Object(m)) => !m.is_empty(),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PSTACK_LIKE: &str = r#"{
	"name": "pstack",
	"displayName": "pstack",
	"version": "0.15.5",
	"description": "if you want to go fast, go deep first.",
	"author": { "name": "Lauren Tan" },
	"homepage": "https://github.com/cursor/plugins/tree/main/pstack",
	"repository": "https://github.com/cursor/plugins",
	"license": "MIT",
	"keywords": ["pstack", "workflow"],
	"category": "developer-tools",
	"tags": ["workflow", "principles"],
	"skills": "./skills/",
	"agents": "./agents/"
}"#;

    const SHADCN_LIKE: &str = r#"{
  "name": "shadcn",
  "displayName": "shadcn/ui",
  "version": "1.0.0",
  "description": "UI component framework",
  "author": { "name": "shadcn" },
  "skills": "./skills/",
  "mcpServers": {
    "shadcn": {
      "command": "npx",
      "args": ["shadcn@latest", "mcp"]
    }
  }
}"#;

    #[test]
    fn parse_pstack_shape() {
        let m = parse_plugin_json(PSTACK_LIKE).unwrap();
        assert_eq!(m.name, "pstack");
        assert_eq!(m.display_name.as_deref(), Some("pstack"));
        assert_eq!(m.version.as_deref(), Some("0.15.5"));
        assert_eq!(m.skills.as_deref(), Some("./skills/"));
        assert_eq!(m.author.as_ref().unwrap().name.as_deref(), Some("Lauren Tan"));
        assert!(!manifest_declares_mcp(&m));
    }

    #[test]
    fn parse_mcp_servers_object() {
        let m = parse_plugin_json(SHADCN_LIKE).unwrap();
        assert_eq!(m.name, "shadcn");
        assert!(manifest_declares_mcp(&m));
    }

    #[test]
    fn author_as_string() {
        let m = parse_plugin_json(r#"{"name":"x","author":"Ada"}"#).unwrap();
        assert_eq!(m.author.unwrap().name.as_deref(), Some("Ada"));
    }

    #[test]
    fn missing_name_errors() {
        assert!(parse_plugin_json(r#"{"version":"1"}"#).is_err());
    }

    #[test]
    fn find_cursor_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("mini");
        fs::create_dir_all(root.join(".cursor-plugin")).unwrap();
        fs::write(
            root.join(".cursor-plugin/plugin.json"),
            r#"{"name":"mini","skills":"./skills/"}"#,
        )
        .unwrap();
        let (found_root, manifest_path, layout) = find_plugin_manifest(&root).unwrap();
        assert_eq!(found_root, root);
        assert!(manifest_path.ends_with(".cursor-plugin/plugin.json"));
        assert_eq!(layout, PluginLayout::Cursor);
    }
}
