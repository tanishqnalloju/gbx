//! Interactive layer — line-oriented REPL (v1).
//!
//! Full ratatui polish is out of scope; this module provides a transcript +
//! prompt loop with slash commands and a y/n approval stub. Prefer launching
//! when stdout is a TTY and no `-p` was given, or via `gbx tui`.

mod repl;
mod slash;

pub use repl::{ask_approval_yn, run_repl, stdout_is_tty, ReplOptions};
pub use slash::{parse_slash, SlashCommand};

use anyhow::Result;
use std::io::{self, BufReader};

use crate::cli::Cli;
use crate::config::Config;

/// Enter interactive mode (forced by `gbx tui`, or default when TTY and no `-p`).
pub async fn run_interactive(cli: &Cli, config: &Config) -> Result<()> {
    let mode = cli.mode.clone().unwrap_or_else(|| "implement".into());
    let harness = cli
        .harness
        .clone()
        .unwrap_or_else(|| config.default_harness.clone());

    let mut stdin = BufReader::new(io::stdin());
    let mut stdout = io::stdout();
    run_repl(
        config,
        ReplOptions {
            mode,
            harness,
            always_approve: cli.always_approve,
            output_format: cli.output_format,
        },
        &mut stdin,
        &mut stdout,
    )
    .await
}

/// Decide whether the no-subcommand path should open the REPL.
pub fn should_enter_interactive(cli: &Cli, force_tui: bool) -> bool {
    if force_tui {
        return true;
    }
    cli.prompt.is_none() && stdout_is_tty()
}

/// Non-TTY / piped path without `-p`: print a short status banner (not the REPL).
pub fn print_status_banner(cli: &Cli, config: &Config, mode_name: &str, mode_desc: &str, harness_name: &str) {
    println!("gbx — ACP hub + skills + harness/Jev");
    println!("  mode:          {mode_name} ({mode_desc})");
    println!("  harness:       {harness_name}");
    println!("  model:         {} / {}", config.model_provider, config.model);
    println!("  always-approve:{}", cli.always_approve);
    println!("  sandbox:       {:?}", cli.sandbox);
    println!("  output-format: {:?}", cli.output_format);
    println!();
    println!("Non-interactive (stdout is not a TTY). Try:");
    println!("  gbx tui");
    println!("  gbx --harness review -p \"review the auth module\"");
    println!("  gbx --output-format json -p \"…\"");
    println!("  gbx modes | gbx harnesses | gbx --help");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, OutputFormat};
    use crate::sandbox::SandboxMode;
    use clap::Parser;

    #[test]
    fn should_enter_interactive_force_tui() {
        let cli = Cli::parse_from(["gbx"]);
        assert!(should_enter_interactive(&cli, true));
    }

    #[test]
    fn should_not_enter_interactive_with_prompt() {
        let cli = Cli::parse_from(["gbx", "-p", "hi"]);
        assert!(!should_enter_interactive(&cli, false));
        // Even force_tui is for the `tui` subcommand path; with -p we run headless.
        // should_enter_interactive(force) is only consulted when choosing REPL vs banner.
        assert!(cli.prompt.is_some());
    }

    #[test]
    fn default_output_format_is_text() {
        let cli = Cli::parse_from(["gbx"]);
        assert_eq!(cli.output_format, OutputFormat::Text);
        assert_eq!(cli.sandbox, SandboxMode::Workspace);
    }
}
