//! Jev client: typesafe-rust-sdk (System One) when TYPESAFE_API_KEY is set;
//! optional `typesafe` CLI; conservative plan+ask defaults otherwise.
//!
//! Jev NEVER generates text/patches/tool args — only noul / choice / score.
//! Never print TYPESAFE_* secrets. Thresholds live in gbx config.

use anyhow::Result;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use thiserror::Error;
use tokio::process::Command;

use super::packs;
use super::types::{
    Answer, AskRequest, AskResponse, ChoiceAnswer, NoulAnswer, Question, QuestionKind, ScoreAnswer,
    StateDocument,
};
use crate::config::JevThresholds;

#[derive(Debug, Error)]
pub enum JevError {
    #[error("typesafe CLI failed: {0}")]
    Cli(String),
    #[error("typesafe SDK failed: {0}")]
    Sdk(String),
    #[error("TYPESAFE_API_KEY missing and typesafe CLI unavailable")]
    Unavailable,
    #[error("parse error: {0}")]
    Parse(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JevSource {
    Cli,
    /// Live System One via `typesafe` Rust SDK.
    Sdk,
    Mock,
    ConservativeDefault,
}

#[derive(Debug, Clone)]
pub struct JevClient {
    pub thresholds: JevThresholds,
    pub packs_dir: PathBuf,
    /// When set, never call network/CLI — used by unit tests.
    pub mock: Option<fn(&AskRequest) -> Answer>,
    /// Optional injected SDK client (tests / custom base_url).
    sdk: Option<typesafe::Client>,
    warned_missing_key: bool,
}

impl JevClient {
    pub fn new(thresholds: JevThresholds) -> Self {
        Self::with_packs(thresholds, PathBuf::from("packs/jev"))
    }

    pub fn with_packs(thresholds: JevThresholds, packs_dir: PathBuf) -> Self {
        Self {
            thresholds,
            packs_dir,
            mock: None,
            sdk: None,
            warned_missing_key: false,
        }
    }

    pub fn with_mock(thresholds: JevThresholds, mock: fn(&AskRequest) -> Answer) -> Self {
        Self {
            thresholds,
            packs_dir: PathBuf::from("packs/jev"),
            mock: Some(mock),
            sdk: None,
            warned_missing_key: false,
        }
    }

    /// Inject a pre-built SDK client (e.g. wiremock base_url for unit tests).
    pub fn with_sdk_client(
        thresholds: JevThresholds,
        packs_dir: PathBuf,
        client: typesafe::Client,
    ) -> Self {
        Self {
            thresholds,
            packs_dir,
            mock: None,
            sdk: Some(client),
            warned_missing_key: false,
        }
    }

    pub fn has_api_key() -> bool {
        std::env::var_os("TYPESAFE_API_KEY")
            .map(|v| !v.is_empty())
            .unwrap_or(false)
    }

    pub fn typesafe_cli_path() -> Option<PathBuf> {
        which("typesafe")
    }

    /// Ask a question. On missing key / no CLI: return conservative defaults and warn once.
    pub async fn ask(&mut self, req: &AskRequest) -> Result<(AskResponse, JevSource), JevError> {
        if let Some(mock) = self.mock {
            let answer = mock(req);
            return Ok((
                AskResponse {
                    question_id: req.question_id.clone(),
                    answer,
                    source: "mock".into(),
                },
                JevSource::Mock,
            ));
        }

        // Live path: typesafe-rust-sdk when key present (or injected test client).
        if self.sdk.is_some() || Self::has_api_key() {
            match self.ask_sdk(req).await {
                Ok(resp) => return Ok((resp, JevSource::Sdk)),
                Err(e) => tracing::warn!("typesafe SDK failed, trying CLI/defaults: {e}"),
            }
        } else {
            self.warn_missing_once();
        }

        if let Some(cli) = Self::typesafe_cli_path() {
            match self.ask_cli(&cli, req).await {
                Ok(resp) => return Ok((resp, JevSource::Cli)),
                Err(e) => tracing::warn!("typesafe CLI failed: {e}"),
            }
        }

        Ok((
            AskResponse {
                question_id: req.question_id.clone(),
                answer: conservative_default(&req.question_id),
                source: "conservative_default".into(),
            },
            JevSource::ConservativeDefault,
        ))
    }

    fn warn_missing_once(&mut self) {
        if !self.warned_missing_key {
            tracing::warn!(
                "TYPESAFE_API_KEY not set and typesafe CLI not found; using conservative plan+ask defaults"
            );
            eprintln!(
                "warning: TYPESAFE_API_KEY missing / typesafe CLI unavailable — using conservative plan+ask defaults"
            );
            self.warned_missing_key = true;
        }
    }

    async fn ask_sdk(&self, req: &AskRequest) -> Result<AskResponse, JevError> {
        let client = match &self.sdk {
            Some(c) => c.clone(),
            None => typesafe::Client::from_env().map_err(|e| JevError::Sdk(e.to_string()))?,
        };

        let (ts_question, levels) = resolve_typesafe_question(&self.packs_dir, &req.pack, &req.question_id)?;
        let state = state_to_value(&req.state);

        // Optional audit trail under $TMPDIR (never secrets).
        let _ = write_tmpdir_json(
            "gbx-jev-sdk-req",
            &json!({
                "pack": req.pack,
                "question_id": req.question_id,
                "state": state,
            }),
        );

        let mut questions = std::collections::HashMap::new();
        questions.insert(req.question_id.clone(), ts_question);

        let resp = client
            .system_one(state, questions)
            .await
            .map_err(|e| JevError::Sdk(e.to_string()))?;

        let ts_answer = resp
            .get(&req.question_id)
            .ok_or_else(|| JevError::Parse(format!("no answer for {}", req.question_id)))?;

        let answer = from_typesafe_answer(ts_answer, &levels);
        Ok(AskResponse {
            question_id: req.question_id.clone(),
            answer,
            source: "sdk".into(),
        })
    }

    async fn ask_cli(&self, cli: &PathBuf, req: &AskRequest) -> Result<AskResponse, JevError> {
        let state_path = write_tmpdir_json("gbx-jev-state", &req.state)
            .map_err(|e| JevError::Cli(e.to_string()))?;
        let out = Command::new(cli)
            .arg("systemone")
            .arg("--pack")
            .arg(&req.pack)
            .arg("--question")
            .arg(&req.question_id)
            .arg("--state")
            .arg(&state_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| JevError::Cli(e.to_string()))?;
        let _ = std::fs::remove_file(&state_path);
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(JevError::Cli(err.trim().to_string()));
        }
        parse_answer_bytes(&req.question_id, &out.stdout)
    }

    /// Cheap dry-run used by `gbx jev doctor --probe`.
    pub async fn probe_noul(&mut self) -> Result<(AskResponse, JevSource), JevError> {
        self.ask(&AskRequest {
            pack: "router".into(),
            question_id: "needs_plan_first".into(),
            state: {
                let mut s = StateDocument::default();
                s.fields
                    .insert("probe".into(), Value::Bool(true));
                s.fields
                    .insert("prompt".into(), Value::String("doctor probe".into()));
                s
            },
        })
        .await
    }
}

fn resolve_typesafe_question(
    packs_dir: &Path,
    pack_name: &str,
    question_id: &str,
) -> Result<(typesafe::Question, Vec<String>), JevError> {
    let pack = packs::load_pack(packs_dir, pack_name).map_err(|e| JevError::Parse(e.to_string()))?;
    let q = pack
        .questions
        .iter()
        .find(|q| q.id == question_id)
        .ok_or_else(|| {
            JevError::Parse(format!(
                "question `{question_id}` not found in pack `{pack_name}`"
            ))
        })?;
    let levels = q.levels.clone();
    Ok((gbx_question_to_typesafe(q), levels))
}

fn gbx_question_to_typesafe(q: &Question) -> typesafe::Question {
    match q.kind {
        QuestionKind::Noul => typesafe::Noul::new(q.prompt.clone()).into(),
        QuestionKind::Choice => {
            let pairs: Vec<(String, String)> = q
                .options
                .iter()
                .map(|o| (o.clone(), String::new()))
                .collect();
            typesafe::Choice::new(q.prompt.clone(), pairs).into()
        }
        QuestionKind::Score => typesafe::Score::new(q.prompt.clone(), q.levels.clone()).into(),
    }
}

fn state_to_value(state: &StateDocument) -> Value {
    let mut map = Map::new();
    for (k, v) in &state.fields {
        map.insert(k.clone(), v.clone());
    }
    Value::Object(map)
}

/// Map System One answers into gbx's compact noul/choice/score shapes.
pub fn from_typesafe_answer(ans: &typesafe::Answer, levels: &[String]) -> Answer {
    match ans {
        typesafe::Answer::Noul { noul } => {
            let yes = *noul >= 0.5;
            let confidence = if yes { *noul } else { 1.0 - *noul };
            Answer::Noul(NoulAnswer { yes, confidence })
        }
        typesafe::Answer::Choice {
            choice,
            confidence,
            ..
        } => Answer::Choice(ChoiceAnswer {
            value: choice.clone(),
            confidence: *confidence,
        }),
        typesafe::Answer::Score {
            score,
            legend,
            probabilities,
            confidence,
        } => {
            let index = probabilities
                .iter()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .and_then(|(k, _)| k.parse::<usize>().ok())
                .unwrap_or_else(|| {
                    let rounded = score.round();
                    if rounded < 0.0 {
                        0
                    } else {
                        rounded as usize
                    }
                });
            let level = levels
                .get(index)
                .cloned()
                .or_else(|| legend.get(&index.to_string()).cloned())
                .unwrap_or_else(|| format!("level_{index}"));
            Answer::Score(ScoreAnswer {
                level,
                index,
                confidence: *confidence,
            })
        }
    }
}

fn parse_answer_bytes(question_id: &str, bytes: &[u8]) -> Result<AskResponse, JevError> {
    let answer: Answer =
        serde_json::from_slice(bytes).map_err(|e| JevError::Parse(e.to_string()))?;
    Ok(AskResponse {
        question_id: question_id.to_string(),
        answer,
        source: "remote".into(),
    })
}

fn write_tmpdir_json<T: serde::Serialize>(prefix: &str, value: &T) -> Result<PathBuf, std::io::Error> {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("{prefix}-{}.json", uuid::Uuid::new_v4()));
    let text = serde_json::to_string_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&path, text)?;
    Ok(path)
}

fn which(bin: &str) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("PATH") {
        for dir in std::env::split_paths(&p) {
            let candidate = dir.join(bin);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Conservative defaults when Jev is unavailable: prefer plan+ask, deny destructive.
pub fn conservative_default(question_id: &str) -> Answer {
    match question_id {
        "harness" => Answer::Choice(ChoiceAnswer {
            value: "plan".into(),
            confidence: 0.5,
        }),
        "complexity" => Answer::Score(ScoreAnswer {
            level: "contained".into(),
            index: 1,
            confidence: 0.5,
        }),
        "needs_plan_first" => Answer::Noul(NoulAnswer {
            yes: true,
            confidence: 0.9,
        }),
        "needs_human_gate" => Answer::Noul(NoulAnswer {
            yes: true,
            confidence: 0.9,
        }),
        "action" => Answer::Choice(ChoiceAnswer {
            value: "ask".into(),
            confidence: 0.5,
        }),
        "destructive" => Answer::Noul(NoulAnswer {
            yes: true,
            confidence: 0.9,
        }),
        "in_scope" => Answer::Noul(NoulAnswer {
            yes: false,
            confidence: 0.5,
        }),
        "goal_met" | "tests_actually_ran" | "diff_matches_plan" => Answer::Noul(NoulAnswer {
            yes: false,
            confidence: 0.5,
        }),
        "verdict" => Answer::Choice(ChoiceAnswer {
            value: "continue".into(),
            confidence: 0.5,
        }),
        _ => Answer::Choice(ChoiceAnswer {
            value: "ask".into(),
            confidence: 0.4,
        }),
    }
}

/// Apply gbx thresholds to a noul answer.
pub fn noul_decision(ans: &NoulAnswer, thresholds: &JevThresholds) -> Option<bool> {
    if ans.yes && ans.confidence >= thresholds.noul_allow {
        Some(true)
    } else if !ans.yes && ans.confidence >= thresholds.noul_deny {
        Some(false)
    } else {
        None // uncertain → treat as ask
    }
}

pub fn choice_accepted(ans: &ChoiceAnswer, thresholds: &JevThresholds) -> bool {
    ans.confidence >= thresholds.choice_confidence_min
}

#[cfg(test)]
mod convert_tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    #[test]
    fn noul_high_maps_yes_with_confidence() {
        let ans = typesafe::Answer::Noul { noul: 0.92 };
        match from_typesafe_answer(&ans, &[]) {
            Answer::Noul(NoulAnswer { yes, confidence }) => {
                assert!(yes);
                assert!((confidence - 0.92).abs() < 1e-9);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn noul_low_maps_no_with_confidence() {
        let ans = typesafe::Answer::Noul { noul: 0.1 };
        match from_typesafe_answer(&ans, &[]) {
            Answer::Noul(NoulAnswer { yes, confidence }) => {
                assert!(!yes);
                assert!((confidence - 0.9).abs() < 1e-9);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn choice_and_score_map() {
        let choice = typesafe::Answer::Choice {
            choice: "plan".into(),
            probabilities: HashMap::from([("plan".into(), 0.8), ("implement".into(), 0.2)]),
            confidence: 0.7,
        };
        match from_typesafe_answer(&choice, &[]) {
            Answer::Choice(c) => {
                assert_eq!(c.value, "plan");
                assert!((c.confidence - 0.7).abs() < 1e-9);
            }
            other => panic!("unexpected {other:?}"),
        }

        let levels = vec![
            "mechanical".into(),
            "contained".into(),
            "multi-file".into(),
        ];
        let score = typesafe::Answer::Score {
            score: 1.05,
            legend: HashMap::from([
                ("0".into(), "mechanical".into()),
                ("1".into(), "contained".into()),
                ("2".into(), "multi-file".into()),
            ]),
            probabilities: HashMap::from([
                ("0".into(), 0.0),
                ("1".into(), 0.95),
                ("2".into(), 0.05),
            ]),
            confidence: 0.9,
        };
        match from_typesafe_answer(&score, &levels) {
            Answer::Score(s) => {
                assert_eq!(s.index, 1);
                assert_eq!(s.level, "contained");
            }
            other => panic!("unexpected {other:?}"),
        }
        let _ = json!({});
    }
}
