//! Permission policy stubs.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDefault {
    #[default]
    Ask,
    /// Auto-allow routine tools; dangerous tools still ask (future Jev tool-gate).
    #[serde(alias = "allow")]
    Auto,
    /// Skip interactive prompts; deny rules and sandbox still apply.
    #[serde(alias = "always-approve")]
    AlwaysApprove,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PermissionState {
    pub always_approve: bool,
    pub default: PermissionDefault,
}

impl PermissionState {
    pub fn allow_tool(&self, _tool: &str) -> bool {
        if self.always_approve {
            return true;
        }
        matches!(
            self.default,
            PermissionDefault::Auto | PermissionDefault::AlwaysApprove
        )
    }
}
