//! Session save / resume / rewind / compact stubs.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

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
