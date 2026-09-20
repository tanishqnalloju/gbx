//! Normalized skill record.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkillOrigin {
    /// marketplace | repo | path | url
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marketplace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

impl Default for SkillOrigin {
    fn default() -> Self {
        Self {
            kind: "path".into(),
            marketplace: None,
            repo: None,
            r#ref: None,
            sha: None,
            version: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct SkillTrust {
    pub has_scripts: bool,
    pub has_hooks: bool,
    pub has_mcp: bool,
    /// Scripts/hooks/mcp only active when user passed `--trust` on import.
    pub trusted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub name: String,
    /// Source namespace: agentskills | codex | claude | grok | cursor | local
    pub source: String,
    pub skill_md_path: PathBuf,
    #[serde(default)]
    pub frontmatter: SkillFrontmatter,
    pub body: String,
    #[serde(default)]
    pub resources: Vec<PathBuf>,
    #[serde(default)]
    pub origin: SkillOrigin,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default)]
    pub trust: SkillTrust,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct SkillFrontmatter {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub compatibility: Option<String>,
    #[serde(default)]
    pub metadata: serde_json::Map<String, serde_json::Value>,
    /// Extra unknown keys preserved as raw YAML string map when needed.
    #[serde(default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}
