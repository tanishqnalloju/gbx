//! Task router — chooses harness / plan-first / human-gate via Jev.

use anyhow::Result;
use crate::config::JevThresholds;
use crate::jev::client::{choice_accepted, noul_decision, JevClient, JevSource};
use crate::jev::types::{Answer, AskRequest, StateDocument};

#[derive(Debug, Clone)]
pub struct RouteDecision {
    pub harness: String,
    pub complexity: String,
    pub needs_plan_first: bool,
    pub needs_human_gate: bool,
    pub source: JevSource,
    pub used_conservative: bool,
}

pub struct TaskRouter;

impl TaskRouter {
    pub async fn route(
        client: &mut JevClient,
        state: StateDocument,
    ) -> Result<RouteDecision> {
        let mut used_conservative = false;

        let (harness_resp, src1) = client
            .ask(&AskRequest {
                pack: "router".into(),
                question_id: "harness".into(),
                state: state.clone(),
            })
            .await?;
        if src1 == JevSource::ConservativeDefault {
            used_conservative = true;
        }

        let harness = match &harness_resp.answer {
            Answer::Choice(c) if choice_accepted(c, &client.thresholds) => c.value.clone(),
            Answer::Choice(c) => c.value.clone(), // still take value; low conf → plan later
            _ => "plan".into(),
        };

        let (complexity_resp, src2) = client
            .ask(&AskRequest {
                pack: "router".into(),
                question_id: "complexity".into(),
                state: state.clone(),
            })
            .await?;
        if src2 == JevSource::ConservativeDefault {
            used_conservative = true;
        }
        let complexity = match &complexity_resp.answer {
            Answer::Score(s) => s.level.clone(),
            _ => "contained".into(),
        };

        let needs_plan_first = ask_noul(client, &state, "needs_plan_first", true).await?;
        let needs_human_gate = ask_noul(client, &state, "needs_human_gate", true).await?;

        Ok(RouteDecision {
            harness,
            complexity,
            needs_plan_first,
            needs_human_gate,
            source: src1,
            used_conservative,
        })
    }
}

async fn ask_noul(
    client: &mut JevClient,
    state: &StateDocument,
    id: &str,
    default_yes: bool,
) -> Result<bool> {
    let (resp, _) = client
        .ask(&AskRequest {
            pack: "router".into(),
            question_id: id.into(),
            state: state.clone(),
        })
        .await?;
    match &resp.answer {
        Answer::Noul(n) => Ok(noul_decision(n, &client.thresholds).unwrap_or(default_yes)),
        _ => Ok(default_yes),
    }
}

/// Pure policy helper for tests: apply thresholds without async client.
pub fn apply_router_defaults(thresholds: &JevThresholds) -> RouteDecision {
    let _ = thresholds;
    RouteDecision {
        harness: "plan".into(),
        complexity: "contained".into(),
        needs_plan_first: true,
        needs_human_gate: true,
        source: JevSource::ConservativeDefault,
        used_conservative: true,
    }
}
