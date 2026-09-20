//! Policy unit tests with mocked Jev fixtures and missing-key conservative defaults.

use gbx::config::JevThresholds;
use gbx::jev::client::{conservative_default, JevClient, JevSource};
use gbx::jev::types::{Answer, AskRequest, ChoiceAnswer, NoulAnswer, StateDocument};
use gbx::policy::done_gate::{DoneGate, DoneVerdict};
use gbx::policy::router::{apply_router_defaults, TaskRouter};
use gbx::policy::tool_gate::{ToolAction, ToolGate};

fn mock_plan_ask(req: &AskRequest) -> Answer {
    // Explicit mock that mirrors conservative posture for key questions.
    conservative_default(&req.question_id)
}

#[tokio::test]
async fn missing_key_router_uses_conservative_plan_ask() {
    // Ensure no key in this process for the non-mock path isn't needed —
    // we use with_mock that returns conservative_default answers, and also
    // test the pure helper.
    let decision = apply_router_defaults(&JevThresholds::default());
    assert!(decision.used_conservative);
    assert_eq!(decision.harness, "plan");
    assert!(decision.needs_plan_first);
    assert!(decision.needs_human_gate);
    assert_eq!(decision.source, JevSource::ConservativeDefault);
}

#[tokio::test]
async fn mocked_router_prefer_plan() {
    let mut client = JevClient::with_mock(JevThresholds::default(), mock_plan_ask);
    let decision = TaskRouter::route(&mut client, StateDocument::default())
        .await
        .expect("route");
    assert_eq!(decision.harness, "plan");
    assert!(decision.needs_plan_first);
    assert!(decision.needs_human_gate);
}

#[tokio::test]
async fn tool_gate_conservative_is_ask() {
    let d = ToolGate::conservative_default();
    assert_eq!(d.action, ToolAction::Ask);
    assert!(d.destructive);
    assert!(!d.in_scope);
    assert!(d.used_conservative);
}

#[tokio::test]
async fn mocked_tool_gate_asks_when_destructive() {
    let mut client = JevClient::with_mock(JevThresholds::default(), mock_plan_ask);
    let d = ToolGate::decide(&mut client, StateDocument::default())
        .await
        .expect("decide");
    assert_eq!(d.action, ToolAction::Ask);
    assert!(d.destructive);
}

#[tokio::test]
async fn done_gate_conservative_continues() {
    let d = DoneGate::conservative_default();
    assert_eq!(d.verdict, DoneVerdict::Continue);
    assert!(!d.goal_met);
    assert!(!d.tests_actually_ran);
    assert!(!d.diff_matches_plan);
}

#[tokio::test]
async fn mocked_done_gate_refuses_done_without_evidence() {
    let mut client = JevClient::with_mock(JevThresholds::default(), mock_plan_ask);
    let d = DoneGate::evaluate(&mut client, StateDocument::default())
        .await
        .expect("evaluate");
    assert_eq!(d.verdict, DoneVerdict::Continue);
    assert!(!d.goal_met);
}

#[test]
fn conservative_default_harness_is_plan() {
    match conservative_default("harness") {
        Answer::Choice(ChoiceAnswer { value, .. }) => assert_eq!(value, "plan"),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn conservative_default_action_is_ask() {
    match conservative_default("action") {
        Answer::Choice(ChoiceAnswer { value, .. }) => assert_eq!(value, "ask"),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn conservative_default_needs_plan_first_yes() {
    match conservative_default("needs_plan_first") {
        Answer::Noul(NoulAnswer { yes, confidence }) => {
            assert!(yes);
            assert!(confidence >= 0.85);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn noul_threshold_uncertain_returns_none() {
    use gbx::jev::client::noul_decision;
    let ans = NoulAnswer {
        yes: true,
        confidence: 0.5,
    };
    assert_eq!(noul_decision(&ans, &JevThresholds::default()), None);
}

#[tokio::test]
async fn live_client_without_key_returns_conservative_source() {
    // Clear key for this test if present — we only check source tagging via ask().
    // Do not print any secret values.
    let had = std::env::var_os("TYPESAFE_API_KEY");
    std::env::remove_var("TYPESAFE_API_KEY");

    let mut client = JevClient::new(JevThresholds::default());
    let (resp, src) = client
        .ask(&AskRequest {
            pack: "router".into(),
            question_id: "harness".into(),
            state: StateDocument::default(),
        })
        .await
        .expect("ask");

    assert_eq!(src, JevSource::ConservativeDefault);
    assert_eq!(resp.source, "conservative_default");
    match resp.answer {
        Answer::Choice(c) => assert_eq!(c.value, "plan"),
        other => panic!("unexpected {other:?}"),
    }

    if let Some(v) = had {
        std::env::set_var("TYPESAFE_API_KEY", v);
    }
}
