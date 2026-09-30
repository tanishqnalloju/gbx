//! Harness YAML — pluggable agent loop definitions + tiny execution engine.
//!
//! Built-in harnesses ship under `harnesses/builtin/` and are embedded so
//! `gbx harnesses` always lists them. Project/user/examples YAML can override by name.
//!
//! Modes = permission/capability envelope. Harnesses = the step loop that runs.

mod engine;

pub use engine::{HarnessRunner, RunOptions, RunReport, StepOutcome, StepReport};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::sandbox::SandboxMode;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Jev,
    Prompt,
    Tool,
    Subagent,
    Parallel,
    Gate,
    Human,
}

/// Match condition for post-step branching (jev noul / choice / score).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BranchWhen {
    /// Match a noul yes/no answer (after gbx thresholds).
    #[serde(default)]
    pub noul: Option<bool>,
    /// Match a choice value (exact string).
    #[serde(default)]
    pub choice: Option<String>,
    /// Match a score level label.
    #[serde(default)]
    pub score: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnBranch {
    pub when: BranchWhen,
    /// Jump to a named step. Special: `__stop__` ends the run.
    pub next: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub kind: StepKind,
    pub name: Option<String>,
    #[serde(default)]
    pub config: serde_yaml::Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_branches: Vec<OnBranch>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Harness {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub entry_mode: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub steps: Vec<Step>,
    pub stop_when: Option<String>,
    #[serde(default)]
    pub sandbox: SandboxMode,
}

/// Embedded built-in harness YAML (name, source text).
const BUILTIN_YAML: &[(&str, &str)] = &[
    ("implement", include_str!("../../harnesses/builtin/implement.yaml")),
    ("plan-only", include_str!("../../harnesses/builtin/plan-only.yaml")),
    ("explore", include_str!("../../harnesses/builtin/explore.yaml")),
    ("review", include_str!("../../harnesses/builtin/review.yaml")),
    ("research", include_str!("../../harnesses/builtin/research.yaml")),
];

const BUILTIN_SOURCE: &str = "builtin";

pub fn builtin_harness_names() -> Vec<&'static str> {
    BUILTIN_YAML.iter().map(|(n, _)| *n).collect()
}

pub fn load_harness_yaml(text: &str, label: &str) -> Result<Harness> {
    serde_yaml::from_str(text).with_context(|| format!("parse harness {label}"))
}

pub fn load_harness(path: &Path) -> Result<Harness> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("read harness {}", path.display()))?;
    load_harness_yaml(&text, &path.display().to_string())
}

pub fn load_builtin(name: &str) -> Result<Harness> {
    let (_, text) = BUILTIN_YAML
        .iter()
        .find(|(n, _)| *n == name)
        .with_context(|| format!("unknown built-in harness: {name}"))?;
    load_harness_yaml(text, name)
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

/// Discover harnesses: built-ins first, then filesystem overlays.
/// Precedence (later wins): builtin < examples < ~/.gbx/harnesses < .gbx/harnesses
pub fn discover_harnesses(_config: &Config) -> Result<Vec<(String, Source)>> {
    let mut map: BTreeMap<String, Source> = BTreeMap::new();

    for (name, _) in BUILTIN_YAML {
        map.insert((*name).to_string(), Source::Builtin);
    }

    let mut dirs = vec![PathBuf::from("examples/.gbx/harnesses")];
    if let Some(user) = Config::user_harnesses_dir() {
        dirs.push(user);
    }
    dirs.push(Config::project_harnesses_dir());

    for dir in dirs {
        // Treat NotFound as empty: avoids TOCTOU flakes when another test
        // briefly changes process cwd (relative dirs like examples/.gbx/…).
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

/// Resolve a harness by name: filesystem overlay first, then built-in.
pub fn resolve_harness(config: &Config, name: &str) -> Result<Harness> {
    let discovered = discover_harnesses(config)?;
    if let Some((_, Source::Path(path))) = discovered.iter().find(|(n, _)| n == name) {
        return load_harness(path);
    }
    if let Some((_, Source::Builtin)) = discovered.iter().find(|(n, _)| n == name) {
        return load_builtin(name);
    }
    anyhow::bail!(
        "harness not found: {name} (try `gbx harnesses`; built-ins: {})",
        builtin_harness_names().join(", ")
    );
}

pub fn list_or_show(config: &Config, name: Option<&str>) -> Result<()> {
    let items = discover_harnesses(config)?;
    if let Some(n) = name {
        let h = resolve_harness(config, n)?;
        println!("{}", serde_yaml::to_string(&h)?);
    } else {
        if items.is_empty() {
            println!("(no harnesses found)");
        }
        for (name, source) in &items {
            let desc = match source {
                Source::Builtin => load_builtin(name)
                    .map(|h| h.description)
                    .unwrap_or_default(),
                Source::Path(p) => load_harness(p)
                    .map(|h| h.description)
                    .unwrap_or_default(),
            };
            let short = if desc.is_empty() {
                String::new()
            } else {
                format!("\t{desc}")
            };
            println!("{name}\t{}{short}", source.display());
        }
        println!("default harness: {}", config.default_harness);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_five_builtins_parse() {
        let names = builtin_harness_names();
        assert_eq!(names.len(), 5);
        for name in &names {
            let h = load_builtin(name).unwrap_or_else(|e| panic!("load {name}: {e}"));
            assert_eq!(&h.name, name);
            assert!(!h.description.is_empty(), "{name} needs description");
            assert!(!h.entry_mode.is_empty(), "{name} needs entry_mode");
            assert!(!h.steps.is_empty(), "{name} needs steps");
        }
    }

    #[test]
    fn discover_includes_builtins() {
        let _cwd = crate::test_support::cwd_lock();
        let cfg = Config::default();
        let items = discover_harnesses(&cfg).unwrap();
        let names: Vec<_> = items.iter().map(|(n, _)| n.as_str()).collect();
        for expected in builtin_harness_names() {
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
        let h = resolve_harness(&cfg, "review").unwrap();
        assert_eq!(h.name, "review");
        assert_eq!(h.entry_mode, "review");
    }

    #[test]
    fn root_cause_example_parses() {
        let _cwd = crate::test_support::cwd_lock();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("examples/.gbx/harnesses/root-cause.yaml");
        if !path.exists() {
            return;
        }
        let h = load_harness(&path).unwrap();
        assert_eq!(h.name, "root-cause");
        assert!(h.steps.len() >= 4);
    }

    #[test]
    fn step_on_branches_roundtrip() {
        let yaml = r#"
name: branchy
version: "1.0.0"
entry_mode: implement
steps:
  - kind: jev
    name: check
    config:
      pack: done
      question: goal_met
    on_branches:
      - when:
          noul: true
        next: __stop__
      - when:
          noul: false
        next: again
"#;
        let h = load_harness_yaml(yaml, "branchy").unwrap();
        assert_eq!(h.steps[0].on_branches.len(), 2);
        assert_eq!(h.steps[0].on_branches[0].when.noul, Some(true));
        assert_eq!(h.steps[0].on_branches[0].next, "__stop__");
    }
}
