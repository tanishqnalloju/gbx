//! Tiny harness engine: sequential steps, parallel fan-out, jev branches.

use anyhow::{bail, Context, Result};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

use super::{BranchWhen, Harness, OnBranch, Step, StepKind};
use crate::config::Config;
use crate::jev::client::{choice_accepted, noul_decision, JevClient, JevSource};
use crate::jev::types::{Answer, AskRequest, StateDocument};
use crate::model::{ChatOptions, ModelClient};
use crate::policy::{DoneGate, TaskRouter, ToolGate};
use crate::session::{self, SessionMemory};

/// Options controlling a harness run (tests can force noop/mocks).
#[derive(Debug, Clone)]
pub struct RunOptions {
    /// User prompt from `-p`.
    pub prompt: String,
    /// When true, never call ModelClient (structured skip).
    pub force_skip_model: bool,
    /// When true, tool/subagent/gate/human always noop without side effects.
    pub noop_side_effects: bool,
    /// Optional headless: auto-approve human/gate steps.
    pub always_approve: bool,
    /// Suppress engine println! (caller formats via `crate::output`).
    pub silent: bool,
    /// Starting in-memory memory/context (trailer-only; not loaded from disk).
    pub session_memory: SessionMemory,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            force_skip_model: false,
            noop_side_effects: true,
            always_approve: false,
            silent: false,
            session_memory: SessionMemory::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum StepOutcome {
    Ok,
    Skipped { reason: String },
    Branched { to: String },
    Stopped,
    Failed { error: String },
}

#[derive(Debug, Clone)]
pub struct StepReport {
    pub name: String,
    pub kind: String,
    pub outcome: StepOutcome,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct RunReport {
    pub harness: String,
    pub steps: Vec<StepReport>,
    pub stopped: bool,
    pub message: String,
    /// Final in-memory session memory/context after any trailers.
    pub session_memory: SessionMemory,
    /// Last model reply with trailer stripped (empty if no prompt step ran).
    pub visible_reply: String,
}

pub struct HarnessRunner {
    pub config: Config,
    pub harness: Harness,
    pub jev: JevClient,
    pub model: Option<ModelClient>,
    /// In-memory LLM-managed memory/context (JSON trailer; not persisted).
    pub session_memory: SessionMemory,
    last_visible_reply: String,
}

impl HarnessRunner {
    pub fn new(config: Config, harness: Harness) -> Self {
        let jev = JevClient::with_packs(config.jev.clone(), config.packs_dir());
        let model = ModelClient::from_config(&config).ok();
        Self {
            config,
            harness,
            jev,
            model,
            session_memory: SessionMemory::default(),
            last_visible_reply: String::new(),
        }
    }

    pub fn with_jev(mut self, jev: JevClient) -> Self {
        self.jev = jev;
        self
    }

    pub fn with_session_memory(mut self, memory: SessionMemory) -> Self {
        self.session_memory = memory;
        self
    }

    pub async fn run(&mut self, opts: RunOptions) -> Result<RunReport> {
        self.session_memory = opts.session_memory.clone();
        let mut report = RunReport {
            harness: self.harness.name.clone(),
            steps: Vec::new(),
            stopped: false,
            message: String::new(),
            session_memory: SessionMemory::default(),
            visible_reply: String::new(),
        };

        if !opts.silent {
            println!(
                "harness: {} v{} — {}",
                self.harness.name, self.harness.version, self.harness.description
            );
            println!(
                "  entry_mode: {}  sandbox: {:?}  steps: {}",
                self.harness.entry_mode,
                self.harness.sandbox,
                self.harness.steps.len()
            );
            if !opts.prompt.is_empty() {
                println!("  prompt: {}", opts.prompt);
            }
        }

        let steps = self.harness.steps.clone();
        let name_index = build_name_index(&steps);

        let mut i = 0usize;
        let mut last_answer: Option<Answer> = None;
        let mut guard = 0usize;
        const MAX_STEPS: usize = 64;

        while i < steps.len() {
            guard += 1;
            if guard > MAX_STEPS {
                bail!("harness exceeded {MAX_STEPS} step executions (possible branch loop)");
            }

            let step = &steps[i];
            let step_name = step
                .name
                .clone()
                .unwrap_or_else(|| format!("step-{i}"));
            let kind_label = format!("{:?}", step.kind).to_ascii_lowercase();

            let (outcome, detail, answer) = match self
                .execute_step(step, &opts, &opts.prompt)
                .await
            {
                Ok((o, d, a)) => (o, d, a),
                Err(e) => {
                    let rep = StepReport {
                        name: step_name,
                        kind: kind_label,
                        outcome: StepOutcome::Failed {
                            error: e.to_string(),
                        },
                        detail: String::new(),
                    };
                    if !opts.silent {
                        println!("  ✗ {}: {}", rep.name, e);
                    }
                    report.steps.push(rep);
                    report.message = e.to_string();
                    report.session_memory = self.session_memory.clone();
                    report.visible_reply = self.last_visible_reply.clone();
                    return Ok(report);
                }
            };

            if let Some(a) = answer {
                last_answer = Some(a);
            }

            let branch_target = match_branch(&step.on_branches, last_answer.as_ref(), &self.jev);
            let final_outcome = if let Some(target) = branch_target {
                if target == "__stop__" {
                    StepOutcome::Stopped
                } else {
                    StepOutcome::Branched { to: target }
                }
            } else {
                outcome
            };

            if !opts.silent {
                print_step(&step_name, &kind_label, &final_outcome, &detail);
            }
            report.steps.push(StepReport {
                name: step_name.clone(),
                kind: kind_label,
                outcome: final_outcome.clone(),
                detail,
            });

            match &final_outcome {
                StepOutcome::Stopped => {
                    report.stopped = true;
                    report.message = format!("stopped after `{step_name}`");
                    break;
                }
                StepOutcome::Branched { to } => {
                    if to == "__stop__" {
                        report.stopped = true;
                        report.message = format!("stopped via branch after `{step_name}`");
                        break;
                    }
                    match name_index.get(to.as_str()) {
                        Some(&idx) => i = idx,
                        None => bail!("on_branches next `{to}` not found (from `{step_name}`)"),
                    }
                    continue;
                }
                StepOutcome::Failed { error } => {
                    report.message = error.clone();
                    break;
                }
                _ => {
                    i += 1;
                }
            }
        }

        if report.message.is_empty() {
            report.message = format!(
                "harness `{}` finished ({} steps executed)",
                self.harness.name,
                report.steps.len()
            );
        }
        report.session_memory = self.session_memory.clone();
        report.visible_reply = self.last_visible_reply.clone();
        if !opts.silent {
            println!("{}", report.message);
        }
        Ok(report)
    }

    async fn execute_step(
        &mut self,
        step: &Step,
        opts: &RunOptions,
        prompt: &str,
    ) -> Result<(StepOutcome, String, Option<Answer>)> {
        match step.kind {
            StepKind::Jev => self.run_jev(step, prompt).await,
            StepKind::Prompt => self.run_prompt(step, opts, prompt).await,
            StepKind::Parallel => self.run_parallel(step, opts, prompt).await,
            StepKind::Tool | StepKind::Subagent => {
                let tools = step
                    .config
                    .get("tools")
                    .cloned()
                    .unwrap_or(serde_yaml::Value::Null);
                let detail = format!("noop {:?} tools={tools:?}", step.kind);
                Ok((
                    StepOutcome::Skipped {
                        reason: "tool/subagent execution not wired yet".into(),
                    },
                    detail,
                    None,
                ))
            }
            StepKind::Gate | StepKind::Human => {
                let msg = step
                    .config
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("human gate");
                if opts.always_approve || opts.noop_side_effects {
                    Ok((
                        StepOutcome::Skipped {
                            reason: format!("gate auto-continue: {msg}"),
                        },
                        msg.to_string(),
                        None,
                    ))
                } else {
                    Ok((
                        StepOutcome::Skipped {
                            reason: format!("gate (headless): {msg}"),
                        },
                        msg.to_string(),
                        None,
                    ))
                }
            }
        }
    }

    async fn run_jev(
        &mut self,
        step: &Step,
        prompt: &str,
    ) -> Result<(StepOutcome, String, Option<Answer>)> {
        let pack = step
            .config
            .get("pack")
            .and_then(|v| v.as_str())
            .unwrap_or("router");
        let policy = step
            .config
            .get("policy")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let question = step
            .config
            .get("question")
            .and_then(|v| v.as_str());

        let mut state = StateDocument::default();
        state.fields.insert("prompt".into(), json!(prompt));
        state
            .fields
            .insert("harness".into(), json!(self.harness.name));

        // Full policy packs when requested.
        if policy == "router" || (policy.is_empty() && pack == "router" && question.is_none()) {
            let decision = TaskRouter::route(&mut self.jev, state).await?;
            let detail = format!(
                "router → harness={} complexity={} plan_first={} human_gate={} src={:?}",
                decision.harness,
                decision.complexity,
                decision.needs_plan_first,
                decision.needs_human_gate,
                decision.source
            );
            let answer = Answer::Choice(crate::jev::types::ChoiceAnswer {
                value: decision.harness,
                confidence: if decision.used_conservative {
                    0.5
                } else {
                    0.9
                },
            });
            return Ok((StepOutcome::Ok, detail, Some(answer)));
        }

        if policy == "done" || (policy.is_empty() && pack == "done" && question.is_none()) {
            let decision = DoneGate::evaluate(&mut self.jev, state).await?;
            let detail = format!(
                "done → verdict={:?} goal_met={} tests={} diff={} src={:?}",
                decision.verdict,
                decision.goal_met,
                decision.tests_actually_ran,
                decision.diff_matches_plan,
                decision.source
            );
            let value = match decision.verdict {
                crate::policy::DoneVerdict::Done => "done",
                crate::policy::DoneVerdict::Continue => "continue",
                crate::policy::DoneVerdict::RevertAndReplan => "revert_and_replan",
            };
            let answer = Answer::Choice(crate::jev::types::ChoiceAnswer {
                value: value.into(),
                confidence: if decision.used_conservative {
                    0.5
                } else {
                    0.9
                },
            });
            return Ok((StepOutcome::Ok, detail, Some(answer)));
        }

        if policy == "tool_gate" {
            let decision = ToolGate::decide(&mut self.jev, state).await?;
            let detail = format!(
                "tool_gate → action={:?} destructive={} in_scope={} src={:?}",
                decision.action, decision.destructive, decision.in_scope, decision.source
            );
            let value = match decision.action {
                crate::policy::ToolAction::Allow => "allow",
                crate::policy::ToolAction::Ask => "ask",
                crate::policy::ToolAction::Deny => "deny",
            };
            let answer = Answer::Choice(crate::jev::types::ChoiceAnswer {
                value: value.into(),
                confidence: 0.5,
            });
            return Ok((StepOutcome::Ok, detail, Some(answer)));
        }

        // Single question ask.
        let qid = question.unwrap_or("harness");
        let (resp, src) = self
            .jev
            .ask(&AskRequest {
                pack: pack.into(),
                question_id: qid.into(),
                state,
            })
            .await
            .context("jev ask")?;
        let detail = format!("jev {pack}/{qid} src={src:?} → {:?}", resp.answer);
        Ok((StepOutcome::Ok, detail, Some(resp.answer)))
    }

    async fn run_prompt(
        &mut self,
        step: &Step,
        opts: &RunOptions,
        prompt: &str,
    ) -> Result<(StepOutcome, String, Option<Answer>)> {
        let instruction = step
            .config
            .get("instruction")
            .and_then(|v| v.as_str())
            .unwrap_or("Follow the user prompt.");

        let model_override = self
            .harness
            .model
            .clone()
            .or_else(|| {
                step.config
                    .get("model")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            });

        if opts.force_skip_model {
            let detail = format!("prompt skipped (force): {instruction}");
            return Ok((
                StepOutcome::Skipped {
                    reason: "force_skip_model".into(),
                },
                detail,
                None,
            ));
        }

        let Some(client) = self.model.as_ref() else {
            let detail = format!("prompt skipped (no ModelClient): {instruction}");
            return Ok((
                StepOutcome::Skipped {
                    reason: "model client unavailable".into(),
                },
                detail,
                None,
            ));
        };

        if !client.api_key_set() {
            let envs = client.provider.api_key_envs().join(" or ");
            let detail = format!(
                "prompt skipped — no API key for `{}` (set {envs}; values never printed). instruction: {instruction}",
                client.provider
            );
            if !opts.silent {
                println!("  ⚠ {detail}");
            }
            return Ok((
                StepOutcome::Skipped {
                    reason: format!("missing API key for {}", client.provider),
                },
                detail,
                None,
            ));
        }

        let mut client = client.clone();
        if let Some(m) = model_override {
            if !m.is_empty() {
                client.model = m;
            }
        }

        let system = format!(
            "You are gbx harness `{}` (entry_mode={}). {}",
            self.harness.name, self.harness.entry_mode, instruction
        );
        let messages = session::build_chat_messages(&system, prompt, &self.session_memory);
        let opts_chat = ChatOptions {
            max_tokens: Some(2048),
            ..Default::default()
        };
        let resp = client.chat(&messages, &opts_chat).await?;
        let visible = self.session_memory.apply_assistant_reply(&resp.content);
        self.last_visible_reply = visible.clone();
        let preview: String = visible.chars().take(400).collect();
        let detail = format!(
            "model={} provider={} chars={}\n{}",
            resp.model,
            resp.provider,
            visible.len(),
            preview
        );
        Ok((StepOutcome::Ok, detail, None))
    }

    async fn run_parallel(
        &mut self,
        step: &Step,
        opts: &RunOptions,
        prompt: &str,
    ) -> Result<(StepOutcome, String, Option<Answer>)> {
        let nested: Vec<Step> = match step.config.get("steps") {
            Some(v) => serde_yaml::from_value(v.clone())
                .context("parse parallel.config.steps")?,
            None => Vec::new(),
        };
        if nested.is_empty() {
            return Ok((
                StepOutcome::Skipped {
                    reason: "parallel with no nested steps".into(),
                },
                "empty".into(),
                None,
            ));
        }

        // Fan-out: run nested steps concurrently. Each gets a cloned JevClient/model
        // snapshot; we don't share mut jev across tasks — use conservative/mock per task
        // by serializing through a mutex for jev asks.
        let jev = Arc::new(Mutex::new(self.jev.clone()));
        let model = self.model.clone();
        let harness_name = self.harness.name.clone();
        let entry_mode = self.harness.entry_mode.clone();
        let force_skip = opts.force_skip_model;
        let prompt = prompt.to_string();

        let mut handles = Vec::new();
        for (idx, nested_step) in nested.into_iter().enumerate() {
            let jev = Arc::clone(&jev);
            let model = model.clone();
            let prompt = prompt.clone();
            let harness_name = harness_name.clone();
            let entry_mode = entry_mode.clone();
            handles.push(tokio::spawn(async move {
                run_nested_isolated(
                    nested_step,
                    idx,
                    jev,
                    model,
                    &prompt,
                    &harness_name,
                    &entry_mode,
                    force_skip,
                )
                .await
            }));
        }

        let mut details = Vec::new();
        for h in handles {
            match h.await {
                Ok(Ok(d)) => details.push(d),
                Ok(Err(e)) => details.push(format!("err: {e}")),
                Err(e) => details.push(format!("join: {e}")),
            }
        }
        let detail = details.join(" | ");
        Ok((StepOutcome::Ok, detail, None))
    }
}

async fn run_nested_isolated(
    step: Step,
    idx: usize,
    jev: Arc<Mutex<JevClient>>,
    model: Option<ModelClient>,
    prompt: &str,
    harness_name: &str,
    entry_mode: &str,
    force_skip_model: bool,
) -> Result<String> {
    let name = step
        .name
        .clone()
        .unwrap_or_else(|| format!("p{idx}"));
    match step.kind {
        StepKind::Prompt => {
            if force_skip_model {
                return Ok(format!("{name}:prompt-skipped"));
            }
            let Some(client) = model.as_ref() else {
                return Ok(format!("{name}:prompt-no-client"));
            };
            if !client.api_key_set() {
                return Ok(format!("{name}:prompt-no-key"));
            }
            let instruction = step
                .config
                .get("instruction")
                .and_then(|v| v.as_str())
                .unwrap_or("Follow the user prompt.");
            // Parallel nested prompts are ephemeral: no shared session_memory merge
            // (avoid races). Still instruct the model about trailer memory/context.
            let mem = SessionMemory::default();
            let system = format!(
                "You are gbx harness `{harness_name}` (entry_mode={entry_mode}). {instruction}"
            );
            let messages = session::build_chat_messages(&system, prompt, &mem);
            let resp = client
                .chat(&messages, &ChatOptions::default())
                .await?;
            let visible = session::extract_trailer(&resp.content).prose;
            Ok(format!("{name}:prompt-ok chars={}", visible.len()))
        }
        StepKind::Jev => {
            let pack = step
                .config
                .get("pack")
                .and_then(|v| v.as_str())
                .unwrap_or("router");
            let qid = step
                .config
                .get("question")
                .and_then(|v| v.as_str())
                .unwrap_or("harness");
            let mut state = StateDocument::default();
            state.fields.insert("prompt".into(), json!(prompt));
            let mut g = jev.lock().await;
            let (resp, src) = g
                .ask(&AskRequest {
                    pack: pack.into(),
                    question_id: qid.into(),
                    state,
                })
                .await?;
            Ok(format!("{name}:jev {pack}/{qid} src={src:?} {:?}", resp.answer))
        }
        other => Ok(format!("{name}:noop-{other:?}")),
    }
}

fn build_name_index(steps: &[Step]) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (i, s) in steps.iter().enumerate() {
        if let Some(n) = &s.name {
            map.insert(n.clone(), i);
        }
    }
    map
}

fn match_branch(
    branches: &[OnBranch],
    last: Option<&Answer>,
    jev: &JevClient,
) -> Option<String> {
    let answer = last?;
    for b in branches {
        if when_matches(&b.when, answer, jev) {
            return Some(b.next.clone());
        }
    }
    None
}

fn when_matches(when: &BranchWhen, answer: &Answer, jev: &JevClient) -> bool {
    if let Some(want) = when.noul {
        return match answer {
            Answer::Noul(n) => {
                let decided = noul_decision(n, &jev.thresholds);
                decided == Some(want) || (decided.is_none() && n.yes == want)
            }
            _ => false,
        };
    }
    if let Some(ref want) = when.choice {
        return match answer {
            Answer::Choice(c) => {
                c.value == *want
                    && (choice_accepted(c, &jev.thresholds) || c.confidence >= 0.0)
            }
            _ => false,
        };
    }
    if let Some(ref want) = when.score {
        return match answer {
            Answer::Score(s) => s.level == *want,
            _ => false,
        };
    }
    false
}

fn print_step(name: &str, kind: &str, outcome: &StepOutcome, detail: &str) {
    let mark = match outcome {
        StepOutcome::Ok => "✓",
        StepOutcome::Skipped { .. } => "·",
        StepOutcome::Branched { .. } => "→",
        StepOutcome::Stopped => "■",
        StepOutcome::Failed { .. } => "✗",
    };
    let summary = match outcome {
        StepOutcome::Ok => "ok".to_string(),
        StepOutcome::Skipped { reason } => format!("skip ({reason})"),
        StepOutcome::Branched { to } => format!("branch → {to}"),
        StepOutcome::Stopped => "stop".to_string(),
        StepOutcome::Failed { error } => format!("fail ({error})"),
    };
    println!("  {mark} [{kind}] {name}: {summary}");
    if !detail.is_empty() {
        for line in detail.lines().take(6) {
            println!("      {line}");
        }
    }
}

// Silence unused import when JevSource only used in format via Debug.
#[allow(dead_code)]
fn _src_label(s: JevSource) -> &'static str {
    match s {
        JevSource::Cli => "cli",
        JevSource::Sdk => "sdk",
        JevSource::Mock => "mock",
        JevSource::ConservativeDefault => "conservative",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jev::types::{ChoiceAnswer, NoulAnswer};

    fn mock_noul_yes(_req: &AskRequest) -> Answer {
        Answer::Noul(NoulAnswer {
            yes: true,
            confidence: 0.95,
        })
    }

    fn mock_noul_no(_req: &AskRequest) -> Answer {
        Answer::Noul(NoulAnswer {
            yes: false,
            confidence: 0.95,
        })
    }

    fn mock_choice_continue(_req: &AskRequest) -> Answer {
        Answer::Choice(ChoiceAnswer {
            value: "continue".into(),
            confidence: 0.9,
        })
    }

    #[tokio::test]
    async fn run_tiny_harness_noop_steps() {
        let yaml = r#"
name: tiny
version: "1.0.0"
description: test
entry_mode: implement
steps:
  - kind: tool
    name: scan
    config:
      tools: [read]
  - kind: gate
    name: confirm
    config:
      message: ok?
  - kind: human
    name: wait
    config:
      message: press enter
"#;
        let h = super::super::load_harness_yaml(yaml, "tiny").unwrap();
        let mut runner = HarnessRunner::new(Config::default(), h);
        let report = runner
            .run(RunOptions {
                prompt: "hi".into(),
                force_skip_model: true,
                noop_side_effects: true,
                always_approve: true,
                silent: false,
                session_memory: SessionMemory::default(),
            })
            .await
            .unwrap();
        assert_eq!(report.steps.len(), 3);
        assert!(matches!(
            report.steps[0].outcome,
            StepOutcome::Skipped { .. }
        ));
    }

    #[tokio::test]
    async fn branch_on_noul_yes_stops() {
        let yaml = r#"
name: noul-branch
version: "1.0.0"
entry_mode: implement
steps:
  - kind: jev
    name: check
    config:
      pack: done
      question: goal_met
    on_branches:
      - when:
          noul: true
        next: __stop__
      - when:
          noul: false
        next: again
  - kind: prompt
    name: again
    config:
      instruction: should not run when yes
"#;
        let h = super::super::load_harness_yaml(yaml, "noul-branch").unwrap();
        let jev = JevClient::with_mock(Config::default().jev, mock_noul_yes);
        let mut runner = HarnessRunner::new(Config::default(), h).with_jev(jev);
        let report = runner
            .run(RunOptions {
                prompt: "done?".into(),
                force_skip_model: true,
                noop_side_effects: true,
                always_approve: true,
                silent: false,
                session_memory: SessionMemory::default(),
            })
            .await
            .unwrap();
        assert!(report.stopped);
        assert_eq!(report.steps.len(), 1);
        assert!(matches!(report.steps[0].outcome, StepOutcome::Stopped));
    }

    #[tokio::test]
    async fn branch_on_noul_no_jumps() {
        let yaml = r#"
name: noul-jump
version: "1.0.0"
entry_mode: implement
steps:
  - kind: jev
    name: check
    config:
      pack: done
      question: goal_met
    on_branches:
      - when:
          noul: true
        next: __stop__
      - when:
          noul: false
        next: fallback
  - kind: prompt
    name: skipped_middle
    config:
      instruction: skip me
  - kind: tool
    name: fallback
    config:
      tools: [read]
"#;
        let h = super::super::load_harness_yaml(yaml, "noul-jump").unwrap();
        let jev = JevClient::with_mock(Config::default().jev, mock_noul_no);
        let mut runner = HarnessRunner::new(Config::default(), h).with_jev(jev);
        let report = runner
            .run(RunOptions {
                prompt: "x".into(),
                force_skip_model: true,
                noop_side_effects: true,
                always_approve: true,
                silent: false,
                session_memory: SessionMemory::default(),
            })
            .await
            .unwrap();
        assert_eq!(report.steps.len(), 2);
        assert!(matches!(
            report.steps[0].outcome,
            StepOutcome::Branched { .. }
        ));
        assert_eq!(report.steps[1].name, "fallback");
    }

    #[tokio::test]
    async fn parallel_fanout_runs() {
        let yaml = r#"
name: para
version: "1.0.0"
entry_mode: implement
steps:
  - kind: parallel
    name: fan
    config:
      steps:
        - kind: tool
          name: a
          config: {}
        - kind: tool
          name: b
          config: {}
"#;
        let h = super::super::load_harness_yaml(yaml, "para").unwrap();
        let mut runner = HarnessRunner::new(Config::default(), h);
        let report = runner
            .run(RunOptions {
                prompt: "p".into(),
                force_skip_model: true,
                noop_side_effects: true,
                always_approve: true,
                silent: false,
                session_memory: SessionMemory::default(),
            })
            .await
            .unwrap();
        assert_eq!(report.steps.len(), 1);
        assert!(matches!(report.steps[0].outcome, StepOutcome::Ok));
        assert!(report.steps[0].detail.contains("noop"));
    }

    #[tokio::test]
    async fn prompt_skips_without_key() {
        let yaml = r#"
name: prompty
version: "1.0.0"
entry_mode: implement
steps:
  - kind: prompt
    name: ask
    config:
      instruction: say hi
"#;
        let h = super::super::load_harness_yaml(yaml, "prompty").unwrap();
        let mut runner = HarnessRunner::new(Config::default(), h);
        // Ensure we don't accidentally have a key forcing a network call in CI.
        let report = runner
            .run(RunOptions {
                prompt: "hello".into(),
                force_skip_model: false,
                noop_side_effects: true,
                always_approve: true,
                silent: false,
                session_memory: SessionMemory::default(),
            })
            .await
            .unwrap();
        assert_eq!(report.steps.len(), 1);
        // Either skipped (no key) or ok (key present in env) — both fine; never panic.
        match &report.steps[0].outcome {
            StepOutcome::Skipped { reason } => {
                assert!(
                    reason.contains("key") || reason.contains("model") || reason.contains("skip"),
                    "{reason}"
                );
            }
            StepOutcome::Ok => {}
            other => panic!("unexpected {other:?}"),
        }
    }

    #[tokio::test]
    async fn choice_branch_matches() {
        let yaml = r#"
name: choice-branch
version: "1.0.0"
entry_mode: implement
steps:
  - kind: jev
    name: verdict
    config:
      pack: done
      question: verdict
    on_branches:
      - when:
          choice: continue
        next: __stop__
"#;
        let h = super::super::load_harness_yaml(yaml, "choice-branch").unwrap();
        let jev = JevClient::with_mock(Config::default().jev, mock_choice_continue);
        let mut runner = HarnessRunner::new(Config::default(), h).with_jev(jev);
        let report = runner
            .run(RunOptions {
                prompt: "x".into(),
                force_skip_model: true,
                noop_side_effects: true,
                always_approve: true,
                silent: false,
                session_memory: SessionMemory::default(),
            })
            .await
            .unwrap();
        assert!(report.stopped);
    }

    #[test]
    fn prompt_path_includes_updated_memory_after_trailer() {
        let mut runner = HarnessRunner::new(
            Config::default(),
            super::super::load_harness_yaml(
                r#"
name: mem
version: "1.0.0"
entry_mode: implement
steps:
  - kind: tool
    name: noop
    config: {}
"#,
                "mem",
            )
            .unwrap(),
        );
        // Simulate a model reply with trailer (same path run_prompt uses).
        let visible = runner.session_memory.apply_assistant_reply(
            "All good.\n{\"memory\":\"auth notes\",\"context\":\"src/auth.rs\"}",
        );
        assert_eq!(visible, "All good.");
        assert_eq!(runner.session_memory.memory, "auth notes");
        assert_eq!(runner.session_memory.context, "src/auth.rs");

        let system = "You are gbx harness `mem` (entry_mode=implement). Continue.";
        let msgs = session::build_chat_messages(system, "next turn", &runner.session_memory);
        assert!(msgs[0].content.contains("manage your own memory and context"));
        assert!(msgs[0].content.contains("auth notes"));
        assert!(msgs[0].content.contains("src/auth.rs"));
        assert!(!msgs[0].content.contains("{\"memory\":"));
        assert_eq!(msgs[1].content, "next turn");
    }
}
