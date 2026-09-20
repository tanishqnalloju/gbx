//! typesafe CLI → HTTP fallback. Never print secrets.

use anyhow::Result;
use std::path::PathBuf;
use std::process::Stdio;
use thiserror::Error;
use tokio::process::Command;

use super::types::{Answer, AskRequest, AskResponse, ChoiceAnswer, NoulAnswer, ScoreAnswer};
use crate::config::JevThresholds;

const HTTP_ENDPOINT: &str = "https://api.typesafe.ai/v1/systemone";

#[derive(Debug, Error)]
pub enum JevError {
    #[error("typesafe CLI failed: {0}")]
    Cli(String),
    #[error("typesafe HTTP failed: {0}")]
    Http(String),
    #[error("TYPESAFE_API_KEY missing and typesafe CLI unavailable")]
    Unavailable,
    #[error("parse error: {0}")]
    Parse(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JevSource {
    Cli,
    Http,
    Mock,
    ConservativeDefault,
}

#[derive(Debug, Clone)]
pub struct JevClient {
    pub thresholds: JevThresholds,
    /// When true, never call network/CLI — used by unit tests.
    pub mock: Option<fn(&AskRequest) -> Answer>,
    warned_missing_key: bool,
}

impl JevClient {
    pub fn new(thresholds: JevThresholds) -> Self {
        Self {
            thresholds,
            mock: None,
            warned_missing_key: false,
        }
    }

    pub fn with_mock(thresholds: JevThresholds, mock: fn(&AskRequest) -> Answer) -> Self {
        Self {
            thresholds,
            mock: Some(mock),
            warned_missing_key: false,
        }
    }

    pub fn has_api_key() -> bool {
        std::env::var_os("TYPESAFE_API_KEY").is_some()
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

        if let Some(cli) = Self::typesafe_cli_path() {
            match self.ask_cli(&cli, req).await {
                Ok(resp) => return Ok((resp, JevSource::Cli)),
                Err(e) => tracing::warn!("typesafe CLI failed, trying HTTP: {e}"),
            }
        }

        if Self::has_api_key() {
            match self.ask_http(req).await {
                Ok(resp) => return Ok((resp, JevSource::Http)),
                Err(e) => tracing::warn!("typesafe HTTP failed: {e}"),
            }
        } else {
            self.warn_missing_once();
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

    async fn ask_http(&self, req: &AskRequest) -> Result<AskResponse, JevError> {
        let key = std::env::var("TYPESAFE_API_KEY")
            .map_err(|_| JevError::Unavailable)?;
        let client = reqwest::Client::new();
        let resp = client
            .post(HTTP_ENDPOINT)
            .bearer_auth(&key)
            .json(req)
            .send()
            .await
            .map_err(|e| JevError::Http(e.to_string()))?;
        // Drop key from scope; never log it.
        drop(key);
        if !resp.status().is_success() {
            return Err(JevError::Http(format!("status {}", resp.status())));
        }
        let body = resp
            .bytes()
            .await
            .map_err(|e| JevError::Http(e.to_string()))?;
        parse_answer_bytes(&req.question_id, &body)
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
