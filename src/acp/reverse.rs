//! Reverse-RPC: agent → client (fs / terminal / permission).
//!
//! Policies:
//! - Deny: cancel permissions; deny fs/terminal
//! - Allow: allow permissions; fs/read under cwd; deny write/terminal
//! - AllowMutating: Allow + fs/write under cwd; still deny terminal

use std::path::{Path, PathBuf};

use serde_json::json;
use tracing::{info, warn};

use super::protocol::{JsonRpcError, JsonRpcRequest, JsonRpcResponse};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AllowPolicy {
    /// Deny everything that needs a decision (safe default).
    #[default]
    Deny,
    /// Allow permission requests + fs read under cwd.
    Allow,
    /// Allow permissions + fs read/write under cwd.
    AllowMutating,
}

impl AllowPolicy {
    pub fn allows_fs_read(self) -> bool {
        matches!(self, Self::Allow | Self::AllowMutating)
    }

    pub fn allows_fs_write(self) -> bool {
        matches!(self, Self::AllowMutating)
    }

    pub fn allows_permission(self) -> bool {
        matches!(self, Self::Allow | Self::AllowMutating)
    }
}

fn workspace_root() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Resolve `path` and ensure it stays under `root` (after canonicalize).
pub fn resolve_under_root(root: &Path, path: &str) -> Result<PathBuf, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("canonicalize cwd: {e}"))?;
    let candidate = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        root.join(path)
    };
    // If file doesn't exist yet (writes), canonicalize parent.
    let canon = if candidate.exists() {
        candidate
            .canonicalize()
            .map_err(|e| format!("canonicalize path: {e}"))?
    } else {
        let parent = candidate
            .parent()
            .ok_or_else(|| "path has no parent".to_string())?;
        let file = candidate
            .file_name()
            .ok_or_else(|| "path has no file name".to_string())?;
        let parent = if parent.exists() {
            parent
                .canonicalize()
                .map_err(|e| format!("canonicalize parent: {e}"))?
        } else {
            return Err("parent directory does not exist".into());
        };
        parent.join(file)
    };
    if !canon.starts_with(&root) {
        return Err(format!(
            "path escapes workspace root: {}",
            canon.display()
        ));
    }
    Ok(canon)
}

fn param_path(params: &Option<serde_json::Value>) -> Option<String> {
    params
        .as_ref()
        .and_then(|p| {
            p.get("path")
                .or_else(|| p.get("filePath"))
                .or_else(|| p.get("file_path"))
        })
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

fn handle_fs_read(req: &JsonRpcRequest, policy: AllowPolicy) -> JsonRpcResponse {
    if !policy.allows_fs_read() {
        return error_resp(req, -32000, "fs read denied by policy");
    }
    let Some(path) = param_path(&req.params) else {
        return error_resp(req, -32602, "missing path");
    };
    let root = workspace_root();
    match resolve_under_root(&root, &path) {
        Ok(p) => match std::fs::read_to_string(&p) {
            Ok(text) => ok_resp(req, json!({ "content": text })),
            Err(e) => error_resp(req, -32000, &format!("read failed: {e}")),
        },
        Err(e) => error_resp(req, -32000, &e),
    }
}

fn handle_fs_write(req: &JsonRpcRequest, policy: AllowPolicy) -> JsonRpcResponse {
    if !policy.allows_fs_write() {
        return error_resp(req, -32000, "fs write denied by policy");
    }
    let Some(path) = param_path(&req.params) else {
        return error_resp(req, -32602, "missing path");
    };
    let content = req
        .params
        .as_ref()
        .and_then(|p| p.get("content").or_else(|| p.get("text")))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let root = workspace_root();
    match resolve_under_root(&root, &path) {
        Ok(p) => match std::fs::write(&p, content) {
            Ok(()) => ok_resp(req, json!({ "ok": true })),
            Err(e) => error_resp(req, -32000, &format!("write failed: {e}")),
        },
        Err(e) => error_resp(req, -32000, &e),
    }
}

fn ok_resp(req: &JsonRpcRequest, result: serde_json::Value) -> JsonRpcResponse {
    JsonRpcResponse {
        jsonrpc: "2.0".into(),
        id: req.id.clone(),
        result: Some(result),
        error: None,
    }
}

fn error_resp(req: &JsonRpcRequest, code: i64, message: &str) -> JsonRpcResponse {
    JsonRpcResponse {
        jsonrpc: "2.0".into(),
        id: req.id.clone(),
        result: None,
        error: Some(JsonRpcError {
            code,
            message: message.into(),
            data: None,
        }),
    }
}

/// Handle an inbound reverse-RPC request from the agent.
pub fn handle_reverse_rpc(req: &JsonRpcRequest, policy: AllowPolicy) -> JsonRpcResponse {
    let method = req.method.as_str();
    info!(method, id = %req.id, "acp reverse-rpc");

    match method {
        "session/request_permission" | "session/requestPermission" => {
            if policy.allows_permission() {
                info!("permission: allow");
                ok_resp(
                    req,
                    json!({ "outcome": { "outcome": "selected", "optionId": "allow" } }),
                )
            } else {
                warn!("permission: deny");
                ok_resp(req, json!({ "outcome": { "outcome": "cancelled" } }))
            }
        }
        "fs/read_text_file" | "fs/readTextFile" => handle_fs_read(req, policy),
        "fs/write_text_file" | "fs/writeTextFile" => handle_fs_write(req, policy),
        m if m.starts_with("fs/") => {
            warn!(method = m, "fs reverse-rpc: deny");
            error_resp(req, -32000, &format!("fs reverse-rpc not implemented: {m}"))
        }
        m if m.starts_with("terminal/") => {
            warn!(method = m, "terminal reverse-rpc: deny");
            error_resp(
                req,
                -32000,
                &format!("terminal reverse-rpc not implemented: {m}"),
            )
        }
        other => {
            warn!(method = other, "unknown reverse-rpc: deny");
            error_resp(req, -32601, &format!("method not found: {other}"))
        }
    }
}

pub fn response_line(resp: &JsonRpcResponse) -> Result<String, serde_json::Error> {
    serde_json::to_string(resp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::protocol::JsonRpcRequest;
    use std::sync::Mutex;
    use tempfile::tempdir;

    /// `set_current_dir` is process-global; serialize tests that touch cwd.
    static CWD_LOCK: Mutex<()> = Mutex::new(());

    fn with_temp_cwd<F: FnOnce()>(f: F) {
        let _guard = CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev = std::env::current_dir().ok();
        f();
        if let Some(p) = prev {
            let _ = std::env::set_current_dir(p);
        }
    }

    #[test]
    fn deny_permission_by_default() {
        let req = JsonRpcRequest::new(1, "session/request_permission", Some(json!({})));
        let resp = handle_reverse_rpc(&req, AllowPolicy::Deny);
        let outcome = resp.result.as_ref().unwrap()["outcome"]["outcome"]
            .as_str()
            .unwrap();
        assert_eq!(outcome, "cancelled");
    }

    #[test]
    fn allow_permission_when_policy_allow() {
        let req = JsonRpcRequest::new(1, "session/request_permission", Some(json!({})));
        let resp = handle_reverse_rpc(&req, AllowPolicy::Allow);
        let outcome = resp.result.as_ref().unwrap()["outcome"]["outcome"]
            .as_str()
            .unwrap();
        assert_eq!(outcome, "selected");
    }

    #[test]
    fn read_under_cwd_when_allow() {
        with_temp_cwd(|| {
            let dir = tempdir().unwrap();
            let file = dir.path().join("note.txt");
            std::fs::write(&file, "hello").unwrap();
            std::env::set_current_dir(dir.path()).unwrap();
            let req = JsonRpcRequest::new(
                2,
                "fs/read_text_file",
                Some(json!({ "path": "note.txt" })),
            );
            let resp = handle_reverse_rpc(&req, AllowPolicy::Allow);
            assert!(resp.error.is_none(), "{resp:?}");
            assert_eq!(resp.result.unwrap()["content"], "hello");
        });
    }

    #[test]
    fn write_denied_on_allow() {
        with_temp_cwd(|| {
            let dir = tempdir().unwrap();
            std::env::set_current_dir(dir.path()).unwrap();
            let req = JsonRpcRequest::new(
                3,
                "fs/write_text_file",
                Some(json!({ "path": "x.txt", "content": "nope" })),
            );
            let resp = handle_reverse_rpc(&req, AllowPolicy::Allow);
            assert!(resp.error.is_some());
        });
    }

    #[test]
    fn write_allowed_on_mutating() {
        with_temp_cwd(|| {
            let dir = tempdir().unwrap();
            std::env::set_current_dir(dir.path()).unwrap();
            let req = JsonRpcRequest::new(
                4,
                "fs/write_text_file",
                Some(json!({ "path": "x.txt", "content": "yes" })),
            );
            let resp = handle_reverse_rpc(&req, AllowPolicy::AllowMutating);
            assert!(resp.error.is_none(), "{resp:?}");
            assert_eq!(
                std::fs::read_to_string(dir.path().join("x.txt")).unwrap(),
                "yes"
            );
        });
    }

    #[test]
    fn path_escape_denied() {
        with_temp_cwd(|| {
            let dir = tempdir().unwrap();
            std::env::set_current_dir(dir.path()).unwrap();
            let req = JsonRpcRequest::new(
                5,
                "fs/read_text_file",
                Some(json!({ "path": "../outside.txt" })),
            );
            let resp = handle_reverse_rpc(&req, AllowPolicy::Allow);
            assert!(resp.error.is_some());
        });
    }
}
