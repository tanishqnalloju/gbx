//! Unit tests for the live SDK client path using wiremock — no live API required.

use gbx::config::JevThresholds;
use gbx::jev::client::{from_typesafe_answer, JevClient, JevSource};
use gbx::jev::types::{Answer, AskRequest, NoulAnswer, StateDocument};
use serde_json::json;
use std::path::PathBuf;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn packs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packs/jev")
}

#[tokio::test]
async fn sdk_path_noul_via_wiremock() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/systemone"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "model": "jev-test",
            "answers": {
                "needs_plan_first": { "type": "noul", "noul": 0.91 }
            },
            "usage": { "input_tokens": 10, "output_tokens": 2 }
        })))
        .mount(&server)
        .await;

    let sdk = typesafe::Client::builder()
        .api_key("test-key-not-a-secret")
        .base_url(format!("{}/v1/systemone", server.uri()))
        .no_retry()
        .build()
        .expect("sdk client");

    let mut client = JevClient::with_sdk_client(JevThresholds::default(), packs_dir(), sdk);
    let (resp, src) = client
        .ask(&AskRequest {
            pack: "router".into(),
            question_id: "needs_plan_first".into(),
            state: StateDocument::default(),
        })
        .await
        .expect("ask");

    assert_eq!(src, JevSource::Sdk);
    assert_eq!(resp.source, "sdk");
    match resp.answer {
        Answer::Noul(NoulAnswer { yes, confidence }) => {
            assert!(yes);
            assert!(confidence >= 0.9);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[tokio::test]
async fn sdk_path_choice_and_score_via_wiremock() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/systemone"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "model": "jev-test",
            "answers": {
                "harness": {
                    "type": "choice",
                    "choice": "implement",
                    "probabilities": { "implement": 0.7, "plan": 0.3 },
                    "confidence": 0.65
                }
            }
        })))
        .mount(&server)
        .await;

    let sdk = typesafe::Client::builder()
        .api_key("test-key-not-a-secret")
        .base_url(format!("{}/v1/systemone", server.uri()))
        .no_retry()
        .build()
        .expect("sdk client");

    let mut client = JevClient::with_sdk_client(JevThresholds::default(), packs_dir(), sdk);
    let (resp, src) = client
        .ask(&AskRequest {
            pack: "router".into(),
            question_id: "harness".into(),
            state: StateDocument::default(),
        })
        .await
        .expect("ask");

    assert_eq!(src, JevSource::Sdk);
    match resp.answer {
        Answer::Choice(c) => {
            assert_eq!(c.value, "implement");
            assert!((c.confidence - 0.65).abs() < 1e-9);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[tokio::test]
async fn sdk_http_error_falls_back_to_conservative_without_cli() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
        .mount(&server)
        .await;

    let sdk = typesafe::Client::builder()
        .api_key("test-key-not-a-secret")
        .base_url(format!("{}/v1/systemone", server.uri()))
        .no_retry()
        .build()
        .expect("sdk client");

    // Ensure no CLI path interferes; injected sdk fails → conservative.
    let mut client = JevClient::with_sdk_client(JevThresholds::default(), packs_dir(), sdk);
    let (resp, src) = client
        .ask(&AskRequest {
            pack: "router".into(),
            question_id: "harness".into(),
            state: StateDocument::default(),
        })
        .await
        .expect("ask");

    assert_eq!(src, JevSource::ConservativeDefault);
    match resp.answer {
        Answer::Choice(c) => assert_eq!(c.value, "plan"),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn from_typesafe_score_uses_pack_levels() {
    use std::collections::HashMap;
    let ans = typesafe::Answer::Score {
        score: 2.1,
        legend: HashMap::new(),
        probabilities: HashMap::from([
            ("0".into(), 0.05),
            ("1".into(), 0.1),
            ("2".into(), 0.85),
        ]),
        confidence: 0.8,
    };
    let levels = vec![
        "mechanical".into(),
        "contained".into(),
        "multi-file".into(),
        "high-consequence".into(),
    ];
    match from_typesafe_answer(&ans, &levels) {
        Answer::Score(s) => {
            assert_eq!(s.index, 2);
            assert_eq!(s.level, "multi-file");
        }
        other => panic!("unexpected {other:?}"),
    }
}
