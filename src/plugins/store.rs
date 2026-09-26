//! Plugin storage under `~/.gbx/plugins/<source>/<id>/`.

use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

use super::manifest::{
    find_plugin_manifest, load_manifest, manifest_declares_mcp, skills_dir, PluginLayout,
};
use super::types::{Plugin, PluginOrigin};
use crate::skills::frontmatter::detect_trust_flags;
use crate::skills::store as skill_store;
use crate::skills::types::SkillTrust;

pub fn gbx_home() -> Result<PathBuf> {
    if let Ok(override_home) = std::env::var("GBX_HOME") {
        if !override_home.is_empty() {
            return Ok(PathBuf::from(override_home));
        }
    }
    let home = dirs::home_dir().context("HOME not set")?;
    Ok(home.join(".gbx"))
}

pub fn plugins_root() -> Result<PathBuf> {
    Ok(gbx_home()?.join("plugins"))
}

pub fn plugin_dir(source: &str, id: &str) -> Result<PathBuf> {
    Ok(plugins_root()?.join(source).join(id))
}

/// Skill source namespace for skills imported from a plugin, e.g. `plugin:pstack`.
pub fn skill_source_for(id: &str) -> String {
    format!("plugin:{id}")
}

fn layout_source(layout: PluginLayout) -> &'static str {
    match layout {
        PluginLayout::Cursor => "cursor",
        PluginLayout::Claude => "claude",
    }
}

/// Import a local Cursor / Claude plugin pack into `~/.gbx/plugins/` and link skills.
pub fn import_local(path: &Path, trust: bool) -> Result<Plugin> {
    let (plugin_root, manifest_path, layout) = find_plugin_manifest(path)?;
    let manifest = load_manifest(&manifest_path)?;
    let id = manifest.name.clone();
    if id.is_empty() || id.contains('/') || id.contains('\\') {
        bail!("invalid plugin name: {id:?}");
    }
    let source = layout_source(layout).to_string();
    let dest = plugin_dir(&source, &id)?;

    if dest.exists() {
        fs::remove_dir_all(&dest)
            .with_context(|| format!("replace existing plugin at {}", dest.display()))?;
    }
    fs::create_dir_all(dest.parent().unwrap())?;
    copy_dir_filtered(&plugin_root, &dest)?;

    let skills_src = skills_dir(&plugin_root, &manifest);
    let skill_source = skill_source_for(&id);
    let mut skill_names = Vec::new();
    let mut has_scripts = false;
    let mut has_hooks = false;
    let mut has_mcp = manifest_declares_mcp(&manifest);

    // Also detect mcp.json at plugin root (github plugin layout).
    if dest.join("mcp.json").is_file()
        || plugin_root.join("mcp.json").is_file()
        || dest.join("mcpServers.json").is_file()
    {
        has_mcp = true;
    }

    if skills_src.is_dir() {
        for ent in fs::read_dir(&skills_src)?.flatten() {
            let p = ent.path();
            if !p.is_dir() {
                continue;
            }
            if !p.join("SKILL.md").is_file() {
                continue;
            }
            let sk = skill_store::import_local(&p, &skill_source, trust)?;
            if sk.trust.has_scripts {
                has_scripts = true;
            }
            if sk.trust.has_hooks {
                has_hooks = true;
            }
            if sk.trust.has_mcp {
                has_mcp = true;
            }
            skill_names.push(sk.name);
        }
        skill_names.sort();
    }

    // Scan installed plugin tree for hooks/scripts at pack level.
    let resources = collect_files(&dest)?;
    let (pack_scripts, pack_hooks, pack_mcp) = detect_trust_flags(&resources);
    has_scripts |= pack_scripts;
    has_hooks |= pack_hooks;
    has_mcp |= pack_mcp;

    let plugin = Plugin {
        id: id.clone(),
        source: source.clone(),
        skill_source: skill_source.clone(),
        root: dest.clone(),
        manifest,
        skill_names,
        origin: PluginOrigin {
            kind: "path".into(),
            path: Some(plugin_root.display().to_string()),
            ..Default::default()
        },
        trust: SkillTrust {
            has_scripts,
            has_hooks,
            has_mcp,
            trusted: trust,
        },
        enabled: true,
    };

    let meta = dest.join(".gbx-plugin.json");
    fs::write(
        &meta,
        serde_json::to_string_pretty(&plugin).unwrap_or_default(),
    )?;

    Ok(plugin)
}

/// Copy plugin tree, skipping heavy / irrelevant dirs (.git, node_modules, target, …).
fn copy_dir_filtered(src: &Path, dst: &Path) -> Result<()> {
    const SKIP: &[&str] = &[
        ".git",
        "node_modules",
        "target",
        ".cache-complete",
        "pnpm-lock.yaml",
        "package-lock.json",
    ];
    fn should_skip(name: &str) -> bool {
        SKIP.iter().any(|s| *s == name)
    }

    if src.is_file() {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
        return Ok(());
    }
    fs::create_dir_all(dst)?;
    for ent in fs::read_dir(src)? {
        let ent = ent?;
        let name = ent.file_name();
        let name_str = name.to_string_lossy();
        if should_skip(&name_str) {
            continue;
        }
        let ty = ent.file_type()?;
        let to = dst.join(&name);
        if ty.is_dir() {
            copy_dir_filtered(&ent.path(), &to)?;
        } else if ty.is_file() {
            fs::copy(ent.path(), &to)?;
        }
    }
    Ok(())
}

fn collect_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for ent in fs::read_dir(dir)? {
            let ent = ent?;
            let p = ent.path();
            if p.is_dir() {
                let name = ent.file_name().to_string_lossy().to_string();
                if name == ".git" || name == "node_modules" {
                    continue;
                }
                walk(&p, out)?;
            } else {
                out.push(p);
            }
        }
        Ok(())
    }
    if root.is_dir() {
        walk(root, &mut out)?;
    }
    Ok(out)
}

pub fn list_installed() -> Result<Vec<Plugin>> {
    let root = plugins_root()?;
    if !root.exists() {
        return Ok(vec![]);
    }
    let mut plugins = Vec::new();
    for source_ent in fs::read_dir(&root)?.flatten() {
        if !source_ent.path().is_dir() {
            continue;
        }
        for plug_ent in fs::read_dir(source_ent.path())?.flatten() {
            if !plug_ent.path().is_dir() {
                continue;
            }
            let meta = plug_ent.path().join(".gbx-plugin.json");
            if meta.is_file() {
                if let Ok(text) = fs::read_to_string(&meta) {
                    if let Ok(p) = serde_json::from_str::<Plugin>(&text) {
                        plugins.push(p);
                        continue;
                    }
                }
            }
            // Fallback: re-read manifest
            if let Ok((pr, mp, layout)) = find_plugin_manifest(&plug_ent.path()) {
                if let Ok(manifest) = load_manifest(&mp) {
                    let id = manifest.name.clone();
                    plugins.push(Plugin {
                        id: id.clone(),
                        source: layout_source(layout).into(),
                        skill_source: skill_source_for(&id),
                        root: pr,
                        manifest,
                        skill_names: vec![],
                        origin: PluginOrigin::default(),
                        trust: SkillTrust::default(),
                        enabled: true,
                    });
                }
            }
        }
    }
    plugins.sort_by(|a, b| (&a.source, &a.id).cmp(&(&b.source, &b.id)));
    Ok(plugins)
}

pub fn find_by_id(id: &str) -> Result<Option<Plugin>> {
    let all = list_installed()?;
    Ok(all.into_iter().find(|p| p.id == id || p.skill_source == id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Serialize env mutation across tests in this module.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn write_mini_plugin(root: &Path) {
        fs::create_dir_all(root.join(".cursor-plugin")).unwrap();
        fs::create_dir_all(root.join("skills/hello-plugin")).unwrap();
        fs::write(
            root.join(".cursor-plugin/plugin.json"),
            r#"{
  "name": "mini-plugin",
  "displayName": "Mini Plugin",
  "version": "0.1.0",
  "description": "Fixture plugin for gbx tests",
  "author": { "name": "gbx" },
  "license": "MIT",
  "skills": "./skills/"
}"#,
        )
        .unwrap();
        fs::write(
            root.join("skills/hello-plugin/SKILL.md"),
            r#"---
name: hello-plugin
description: Say hello from a fixture plugin skill
license: MIT
---
# Hello plugin

A tiny skill inside mini-plugin.
"#,
        )
        .unwrap();
    }

    #[test]
    fn import_into_temp_gbx_home() {
        let _guard = ENV_LOCK.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let gbx = tmp.path().join("gbx-home");
        let plugin_src = tmp.path().join("mini-plugin");
        write_mini_plugin(&plugin_src);

        let old_gbx = std::env::var("GBX_HOME").ok();
        std::env::set_var("GBX_HOME", &gbx);

        let plugin = import_local(&plugin_src, false).unwrap();
        assert_eq!(plugin.id, "mini-plugin");
        assert_eq!(plugin.source, "cursor");
        assert_eq!(plugin.skill_source, "plugin:mini-plugin");
        assert_eq!(plugin.skill_names, vec!["hello-plugin".to_string()]);
        assert!(plugin.root.join(".gbx-plugin.json").is_file());
        assert!(plugin.root.join(".cursor-plugin/plugin.json").is_file());
        assert!(!plugin.trust.trusted);

        let listed = list_installed().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, "mini-plugin");

        let skills = skill_store::list_installed().unwrap();
        assert!(
            skills
                .iter()
                .any(|s| s.source == "plugin:mini-plugin" && s.name == "hello-plugin"),
            "expected plugin skill in skills list, got: {:?}",
            skills
                .iter()
                .map(|s| format!("{}/{}", s.source, s.name))
                .collect::<Vec<_>>()
        );

        match old_gbx {
            Some(h) => std::env::set_var("GBX_HOME", h),
            None => std::env::remove_var("GBX_HOME"),
        }
    }

    #[test]
    fn trust_flags_mcp_from_manifest() {
        let _guard = ENV_LOCK.lock().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let old_gbx = std::env::var("GBX_HOME").ok();
        std::env::set_var("GBX_HOME", tmp.path().join("gbx-home"));

        let plugin_src = tmp.path().join("with-mcp");
        write_mini_plugin(&plugin_src);
        fs::write(
            plugin_src.join(".cursor-plugin/plugin.json"),
            r#"{"name":"with-mcp","skills":"./skills/","mcpServers":{"x":{"command":"npx"}}}"#,
        )
        .unwrap();
        let plugin = import_local(&plugin_src, false).unwrap();
        assert!(plugin.trust.has_mcp);
        assert!(!plugin.trust.trusted);

        match old_gbx {
            Some(h) => std::env::set_var("GBX_HOME", h),
            None => std::env::remove_var("GBX_HOME"),
        }
    }
}
