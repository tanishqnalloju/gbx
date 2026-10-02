//! Headless output formatting (`--output-format`).
//!
//! - `text` (default): clean human-readable lines
//! - `json`: one JSON object for the final run result
//! - streaming-json: TODO (not implemented; document in README)

use serde_json::{json, Value};

use crate::cli::OutputFormat;
use crate::harness::{RunReport, StepOutcome, StepReport};

/// Serialize a step outcome for JSON output (stable shape for tests).
pub fn step_outcome_json(outcome: &StepOutcome) -> Value {
    match outcome {
        StepOutcome::Ok => json!({ "status": "ok" }),
        StepOutcome::Skipped { reason } => json!({ "status": "skipped", "reason": reason }),
        StepOutcome::Branched { to } => json!({ "status": "branched", "to": to }),
        StepOutcome::Stopped => json!({ "status": "stopped" }),
        StepOutcome::Failed { error } => json!({ "status": "failed", "error": error }),
    }
}

pub fn step_report_json(step: &StepReport) -> Value {
    json!({
        "name": step.name,
        "kind": step.kind,
        "outcome": step_outcome_json(&step.outcome),
        "detail": step.detail,
    })
}

/// Final-result JSON object for `--output-format json`.
pub fn run_report_json(report: &RunReport) -> Value {
    json!({
        "type": "run_result",
        "harness": report.harness,
        "stopped": report.stopped,
        "message": report.message,
        "visible_reply": report.visible_reply,
        "memory": report.session_memory.memory,
        "context": report.session_memory.context,
        "steps": report.steps.iter().map(step_report_json).collect::<Vec<_>>(),
    })
}

/// Emit a headless run according to `--output-format`.
pub fn emit_run(
    format: OutputFormat,
    report: &RunReport,
    mode_name: &str,
    mode_desc: &str,
    prompt: &str,
) {
    match format {
        OutputFormat::Text => emit_text(report, mode_name, mode_desc, prompt),
        OutputFormat::Json => {
            let mut v = run_report_json(report);
            if let Some(obj) = v.as_object_mut() {
                obj.insert("mode".into(), json!(mode_name));
                obj.insert("prompt".into(), json!(prompt));
            }
            println!("{}", serde_json::to_string(&v).unwrap_or_else(|_| "{}".into()));
        }
    }
}

fn emit_text(report: &RunReport, mode_name: &str, mode_desc: &str, prompt: &str) {
    println!("gbx — harness runner");
    println!("  mode: {mode_name} ({mode_desc})");
    println!("  harness: {}", report.harness);
    if !prompt.is_empty() {
        println!("  prompt: {prompt}");
    }
    if !report.visible_reply.is_empty() {
        println!("  reply:");
        for line in report.visible_reply.lines() {
            println!("    {line}");
        }
    }
    for step in &report.steps {
        let mark = match &step.outcome {
            StepOutcome::Ok => "✓",
            StepOutcome::Skipped { .. } => "·",
            StepOutcome::Branched { .. } => "→",
            StepOutcome::Stopped => "■",
            StepOutcome::Failed { .. } => "✗",
        };
        let summary = match &step.outcome {
            StepOutcome::Ok => "ok".to_string(),
            StepOutcome::Skipped { reason } => format!("skip ({reason})"),
            StepOutcome::Branched { to } => format!("branch → {to}"),
            StepOutcome::Stopped => "stop".to_string(),
            StepOutcome::Failed { error } => format!("fail ({error})"),
        };
        println!("  {mark} [{}] {}: {summary}", step.kind, step.name);
        if !step.detail.is_empty() {
            for line in step.detail.lines().take(6) {
                println!("      {line}");
            }
        }
    }
    if !report.message.is_empty() {
        println!("{}", report.message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{RunReport, StepOutcome, StepReport};

    #[test]
    fn json_run_result_shape() {
        let report = RunReport {
            harness: "review".into(),
            stopped: false,
            message: "done".into(),
            session_memory: crate::session::SessionMemory {
                memory: "m".into(),
                context: "c".into(),
            },
            visible_reply: "hello".into(),
            steps: vec![StepReport {
                name: "route".into(),
                kind: "jev".into(),
                outcome: StepOutcome::Ok,
                detail: "ok detail".into(),
            }],
        };
        let v = run_report_json(&report);
        assert_eq!(v["type"], "run_result");
        assert_eq!(v["harness"], "review");
        assert_eq!(v["stopped"], false);
        assert_eq!(v["message"], "done");
        assert_eq!(v["steps"][0]["name"], "route");
        assert_eq!(v["steps"][0]["kind"], "jev");
        assert_eq!(v["steps"][0]["outcome"]["status"], "ok");
        assert_eq!(v["steps"][0]["detail"], "ok detail");
        assert_eq!(v["memory"], "m");
        assert_eq!(v["context"], "c");
        assert_eq!(v["visible_reply"], "hello");
    }

    #[test]
    fn json_outcome_variants() {
        assert_eq!(step_outcome_json(&StepOutcome::Ok)["status"], "ok");
        assert_eq!(
            step_outcome_json(&StepOutcome::Skipped {
                reason: "r".into()
            })["reason"],
            "r"
        );
        assert_eq!(
            step_outcome_json(&StepOutcome::Branched { to: "x".into() })["to"],
            "x"
        );
        assert_eq!(step_outcome_json(&StepOutcome::Stopped)["status"], "stopped");
        assert_eq!(
            step_outcome_json(&StepOutcome::Failed {
                error: "e".into()
            })["error"],
            "e"
        );
    }
}
