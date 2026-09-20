//! Done / verify gate — optional prompt screen via Jev.

use anyhow::Result;
use crate::jev::client::{choice_accepted, noul_decision, JevClient, JevSource};
use crate::jev::types::{Answer, AskRequest, StateDocument};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoneVerdict {
    Done,
    Continue,
    RevertAndReplan,
}

impl DoneVerdict {
    pub fn parse(s: &str) -> Self {
        match s {
            "done" => Self::Done,
            "revert_and_replan" => Self::RevertAndReplan,
            _ => Self::Continue,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DoneDecision {
    pub verdict: DoneVerdict,
    pub goal_met: bool,
    pub tests_actually_ran: bool,
    pub diff_matches_plan: bool,
    pub source: JevSource,
    pub used_conservative: bool,
}

pub struct DoneGate;

impl DoneGate {
    pub async fn evaluate(
        client: &mut JevClient,
        state: StateDocument,
    ) -> Result<DoneDecision> {
        let mut used_conservative = false;

        let goal_met = ask_noul_default_false(client, &state, "goal_met", &mut used_conservative).await?;
        let tests_actually_ran =
            ask_noul_default_false(client, &state, "tests_actually_ran", &mut used_conservative).await?;
        let diff_matches_plan =
            ask_noul_default_false(client, &state, "diff_matches_plan", &mut used_conservative).await?;

        let (verdict_resp, src) = client
            .ask(&AskRequest {
                pack: "done".into(),
                question_id: "verdict".into(),
                state,
            })
            .await?;
        if src == JevSource::ConservativeDefault {
            used_conservative = true;
        }

        let mut verdict = match &verdict_resp.answer {
            Answer::Choice(c) => {
                let v = DoneVerdict::parse(&c.value);
                if !choice_accepted(c, &client.thresholds) && v == DoneVerdict::Done {
                    DoneVerdict::Continue
                } else {
                    v
                }
            }
            _ => DoneVerdict::Continue,
        };

        // Hard conservative: cannot be Done unless all three noul pass.
        if verdict == DoneVerdict::Done && !(goal_met && tests_actually_ran && diff_matches_plan) {
            verdict = DoneVerdict::Continue;
        }

        Ok(DoneDecision {
            verdict,
            goal_met,
            tests_actually_ran,
            diff_matches_plan,
            source: src,
            used_conservative,
        })
    }

    pub fn conservative_default() -> DoneDecision {
        DoneDecision {
            verdict: DoneVerdict::Continue,
            goal_met: false,
            tests_actually_ran: false,
            diff_matches_plan: false,
            source: JevSource::ConservativeDefault,
            used_conservative: true,
        }
    }
}

async fn ask_noul_default_false(
    client: &mut JevClient,
    state: &StateDocument,
    id: &str,
    used_conservative: &mut bool,
) -> Result<bool> {
    let (resp, src) = client
        .ask(&AskRequest {
            pack: "done".into(),
            question_id: id.into(),
            state: state.clone(),
        })
        .await?;
    if src == JevSource::ConservativeDefault {
        *used_conservative = true;
    }
    Ok(match &resp.answer {
        Answer::Noul(n) => noul_decision(n, &client.thresholds).unwrap_or(false),
        _ => false,
    })
}
