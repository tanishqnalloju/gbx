//! Mode YAML — session/permission/capability.
//!
//! Built-in modes ship under `modes/builtin/` and are embedded so
//! `gbx modes` always lists them regardless of cwd. Project/user YAML
//! under `.gbx/modes/` (and `examples/.gbx/modes/`) can override by name.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::permission::PermissionDefault;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Ask,
    Plan,
    Implement,
    Review,
    Research,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToolPolicy {
    #[serde(default)]
    pub allow: Vec<String>,
    #[serde(default)]
    pub deny: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct JevGates {
    #[serde(default = "default_true")]
    pub router: bool,
    #[serde(default = "default_true")]
    pub tool_gate: bool,
    #[serde(default = "default_true")]
    pub done_gate: bool,
    /// Screen / visual gate (reserved; unused until wired).
    #[serde(default)]
    pub screen: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mode {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub capability: Capability,
    #[serde(default)]
    pub tools: ToolPolicy,
    #[serde(default)]
    pub permission_default: PermissionDefault,
    #[serde(default)]
    pub jev_gates: JevGates,
    pub model: Option<String>,
    pub system_prompt_extra: Option<String>,
    #[serde(default)]
    pub plan_required: bool,
}

/// Embedded built-in mode YAML (name, source text).
const BUILTIN_YAML: &[(&str, &str)] = &[
    ("ask", include_str!("../../modes/builtin/ask.yaml")),
    ("plan", include_str!("../../modes/builtin/plan.yaml")),
    ("implement", include_str!("../../modes/builtin/implement.yaml")),
    ("review", include_str!("../../modes/builtin/review.yaml")),
    ("research", include_str!("../../modes/builtin/research.yaml")),
    ("auto", include_str!("../../modes/builtin/auto.yaml")),
    ("always-approve", include_str!("../../modes/builtin/always-approve.yaml")),
    ("power", include_str!("../../modes/builtin/power.yaml")),
];

const BUILTIN_SOURCE: &str = "builtin";

pub fn builtin_mode_names() -> Vec<&'static str> {
    BUILTIN_YAML.iter().map(|(n, _)| *n).collect()
}

pub fn load_mode_yaml(text: &str, label: &str) -> Result<Mode> {
    serde_yaml::from_str(text).with_context(|| format!("parse mode {label}"))
}

pub fn load_mode(path: &Path) -> Result<Mode> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("read mode {}", path.display()))?;
    load_mode_yaml(&text, &path.display().to_string())
}

pub fn load_builtin(name: &str) -> Result<Mode> {
    let (_, text) = BUILTIN_YAML
        .iter()
        .find(|(n, _)| *n == name)
        .with_context(|| format!("unknown built-in mode: {name}"))?;
    load_mode_yaml(text, name)
}

/// Resolve a mode by name: project/examples YAML first, then built-in.
pub fn resolve_mode(config: &Config, name: &str) -> Result<Mode> {
    let discovered = discover_modes(config)?;
    if let Some((_, Source::Path(path))) = discovered.iter().find(|(n, _)| n == name) {
        return load_mode(path);
    }
    if let Some((_, Source::Builtin)) = discovered.iter().find(|(n, _)| n == name) {
        return load_builtin(name);
    }
    anyhow::bail!("mode not found: {name}");
}

#[derive(Debug, Clone)]
pub enum Source {
    Builtin,
    Path(PathBuf),
}

impl Source {
    pub fn display(&self) -> String {
        match self {
            Self::Builtin => BUILTIN_SOURCE.to_string(),
            Self::Path(p) => p.display().to_string(),
        }
    }
}

/// Discover modes: built-ins first, then filesystem overlays (project wins over examples).
pub fn discover_modes(_config: &Config) -> Result<Vec<(String, Source)>> {
    let mut map: BTreeMap<String, Source> = BTreeMap::new();

    for (name, _) in BUILTIN_YAML {
        map.insert((*name).to_string(), Source::Builtin);
    }

    let dirs = [
        PathBuf::from("examples/.gbx/modes"),
        Config::project_modes_dir(),
    ];
    for dir in dirs {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("yaml") | Some("yml")
            ) {
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown")
                    .to_string();
                map.insert(name, Source::Path(path));
            }
        }
    }

    Ok(map.into_iter().collect())
}

pub fn list_or_show(config: &Config, name: Option<&str>) -> Result<()> {
    let modes = discover_modes(config)?;
    if let Some(n) = name {
        let mode = resolve_mode(config, n)?;
        println!("{}", serde_yaml::to_string(&mode)?);
    } else {
        if modes.is_empty() {
            println!("(no modes found)");
        }
        for (name, source) in modes {
            println!("{name}\t{}", source.display());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_builtins_parse() {
        let names = builtin_mode_names();
        assert_eq!(names.len(), 8);
        for name in &names {
            let mode = load_builtin(name).unwrap_or_else(|e| panic!("load {name}: {e}"));
            assert_eq!(&mode.name, name);
            assert!(!mode.description.is_empty(), "{name} needs description");
        }
    }

    #[test]
    fn power_is_stub() {
        let mode = load_builtin("power").unwrap();
        assert!(
            mode.description.to_uppercase().contains("STUB")
                || mode.description.contains("TODO"),
            "power description should mark stub: {}",
            mode.description
        );
        let extra = mode.system_prompt_extra.unwrap_or_default();
        assert!(extra.contains("TODO") || extra.to_lowercase().contains("placeholder"));
    }

    #[test]
    fn ask_denies_writes() {
        let mode = load_builtin("ask").unwrap();
        assert!(matches!(mode.capability, Capability::Ask));
        assert!(mode.tools.deny.iter().any(|t| t == "write"));
        assert!(mode.tools.deny.iter().any(|t| t == "bash"));
        assert_eq!(mode.permission_default, PermissionDefault::Ask);
    }

    #[test]
    fn plan_requires_plan() {
        let mode = load_builtin("plan").unwrap();
        assert!(mode.plan_required);
        assert!(matches!(mode.capability, Capability::Plan));
    }

    #[test]
    fn auto_and_always_approve_permission() {
        let auto = load_builtin("auto").unwrap();
        assert_eq!(auto.permission_default, PermissionDefault::Auto);
        let aa = load_builtin("always-approve").unwrap();
        assert_eq!(aa.permission_default, PermissionDefault::AlwaysApprove);
    }

    #[test]
    fn discover_includes_builtins() {
        let _cwd = crate::test_support::cwd_lock();
        let cfg = Config::default();
        let modes = discover_modes(&cfg).unwrap();
        let names: Vec<_> = modes.iter().map(|(n, _)| n.as_str()).collect();
        for expected in builtin_mode_names() {
            assert!(
                names.contains(&expected),
                "missing built-in {expected} in {names:?}"
            );
        }
    }

    #[test]
    fn resolve_builtin_by_name() {
        let _cwd = crate::test_support::cwd_lock();
        let cfg = Config::default();
        let mode = resolve_mode(&cfg, "implement").unwrap();
        assert_eq!(mode.name, "implement");
        assert!(matches!(mode.capability, Capability::Implement));
    }
}
