//! Stdio JSON-RPC 2.0 newline-delimited ACP client.

use anyhow::{anyhow, Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot};
use tracing::{debug, info, warn};

use super::protocol::{
    parse_message, ClientInfo, InboundMessage, InitializeParams, InitializeResult, JsonRpcRequest,
    JsonRpcResponse, SessionCancelParams, SessionNewParams, SessionNewResult, SessionPromptParams,
    PROTOCOL_VERSION,
};
use super::reverse::{handle_reverse_rpc, AllowPolicy};

/// How to launch an ACP agent subprocess.
#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub program: String,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
    pub cwd: Option<String>,
}

struct PendingReq {
    id: u64,
    method: String,
    params: Option<Value>,
    reply: oneshot::Sender<Result<JsonRpcResponse>>,
}

/// Connected ACP session over agent stdio.
pub struct AcpSession {
    child: Child,
    next_id: AtomicU64,
    req_tx: mpsc::UnboundedSender<PendingReq>,
    pub notify_rx: mpsc::UnboundedReceiver<super::protocol::JsonRpcNotification>,
    allow_policy: AllowPolicy,
    _tasks: Vec<tokio::task::JoinHandle<()>>,
}

async fn read_loop(stdout: ChildStdout, tx: mpsc::UnboundedSender<InboundMessage>) {
    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        match parse_message(&line) {
            Ok(msg) => {
                if tx.send(msg).is_err() {
                    break;
                }
            }
            Err(e) => warn!(error = %e, line = %line, "bad ACP line"),
        }
    }
}

impl AcpSession {
    pub async fn spawn(spec: LaunchSpec, allow_policy: AllowPolicy) -> Result<Self> {
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        if let Some(cwd) = &spec.cwd {
            cmd.current_dir(cwd);
        }

        info!(program = %spec.program, args = ?spec.args, "spawning ACP agent");
        let mut child = cmd
            .spawn()
            .with_context(|| format!("spawn `{}`", spec.program))?;

        let mut stdin = child.stdin.take().context("stdin")?;
        let stdout = child.stdout.take().context("stdout")?;
        let stderr = child.stderr.take().context("stderr")?;

        let stderr_task = tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                debug!(target: "acp_agent_stderr", "{line}");
            }
        });

        let (inbound_tx, mut inbound_rx) = mpsc::unbounded_channel::<InboundMessage>();
        let reader_task = tokio::spawn(async move {
            read_loop(stdout, inbound_tx).await;
        });

        let (req_tx, mut req_rx) = mpsc::unbounded_channel::<PendingReq>();
        let (notify_tx, notify_rx) =
            mpsc::unbounded_channel::<super::protocol::JsonRpcNotification>();
        let allow = allow_policy;

        let mux_task = tokio::spawn(async move {
            let mut pending: HashMap<u64, oneshot::Sender<Result<JsonRpcResponse>>> =
                HashMap::new();
            loop {
                tokio::select! {
                    biased;
                    Some(pending_req) = req_rx.recv() => {
                        let msg = JsonRpcRequest::new(
                            pending_req.id,
                            pending_req.method,
                            pending_req.params,
                        );
                        match serde_json::to_string(&msg) {
                            Ok(line) => {
                                if stdin.write_all(line.as_bytes()).await.is_err()
                                    || stdin.write_all(b"\n").await.is_err()
                                    || stdin.flush().await.is_err()
                                {
                                    let _ = pending_req.reply.send(Err(anyhow!("stdin closed")));
                                    break;
                                }
                                pending.insert(pending_req.id, pending_req.reply);
                            }
                            Err(e) => {
                                let _ = pending_req.reply.send(Err(e.into()));
                            }
                        }
                    }
                    Some(msg) = inbound_rx.recv() => {
                        match msg {
                            InboundMessage::Response(r) => {
                                let id_num = r.id.as_u64()
                                    .or_else(|| r.id.as_i64().map(|i| i as u64))
                                    .or_else(|| r.id.as_str().and_then(|s| s.parse().ok()));
                                if let Some(id) = id_num {
                                    if let Some(tx) = pending.remove(&id) {
                                        let _ = tx.send(Ok(r));
                                    }
                                }
                            }
                            InboundMessage::Notification(n) => {
                                let _ = notify_tx.send(n);
                            }
                            InboundMessage::Request(req) => {
                                let resp = handle_reverse_rpc(&req, allow);
                                if let Ok(line) = serde_json::to_string(&resp) {
                                    let _ = stdin.write_all(line.as_bytes()).await;
                                    let _ = stdin.write_all(b"\n").await;
                                    let _ = stdin.flush().await;
                                }
                            }
                        }
                    }
                    else => break,
                }
            }
        });

        Ok(Self {
            child,
            next_id: AtomicU64::new(1),
            req_tx,
            notify_rx,
            allow_policy,
            _tasks: vec![stderr_task, reader_task, mux_task],
        })
    }

    fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::SeqCst)
    }

    async fn call(&self, method: &str, params: Option<Value>) -> Result<Value> {
        let id = self.next_id();
        let (tx, rx) = oneshot::channel();
        self.req_tx
            .send(PendingReq {
                id,
                method: method.into(),
                params,
                reply: tx,
            })
            .map_err(|_| anyhow!("ACP session closed"))?;
        let resp = rx.await.map_err(|_| anyhow!("ACP response dropped"))??;
        if let Some(err) = resp.error {
            return Err(anyhow!("ACP error {}: {}", err.code, err.message));
        }
        Ok(resp.result.unwrap_or(Value::Null))
    }

    pub async fn initialize(&self) -> Result<InitializeResult> {
        let params = InitializeParams {
            protocol_version: PROTOCOL_VERSION,
            client_info: Some(ClientInfo {
                name: "gbx".into(),
                version: Some(env!("CARGO_PKG_VERSION").into()),
            }),
            client_capabilities: Some(json!({
                "fs": { "readTextFile": false, "writeTextFile": false },
                "terminal": false
            })),
        };
        let result = self
            .call("initialize", Some(serde_json::to_value(params)?))
            .await?;
        Ok(serde_json::from_value(result).unwrap_or_default())
    }

    pub async fn authenticate(&self, method_id: &str) -> Result<Value> {
        self.call("authenticate", Some(json!({ "methodId": method_id })))
            .await
    }

    pub async fn session_new(&self, cwd: Option<&str>) -> Result<SessionNewResult> {
        let params = SessionNewParams {
            cwd: cwd.map(|s| s.to_string()),
            mcp_servers: Some(vec![]),
        };
        let result = self
            .call("session/new", Some(serde_json::to_value(params)?))
            .await?;
        Ok(serde_json::from_value(result).unwrap_or_default())
    }

    pub async fn session_load(&self, session_id: &str) -> Result<Value> {
        self.call("session/load", Some(json!({ "sessionId": session_id })))
            .await
    }

    pub async fn session_prompt(&self, session_id: &str, text: &str) -> Result<Value> {
        let params = SessionPromptParams {
            session_id: session_id.into(),
            prompt: json!([{ "type": "text", "text": text }]),
        };
        self.call("session/prompt", Some(serde_json::to_value(params)?))
            .await
    }

    pub async fn session_cancel(&self, session_id: &str) -> Result<Value> {
        let params = SessionCancelParams {
            session_id: session_id.into(),
        };
        match self
            .call("session/cancel", Some(serde_json::to_value(params)?))
            .await
        {
            Ok(v) => Ok(v),
            Err(e) => {
                warn!(error = %e, "session/cancel failed (may be notification-only)");
                Ok(Value::Null)
            }
        }
    }

    pub fn allow_policy(&self) -> AllowPolicy {
        self.allow_policy
    }

    pub async fn shutdown(mut self) -> Result<()> {
        let _ = self.child.kill().await;
        Ok(())
    }
}
