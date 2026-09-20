//! Reverse-RPC stubs: agent → client (fs / terminal / permission).
//!
//! Default policy: log + deny for mutating/terminal ops; simple allow for
//! read-only permission checks when `AllowPolicy::Allow` is set.

use serde_json::json;
use tracing::{info, warn};

use super::protocol::{JsonRpcRequest, JsonRpcResponse};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AllowPolicy {
    /// Deny everything that needs a decision (safe default).
    #[default]
    Deny,
    /// Allow permission requests; still deny fs write / terminal create.
    Allow,
}

/// Handle an inbound reverse-RPC request from the agent.
pub fn handle_reverse_rpc(req: &JsonRpcRequest, policy: AllowPolicy) -> JsonRpcResponse {
    let method = req.method.as_str();
    info!(method, id = %req.id, "acp reverse-rpc");

    let (result, error) = match method {
        "session/request_permission" | "session/requestPermission" => {
            match policy {
                AllowPolicy::Allow => {
                    info!("permission: allow (policy=Allow)");
                    (Some(json!({ "outcome": { "outcome": "selected", "optionId": "allow" } })), None)
                }
                AllowPolicy::Deny => {
                    warn!("permission: deny (policy=Deny)");
                    (Some(json!({ "outcome": { "outcome": "cancelled" } })), None)
                }
            }
        }
        m if m.starts_with("fs/") => {
            warn!(method = m, "fs reverse-rpc stub: deny");
            (
                None,
                Some(json!({
                    "code": -32000,
                    "message": format!("fs reverse-rpc not implemented: {m}"),
                })),
            )
        }
        m if m.starts_with("terminal/") => {
            warn!(method = m, "terminal reverse-rpc stub: deny");
            (
                None,
                Some(json!({
                    "code": -32000,
                    "message": format!("terminal reverse-rpc not implemented: {m}"),
                })),
            )
        }
        other => {
            warn!(method = other, "unknown reverse-rpc: deny");
            (
                None,
                Some(json!({
                    "code": -32601,
                    "message": format!("method not found: {other}"),
                })),
            )
        }
    };

    if let Some(err_val) = error {
        JsonRpcResponse {
            jsonrpc: "2.0".into(),
            id: req.id.clone(),
            result: None,
            error: Some(super::protocol::JsonRpcError {
                code: err_val.get("code").and_then(|c| c.as_i64()).unwrap_or(-32000),
                message: err_val
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("error")
                    .to_string(),
                data: None,
            }),
        }
    } else {
        JsonRpcResponse {
            jsonrpc: "2.0".into(),
            id: req.id.clone(),
            result,
            error: None,
        }
    }
}

/// Convenience: build a JSON response Value for writing to stdin of the agent.
pub fn response_line(resp: &JsonRpcResponse) -> Result<String, serde_json::Error> {
    serde_json::to_string(resp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::protocol::JsonRpcRequest;

    #[test]
    fn deny_permission_by_default() {
        let req = JsonRpcRequest::new(1, "session/request_permission", Some(json!({})));
        let resp = handle_reverse_rpc(&req, AllowPolicy::Deny);
        assert!(resp.result.is_some());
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
    fn deny_fs() {
        let req = JsonRpcRequest::new(2, "fs/read_text_file", Some(json!({"path":"/x"})));
        let resp = handle_reverse_rpc(&req, AllowPolicy::Allow);
        assert!(resp.error.is_some());
    }
}
