//! Session metadata stubs + in-memory LLM-managed memory/context (JSON trailer).
//!
//! Memory/context are **not** persisted to `.gbx/sessions/` — trailer-only, held on
//! the in-memory session used by harness / TUI / headless / ACP prompt paths.

mod trailer;

pub use trailer::{extract_trailer, ExtractedTrailer, TrailerUpdate};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

use crate::model::ChatMessage;

/// In-memory session blobs updated from assistant JSON trailers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionMemory {
    #[serde(default)]
    pub memory: String,
    #[serde(default)]
    pub context: String,
}

impl SessionMemory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace policy: present non-empty replaces; empty string clears; omitted leaves prior.
    pub fn merge(&mut self, update: &TrailerUpdate) {
        if let Some(m) = &update.memory {
            self.memory = m.clone();
        }
        if let Some(c) = &update.context {
            self.context = c.clone();
        }
    }

    /// Parse trailer from assistant reply, merge into self, return user-visible prose.
    pub fn apply_assistant_reply(&mut self, raw: &str) -> String {
        let extracted = extract_trailer(raw);
        self.merge(&extracted.update);
        extracted.prose
    }

    pub fn is_empty(&self) -> bool {
        self.memory.is_empty() && self.context.is_empty()
    }
}

/// System instruction: the model manages memory/context itself via JSON trailers.
pub const MEMORY_CONTEXT_INSTRUCTION: &str = "\
You manage your own memory and context for this session. \
At the end of each reply you may append a single JSON object trailer with optional \
string fields `memory` and/or `context` (quoted or unquoted keys). \
Omit a key to leave that field unchanged; use an empty string to clear it. \
The trailer is stripped from user-visible output — put all user-facing prose before it. \
Do not build a heavy hand-rolled context pack; keep memory and context concise.";

/// Build the memory/context block appended to system (or prepended) instructions.
pub fn memory_context_system_block(state: &SessionMemory) -> String {
    format!(
        "{MEMORY_CONTEXT_INSTRUCTION}\n\nCurrent memory:\n{}\n\nCurrent context:\n{}\n",
        if state.memory.is_empty() {
            "(empty)"
        } else {
            state.memory.as_str()
        },
        if state.context.is_empty() {
            "(empty)"
        } else {
            state.context.as_str()
        }
    )
}

/// Enrich a base system prompt with LLM-managed memory/context instructions + blobs.
pub fn enrich_system_prompt(base: &str, state: &SessionMemory) -> String {
    let block = memory_context_system_block(state);
    if base.trim().is_empty() {
        block
    } else {
        format!("{}\n\n{block}", base.trim_end())
    }
}

/// Prepend memory/context instructions to a user/ACP prompt text (when no system role).
pub fn prepend_memory_context_to_prompt(user_text: &str, state: &SessionMemory) -> String {
    format!(
        "[gbx session memory/context]\n{}\n[/gbx session memory/context]\n\n{}",
        memory_context_system_block(state).trim_end(),
        user_text
    )
}

/// Shared prompt construction for ModelClient: system (enriched) + user.
pub fn build_chat_messages(
    system_base: &str,
    user_prompt: &str,
    state: &SessionMemory,
) -> Vec<ChatMessage> {
    vec![
        ChatMessage::system(enrich_system_prompt(system_base, state)),
        ChatMessage::user(user_prompt),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMeta {
    pub id: String,
    pub mode: Option<String>,
    pub harness: Option<String>,
    pub created_at: String,
}

impl SessionMeta {
    pub fn new(mode: Option<String>, harness: Option<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            mode,
            harness,
            created_at: chrono_stub(),
        }
    }
}

fn chrono_stub() -> String {
    // Avoid chrono dep in phase-1; ISO-ish placeholder from process time.
    format!("{:?}", std::time::SystemTime::now())
}

pub fn session_dir(id: &str) -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".gbx")
        .join("sessions")
        .join(id)
}

pub fn save_stub(meta: &SessionMeta) -> Result<PathBuf> {
    let dir = session_dir(&meta.id);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("meta.json");
    std::fs::write(&path, serde_json::to_string_pretty(meta)?)?;
    Ok(path)
}

pub fn resume_stub(id: &str) -> Result<SessionMeta> {
    let path = session_dir(id).join("meta.json");
    let text = std::fs::read_to_string(&path)?;
    Ok(serde_json::from_str(&text)?)
}

pub fn rewind_stub(_id: &str, _steps: usize) -> Result<()> {
    tracing::warn!("session rewind: stub");
    Ok(())
}

pub fn compact_stub(_id: &str) -> Result<()> {
    tracing::warn!("session compact: stub");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_replace_and_clear() {
        let mut s = SessionMemory {
            memory: "old-m".into(),
            context: "old-c".into(),
        };
        s.merge(&TrailerUpdate {
            memory: Some("new-m".into()),
            context: None,
        });
        assert_eq!(s.memory, "new-m");
        assert_eq!(s.context, "old-c");

        s.merge(&TrailerUpdate {
            memory: None,
            context: Some(String::new()),
        });
        assert_eq!(s.memory, "new-m");
        assert_eq!(s.context, "");
    }

    #[test]
    fn apply_reply_strips_and_merges() {
        let mut s = SessionMemory::default();
        let prose = s.apply_assistant_reply(
            "Done.\n{\"memory\":\"remember auth\",\"context\":\"file: src/auth.rs\"}",
        );
        assert_eq!(prose, "Done.");
        assert_eq!(s.memory, "remember auth");
        assert_eq!(s.context, "file: src/auth.rs");
    }

    #[test]
    fn next_prompt_includes_memory_context_instruction() {
        let mut s = SessionMemory::default();
        let _ = s.apply_assistant_reply("Hi\n{\"memory\":\"m-blob\",\"context\":\"c-blob\"}");
        let msgs = build_chat_messages("You are gbx harness `review`.", "next question", &s);
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].role, "system");
        assert!(msgs[0].content.contains("manage your own memory and context"));
        assert!(msgs[0].content.contains("m-blob"));
        assert!(msgs[0].content.contains("c-blob"));
        assert!(msgs[0].content.contains("You are gbx harness `review`."));
        assert_eq!(msgs[1].content, "next question");
        // Trailer must not leak into the next user message.
        assert!(!msgs[1].content.contains("{\"memory\""));
    }

    #[test]
    fn enrich_empty_base() {
        let s = SessionMemory {
            memory: "x".into(),
            context: String::new(),
        };
        let t = enrich_system_prompt("", &s);
        assert!(t.contains("Current memory:\nx"));
        assert!(t.contains("Current context:\n(empty)"));
    }

    #[test]
    fn prepend_for_acp() {
        let s = SessionMemory {
            memory: "m".into(),
            context: "c".into(),
        };
        let p = prepend_memory_context_to_prompt("do the thing", &s);
        assert!(p.contains("[gbx session memory/context]"));
        assert!(p.contains("do the thing"));
        assert!(p.contains("Current memory:\nm"));
    }
}
