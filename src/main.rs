//! gbx — ACP hub + skill federation + harness/Jev orchestration.

use anyhow::Result;
use clap::Parser;
use gbx::cli::{AcpCommands, AgentCommands, Cli, Commands, JevCommands, PluginsCommands, SkillsCommands};
use gbx::config::Config;
use gbx::harness::{self, HarnessRunner, RunOptions};
use gbx::jev::doctor::run_doctor;
use gbx::modes;
use gbx::output;
use gbx::tui;
use gbx::{acp, model, plugins, skills};

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    let cli = Cli::parse();
    let config = Config::load()?;

    match cli.command {
        Some(Commands::Acp { command }) => match command {
            AcpCommands::List => acp::commands::list(&config)?,
            AcpCommands::Doctor => acp::commands::doctor(&config)?,
            AcpCommands::Connect {
                backend,
                prompt,
                always_approve,
            } => {
                acp::commands::connect(
                    &config,
                    &backend,
                    prompt.as_deref(),
                    always_approve || cli.always_approve,
                )
                .await?;
            }
        },
        Some(Commands::Skills { command }) => match command {
            SkillsCommands::List => skills::commands::list()?,
            SkillsCommands::Import { path_or_url, trust } => {
                skills::commands::import(&path_or_url, trust)?;
            }
            SkillsCommands::Marketplaces => skills::commands::marketplaces()?,
        },
        Some(Commands::Plugins { command }) => match command {
            PluginsCommands::List => plugins::commands::list()?,
            PluginsCommands::Import { path, trust } => {
                plugins::commands::import(&path, trust)?;
            }
            PluginsCommands::Show { id } => plugins::commands::show(&id)?,
            PluginsCommands::Marketplaces => plugins::commands::marketplaces()?,
        },
        Some(Commands::Agent { command }) => match command {
            AgentCommands::Stdio => {
                println!("agent stdio: prefer `gbx acp connect <codex|claude|grok>`");
            }
        },
        Some(Commands::Modes { name }) => {
            modes::list_or_show(&config, name.as_deref())?;
        }
        Some(Commands::Harnesses { name }) => {
            harness::list_or_show(&config, name.as_deref())?;
        }
        Some(Commands::Jev { command }) => match command {
            JevCommands::Doctor { probe } => run_doctor(&config, probe).await?,
        },
        Some(Commands::Models { probe }) => {
            model::print_models_async(&config, probe).await?;
        }
        Some(Commands::Tui) => tui::run_interactive(&cli, &config).await?,
        None => run_default(&cli, &config).await?,
    }

    Ok(())
}

async fn run_default(cli: &Cli, config: &Config) -> Result<()> {
    // Headless: `-p` / `--prompt` runs the harness with chosen output format.
    if cli.prompt.is_some() {
        return run_headless(cli, config).await;
    }

    // Interactive: TTY (or forced elsewhere via `gbx tui`).
    if tui::should_enter_interactive(cli, false) {
        return tui::run_interactive(cli, config).await;
    }

    // Non-TTY without prompt: status banner (CI / pipes).
    let mode_name = cli.mode.as_deref().unwrap_or("implement");
    let mode = modes::resolve_mode(config, mode_name)?;
    let harness_name = cli
        .harness
        .as_deref()
        .unwrap_or(config.default_harness.as_str());
    tui::print_status_banner(cli, config, &mode.name, &mode.description, harness_name);
    Ok(())
}

async fn run_headless(cli: &Cli, config: &Config) -> Result<()> {
    let prompt = cli
        .prompt
        .as_deref()
        .expect("run_headless requires -p");
    let mode_name = cli.mode.as_deref().unwrap_or("implement");
    let mode = modes::resolve_mode(config, mode_name)?;
    let harness_name = cli
        .harness
        .as_deref()
        .unwrap_or(config.default_harness.as_str());
    let h = harness::resolve_harness(config, harness_name)?;

    // Always silent in the engine; we format via `output` for both text and json.
    let mut runner = HarnessRunner::new(config.clone(), h);
    let report = runner
        .run(RunOptions {
            prompt: prompt.to_string(),
            force_skip_model: false,
            noop_side_effects: true,
            always_approve: cli.always_approve,
            silent: true,
            session_memory: gbx::session::SessionMemory::default(),
        })
        .await?;

    output::emit_run(
        cli.output_format,
        &report,
        &mode.name,
        &mode.description,
        prompt,
    );

    if report
        .steps
        .iter()
        .any(|s| matches!(s.outcome, gbx::harness::StepOutcome::Failed { .. }))
    {
        anyhow::bail!("harness `{}` had failing steps", report.harness);
    }

    Ok(())
}
