//! Line-oriented interactive REPL (v1 TUI).
//!
//! Transcript prints above the prompt; status line shows mode / harness / provider.
//! Approval is a simple y/n stub when a permission ask would occur.

use anyhow::{bail, Result};
use std::io::{self, BufRead, Write};

use crate::cli::OutputFormat;
use crate::config::Config;
use crate::harness::{self, HarnessRunner, RunOptions};
use crate::modes;
use crate::output;
use crate::permission::PermissionDefault;
use crate::session::SessionMemory;

use super::slash::{self, SlashCommand};

pub struct ReplOptions {
    pub mode: String,
    pub harness: String,
    pub always_approve: bool,
    pub output_format: OutputFormat,
}

struct Session {
    mode: String,
    harness: String,
    always_approve: bool,
    output_format: OutputFormat,
    transcript: Vec<String>,
    /// In-memory LLM-managed memory/context (JSON trailer; not persisted).
    memory: SessionMemory,
}

impl Session {
    fn status_line(&self, config: &Config) -> String {
        format!(
            "mode={}  harness={}  model={}/{}",
            self.mode, self.harness, config.model_provider, config.model
        )
    }
}

/// Run the interactive REPL on the given reader/writer (stdin/stdout in production).
pub async fn run_repl<R, W>(
    config: &Config,
    opts: ReplOptions,
    reader: &mut R,
    writer: &mut W,
) -> Result<()>
where
    R: BufRead,
    W: Write,
{
    let mut session = Session {
        mode: opts.mode,
        harness: opts.harness,
        always_approve: opts.always_approve,
        output_format: opts.output_format,
        transcript: Vec::new(),
        memory: SessionMemory::default(),
    };

    writeln!(
        writer,
        "gbx interactive (line-oriented v1) — /help  /quit"
    )?;
    writeln!(writer, "  {}", session.status_line(config))?;
    writer.flush()?;

    loop {
        write!(writer, "gbx> ")?;
        writer.flush()?;

        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            writeln!(writer)?;
            break;
        }
        let line = line.trim_end_matches(['\r', '\n']).trim().to_string();
        if line.is_empty() {
            continue;
        }

        if let Some(cmd) = slash::parse_slash(&line) {
            match handle_slash(config, &mut session, cmd, writer).await? {
                LoopControl::Continue => continue,
                LoopControl::Quit => break,
            }
        }

        push(&mut session, writer, format!("you: {line}"))?;
        run_prompt(config, &mut session, &line, reader, writer).await?;
        writeln!(writer, "  {}", session.status_line(config))?;
        writer.flush()?;
    }

    Ok(())
}

fn push<W: Write>(session: &mut Session, writer: &mut W, line: impl Into<String>) -> Result<()> {
    let s = line.into();
    session.transcript.push(s.clone());
    writeln!(writer, "{s}")?;
    Ok(())
}

enum LoopControl {
    Continue,
    Quit,
}

async fn handle_slash<W: Write>(
    config: &Config,
    session: &mut Session,
    cmd: SlashCommand,
    writer: &mut W,
) -> Result<LoopControl> {
    match cmd {
        SlashCommand::Quit => {
            writeln!(writer, "bye")?;
            Ok(LoopControl::Quit)
        }
        SlashCommand::Help => {
            writeln!(writer, "{}", slash::help_text())?;
            Ok(LoopControl::Continue)
        }
        SlashCommand::Modes => {
            // list_or_show writes to stdout; acceptable for v1 interactive.
            modes::list_or_show(config, None)?;
            Ok(LoopControl::Continue)
        }
        SlashCommand::Harnesses => {
            harness::list_or_show(config, None)?;
            Ok(LoopControl::Continue)
        }
        SlashCommand::Mode(name) => {
            let m = modes::resolve_mode(config, &name)?;
            session.mode = m.name.clone();
            writeln!(
                writer,
                "mode → {} ({})  permission={:?}",
                m.name, m.description, m.permission_default
            )?;
            Ok(LoopControl::Continue)
        }
        SlashCommand::Harness(name) => {
            let h = harness::resolve_harness(config, &name)?;
            session.harness = h.name.clone();
            writeln!(writer, "harness → {} — {}", h.name, h.description)?;
            Ok(LoopControl::Continue)
        }
        SlashCommand::ApproveHelp => {
            writeln!(
                writer,
                "approval stub: when a permission ask occurs, answer y/n at the prompt"
            )?;
            Ok(LoopControl::Continue)
        }
        SlashCommand::Unknown(what) => {
            if what == "mode" || what == "harness" {
                writeln!(writer, "usage: /{what} <name>")?;
            } else if what.is_empty() {
                writeln!(writer, "empty slash command — try /help")?;
            } else {
                writeln!(writer, "unknown command /{what} — try /help")?;
            }
            Ok(LoopControl::Continue)
        }
    }
}

async fn run_prompt<R: BufRead, W: Write>(
    config: &Config,
    session: &mut Session,
    prompt: &str,
    reader: &mut R,
    writer: &mut W,
) -> Result<()> {
    let mode = modes::resolve_mode(config, &session.mode)?;
    let h = harness::resolve_harness(config, &session.harness)?;

    if !session.always_approve && mode.permission_default == PermissionDefault::Ask {
        let ok = ask_approval_yn(
            writer,
            reader,
            &format!("mode `{}` permission=ask — run harness?", mode.name),
        )?;
        if !ok {
            push(
                session,
                writer,
                "system: run cancelled (approval denied)".to_string(),
            )?;
            return Ok(());
        }
    }

    let mut runner = HarnessRunner::new(config.clone(), h).with_session_memory(session.memory.clone());
    let report = runner
        .run(RunOptions {
            prompt: prompt.to_string(),
            force_skip_model: false,
            noop_side_effects: true,
            always_approve: session.always_approve,
            silent: true,
            session_memory: session.memory.clone(),
        })
        .await?;
    session.memory = report.session_memory.clone();

    match session.output_format {
        OutputFormat::Json => {
            let line = serde_json::to_string(&output::run_report_json(&report))
                .unwrap_or_else(|_| "{}".into());
            writeln!(writer, "{line}")?;
            session.transcript.push(line);
        }
        OutputFormat::Text => {
            if !report.visible_reply.is_empty() {
                push(
                    session,
                    writer,
                    format!("assistant: {}", report.visible_reply),
                )?;
            }
            for step in &report.steps {
                let summary = match &step.outcome {
                    crate::harness::StepOutcome::Ok => "ok".to_string(),
                    crate::harness::StepOutcome::Skipped { reason } => {
                        format!("skip ({reason})")
                    }
                    crate::harness::StepOutcome::Branched { to } => format!("branch → {to}"),
                    crate::harness::StepOutcome::Stopped => "stop".to_string(),
                    crate::harness::StepOutcome::Failed { error } => {
                        format!("fail ({error})")
                    }
                };
                push(
                    session,
                    writer,
                    format!("  · [{}] {}: {summary}", step.kind, step.name),
                )?;
            }
            if !report.message.is_empty() {
                push(session, writer, format!("  {}", report.message))?;
            }
        }
    }

    if report
        .steps
        .iter()
        .any(|s| matches!(s.outcome, crate::harness::StepOutcome::Failed { .. }))
    {
        bail!("harness `{}` had failing steps", report.harness);
    }
    Ok(())
}

/// Simple y/n approval dialog stub.
pub fn ask_approval_yn<W: Write, R: BufRead>(
    writer: &mut W,
    reader: &mut R,
    message: &str,
) -> Result<bool> {
    writeln!(writer, "┌─ approval ─────────────────────────")?;
    writeln!(writer, "│ {message}")?;
    write!(writer, "└─ approve? [y/N] ")?;
    writer.flush()?;
    let mut answer = String::new();
    reader.read_line(&mut answer)?;
    let a = answer.trim().to_ascii_lowercase();
    Ok(a == "y" || a == "yes")
}

/// Whether stdout looks interactive (TTY).
pub fn stdout_is_tty() -> bool {
    use std::io::IsTerminal;
    io::stdout().is_terminal()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn non_tty_helper_is_callable() {
        let _ = stdout_is_tty();
    }

    #[test]
    fn approval_yn_yes() {
        let mut out = Vec::new();
        let mut input = Cursor::new("y\n");
        assert!(ask_approval_yn(&mut out, &mut input, "test?").unwrap());
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("approval"));
        assert!(s.contains("test?"));
    }

    #[test]
    fn approval_yn_no() {
        let mut out = Vec::new();
        let mut input = Cursor::new("n\n");
        assert!(!ask_approval_yn(&mut out, &mut input, "test?").unwrap());
    }

    #[tokio::test]
    async fn repl_quit_slash() {
        let config = Config::default();
        let mut input = Cursor::new("/quit\n");
        let mut output = Vec::new();
        run_repl(
            &config,
            ReplOptions {
                mode: "implement".into(),
                harness: "implement".into(),
                always_approve: true,
                output_format: OutputFormat::Text,
            },
            &mut input,
            &mut output,
        )
        .await
        .unwrap();
        let s = String::from_utf8(output).unwrap();
        assert!(s.contains("bye"));
        assert!(s.contains("mode=implement"));
    }

    #[tokio::test]
    async fn repl_mode_slash_and_eof() {
        let config = Config::default();
        let mut input = Cursor::new("/mode plan\n/help\n");
        let mut output = Vec::new();
        run_repl(
            &config,
            ReplOptions {
                mode: "implement".into(),
                harness: "review".into(),
                always_approve: true,
                output_format: OutputFormat::Text,
            },
            &mut input,
            &mut output,
        )
        .await
        .unwrap();
        let s = String::from_utf8(output).unwrap();
        assert!(s.contains("mode → plan"));
        assert!(s.contains("/quit"));
    }
}
