//! Minimal ACP JSON-RPC types (hand-rolled; official crates need rustc 1.88+).

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROTOCOL_VERSION: u32 = 1;

/// JSON-RPC 2.0 request (client → agent).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: Value,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl JsonRpcRequest {
    pub fn new(id: impl Into<Value>, method: impl Into<String>, params: Option<Value>) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            id: id.into(),
            method: method.into(),
            params,
        }
    }
}

/// JSON-RPC 2.0 response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

/// JSON-RPC 2.0 notification (no id).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcNotification {
    pub jsonrpc: String,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcError {
    pub code: i64,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// Any inbound line from the agent.
#[derive(Debug, Clone)]
pub enum InboundMessage {
    Response(JsonRpcResponse),
    Notification(JsonRpcNotification),
    Request(JsonRpcRequest),
}

/// Parse a single newline-delimited JSON-RPC message.
pub fn parse_message(line: &str) -> Result<InboundMessage, String> {
    let line = line.trim();
    if line.is_empty() {
        return Err("empty line".into());
    }
    let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    let obj = v
        .as_object()
        .ok_or_else(|| "JSON-RPC message must be an object".to_string())?;
    if obj.get("jsonrpc").and_then(|j| j.as_str()) != Some("2.0") {
        return Err("missing or invalid jsonrpc version".into());
    }
    let has_id = obj.contains_key("id");
    let has_method = obj.contains_key("method");
    let has_result_or_error = obj.contains_key("result") || obj.contains_key("error");

    if has_method && has_id && !has_result_or_error {
        let req: JsonRpcRequest =
            serde_json::from_value(v).map_err(|e| e.to_string())?;
        Ok(InboundMessage::Request(req))
    } else if has_method && !has_id {
        let n: JsonRpcNotification =
            serde_json::from_value(v).map_err(|e| e.to_string())?;
        Ok(InboundMessage::Notification(n))
    } else if has_id && has_result_or_error {
        let r: JsonRpcResponse =
            serde_json::from_value(v).map_err(|e| e.to_string())?;
        Ok(InboundMessage::Response(r))
    } else {
        Err("unrecognized JSON-RPC message shape".into())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeParams {
    pub protocol_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_info: Option<ClientInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_capabilities: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientInfo {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InitializeResult {
    #[serde(default)]
    pub protocol_version: u32,
    #[serde(default)]
    pub agent_capabilities: Value,
    #[serde(default)]
    pub agent_info: Value,
    #[serde(default)]
    pub auth_methods: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionNewParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp_servers: Option<Vec<Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SessionNewResult {
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub modes: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPromptParams {
    pub session_id: String,
    pub prompt: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCancelParams {
    pub session_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_response() {
        let line = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}"#;
        match parse_message(line).unwrap() {
            InboundMessage::Response(r) => {
                assert_eq!(r.id, Value::from(1));
                assert!(r.result.is_some());
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn parse_notification() {
        let line = r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1"}}"#;
        match parse_message(line).unwrap() {
            InboundMessage::Notification(n) => {
                assert_eq!(n.method, "session/update");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn parse_request() {
        let line = r#"{"jsonrpc":"2.0","id":2,"method":"fs/read_text_file","params":{"path":"/tmp/x"}}"#;
        match parse_message(line).unwrap() {
            InboundMessage::Request(r) => {
                assert_eq!(r.method, "fs/read_text_file");
                assert_eq!(r.id, Value::from(2));
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn reject_empty() {
        assert!(parse_message("").is_err());
        assert!(parse_message("   ").is_err());
    }

    #[test]
    fn serialize_request_newline_safe() {
        let req = JsonRpcRequest::new(1, "initialize", Some(serde_json::json!({
            "protocolVersion": 1
        })));
        let s = serde_json::to_string(&req).unwrap();
        assert!(!s.contains('\n'));
        assert!(s.contains("\"jsonrpc\":\"2.0\""));
    }
}
