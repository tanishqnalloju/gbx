//! Canonical agentskills SKILL.md layout.

use anyhow::Result;
use std::path::Path;

use crate::skills::store;
use crate::skills::types::Skill;

pub fn import_agentskills(path: &Path, trust: bool) -> Result<Skill> {
    store::import_local(path, "agentskills", trust)
}
