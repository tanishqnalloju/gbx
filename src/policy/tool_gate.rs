//! Tool gate — allow | ask | deny via Jev.

use anyhow::Result;
use crate::jev::client::{choice_accepted, noul_decision, JevClient, JevSource};
use crate::jev::types::{Answer, AskRequest, StateDocument};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolAction {
    Allow,
    Ask,
    Deny,
}

impl ToolAction {
    pub fn parse(s: &str) -> Self {
        match s {
            "allow" => Self::Allow,
            "deny" => Self::Deny,
            _ => Self::Ask,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ToolGateDecision {
    pub action: ToolAction,
    pub destructive: bool,
    pub in_scope: bool,
    pub source: JevSource,
    pub used_conservative: bool,
}

pub struct ToolGate;

impl ToolGate {
    pub async fn decide(
        client: &mut JevClient,
        state: StateDocument,
    ) -> Result<ToolGateDecision> {
        let mut used_conservative = false;

        let (action_resp, src) = client
            .ask(&AskRequest {
                pack: "tool_gate".into(),
                question_id: "action".into(),
                state: state.clone(),
            })
            .await?;
        if src == JevSource::ConservativeDefault {
            used_conservative = true;
        }

        let mut action = match &action_resp.answer {
            Answer::Choice(c) => {
                let a = ToolAction::parse(&c.value);
                if !choice_accepted(c, &client.thresholds) && a == ToolAction::Allow {
                    ToolAction::Ask
                } else {
                    a
                }
            }
            _ => ToolAction::Ask,
        };

        let (dest_resp, src2) = client
            .ask(&AskRequest {
                pack: "tool_gate".into(),
                question_id: "destructive".into(),
                state: state.clone(),
            })
            .await?;
        if src2 == JevSource::ConservativeDefault {
            used_conservative = true;
        }
        let destructive = match &dest_resp.answer {
            Answer::Noul(n) => noul_decision(n, &client.thresholds).unwrap_or(true),
            _ => true,
        };

        let (scope_resp, src3) = client
            .ask(&AskRequest {
                pack: "tool_gate".into(),
                question_id: "in_scope".into(),
                state: state.clone(),
            })
            .await?;
        if src3 == JevSource::ConservativeDefault {
            used_conservative = true;
        }
        let in_scope = match &scope_resp.answer {
            Answer::Noul(n) => noul_decision(n, &client.thresholds).unwrap_or(false),
            _ => false,
        };

        if destructive && action == ToolAction::Allow {
            action = ToolAction::Ask;
        }
        if !in_scope && action == ToolAction::Allow {
            action = ToolAction::Deny;
        }

        Ok(ToolGateDecision {
            action,
            destructive,
            in_scope,
            source: src,
            used_conservative,
        })
    }

    /// Conservative default when Jev unavailable.
    pub fn conservative_default() -> ToolGateDecision {
        ToolGateDecision {
            action: ToolAction::Ask,
            destructive: true,
            in_scope: false,
            source: JevSource::ConservativeDefault,
            used_conservative: true,
        }
    }
}
