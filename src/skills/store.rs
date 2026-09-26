//! Skill storage under `~/.gbx/skills/<source>/<name>/`.

use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

use super::frontmatter::parse_skill_md;
use super::types::{Skill, SkillOrigin, SkillTrust};

pub fn skills_root() -> Result<PathBuf> {
    if let Ok(override_home) = std::env::var("GBX_HOME") {
        if !override_home.is_empty() {
            return Ok(PathBuf::from(override_home).join("skills"));
        }
    }
    let home = dirs::home_dir().context("HOME not set")?;
    Ok(home.join(".gbx").join("skills"))
}

pub fn skill_dir(source: &str, name: &str) -> Result<PathBuf> {
    Ok(skills_root()?.join(source).join(name))
}

/// Copy a local skill directory into the store. Requires `--trust` to mark scripts/hooks/mcp trusted.
pub fn import_local(path: &Path, source: &str, trust: bool) -> Result<Skill> {
    if !path.exists() {
        bail!("path does not exist: {}", path.display());
    }

    let skill_md = find_skill_md(path)?;
    let text = fs::read_to_string(&skill_md)
        .with_context(|| format!("read {}", skill_md.display()))?;
    let (fm, body) = parse_skill_md(&text)?;
    let name = fm
        .name
        .clone()
        .or_else(|| {
            path.file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| "unnamed".into());

    let dest = skill_dir(source, &name)?;
    if dest.exists() {
        fs::remove_dir_all(&dest)
            .with_context(|| format!("replace existing skill at {}", dest.display()))?;
    }
    fs::create_dir_all(dest.parent().unwrap())?;
    copy_dir_recursive(path, &dest)?;

    let resources = collect_resources(&dest)?;
    let (has_scripts, has_hooks, has_mcp) = super::frontmatter::detect_trust_flags(&resources);
    if (has_scripts || has_hooks || has_mcp) && !trust {
        // Still import files, but mark untrusted — scripts/hooks/mcp disabled.
    }

    let skill = Skill {
        name: name.clone(),
        source: source.into(),
        skill_md_path: dest.join("SKILL.md"),
        license: fm.license.clone(),
        frontmatter: fm,
        body,
        resources,
        origin: SkillOrigin {
            kind: "path".into(),
            ..Default::default()
        },
        trust: SkillTrust {
            has_scripts,
            has_hooks,
            has_mcp,
            trusted: trust,
        },
    };

    let meta_path = dest.join(".gbx-skill.json");
    fs::write(
        &meta_path,
        serde_json::to_string_pretty(&skill).unwrap_or_default(),
    )?;

    Ok(skill)
}

fn find_skill_md(path: &Path) -> Result<PathBuf> {
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    let candidate = path.join("SKILL.md");
    if candidate.is_file() {
        return Ok(candidate);
    }
    // nested one level
    if let Ok(rd) = fs::read_dir(path) {
        for ent in rd.flatten() {
            let p = ent.path().join("SKILL.md");
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    bail!("no SKILL.md found under {}", path.display())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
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
        let ty = ent.file_type()?;
        let to = dst.join(ent.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&ent.path(), &to)?;
        } else {
            fs::copy(ent.path(), &to)?;
        }
    }
    Ok(())
}

fn collect_resources(root: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for ent in fs::read_dir(dir)? {
            let ent = ent?;
            let p = ent.path();
            if p.is_dir() {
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

pub fn list_installed() -> Result<Vec<Skill>> {
    let root = skills_root()?;
    if !root.exists() {
        return Ok(vec![]);
    }
    let mut skills = Vec::new();
    for source_ent in fs::read_dir(&root)?.flatten() {
        if !source_ent.path().is_dir() {
            continue;
        }
        let source = source_ent.file_name().to_string_lossy().to_string();
        for skill_ent in fs::read_dir(source_ent.path())?.flatten() {
            if !skill_ent.path().is_dir() {
                continue;
            }
            let meta = skill_ent.path().join(".gbx-skill.json");
            if meta.is_file() {
                if let Ok(text) = fs::read_to_string(&meta) {
                    if let Ok(sk) = serde_json::from_str::<Skill>(&text) {
                        skills.push(sk);
                        continue;
                    }
                }
            }
            // Fallback: parse SKILL.md
            let sm = skill_ent.path().join("SKILL.md");
            if sm.is_file() {
                if let Ok(text) = fs::read_to_string(&sm) {
                    if let Ok((fm, body)) = parse_skill_md(&text) {
                        let name = fm
                            .name
                            .clone()
                            .unwrap_or_else(|| skill_ent.file_name().to_string_lossy().into());
                        skills.push(Skill {
                            name,
                            source: source.clone(),
                            skill_md_path: sm,
                            license: fm.license.clone(),
                            frontmatter: fm,
                            body,
                            resources: vec![],
                            origin: SkillOrigin::default(),
                            trust: SkillTrust::default(),
                        });
                    }
                }
            }
        }
    }
    skills.sort_by(|a, b| (&a.source, &a.name).cmp(&(&b.source, &b.name)));
    Ok(skills)
}
