//! gbx — terminal coding agent CLI (phase-1 scaffold).

use anyhow::Result;
use clap::Parser;
use gbx::cli::{Cli, Commands, AgentCommands, JevCommands};
use gbx::config::Config;
use gbx::jev::doctor::run_doctor;
use gbx::modes;
use gbx::harness;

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
        Some(Commands::Agent { command }) => match command {
            AgentCommands::Stdio => {
                println!("agent stdio: stub (ACP/stdio loop not implemented in phase-1)");
            }
        },
        Some(Commands::Modes { name }) => {
            modes::list_or_show(&config, name.as_deref())?;
        },
        Some(Commands::Harnesses { name }) => {
            harness::list_or_show(&config, name.as_deref())?;
        },
        Some(Commands::Jev { command }) => match command {
            JevCommands::Doctor => {
                run_doctor(&config)?;
            }
        },
        None => {
            run_interactive_stub(&cli, &config).await?;
        }
    }

    Ok(())
}

async fn run_interactive_stub(cli: &Cli, config: &Config) -> Result<()> {
    let mode = cli.mode.as_deref().unwrap_or("default");
    let harness_name = cli
        .harness
        .as_deref()
        .unwrap_or(config.default_harness.as_str());
    let prompt = cli.prompt.as_deref();

    println!("gbx phase-1 scaffold");
    println!("  mode:          {mode}");
    println!("  harness:       {harness_name}");
    println!("  always-approve:{}", cli.always_approve);
    println!("  sandbox:       {:?}", cli.sandbox);
    println!("  output-format: {:?}", cli.output_format);
    if let Some(p) = prompt {
        println!("  prompt:        {p}");
        println!("(interactive loop stub — model/harness execution not wired yet)");
    } else {
        println!("(no -p prompt; interactive TUI stub — use -p \"...\" for non-interactive stub)");
    }
    Ok(())
}
