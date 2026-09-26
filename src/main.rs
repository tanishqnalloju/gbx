//! gbx — ACP hub + skill federation + harness/Jev orchestration.

use anyhow::Result;
use clap::Parser;
use gbx::cli::{AcpCommands, AgentCommands, Cli, Commands, JevCommands, PluginsCommands, SkillsCommands};
use gbx::config::Config;
use gbx::harness;
use gbx::jev::doctor::run_doctor;
use gbx::modes;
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
            AcpCommands::Connect { backend, prompt, always_approve } => {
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
            JevCommands::Doctor => run_doctor(&config)?,
        },
        Some(Commands::Models { probe }) => {
            model::print_models_async(&config, probe).await?;
        }
        None => run_interactive_stub(&cli, &config).await?,
    }

    Ok(())
}

async fn run_interactive_stub(cli: &Cli, config: &Config) -> Result<()> {
    let mode_name = cli.mode.as_deref().unwrap_or("implement");
    let mode = modes::resolve_mode(config, mode_name)?;
    let harness_name = cli.harness.as_deref().unwrap_or(config.default_harness.as_str());
    let prompt = cli.prompt.as_deref();

    println!("gbx — ACP hub + skills + harness/Jev");
    println!("  mode:          {} ({})", mode.name, mode.description);
    println!("  capability:    {:?}", mode.capability);
    println!("  permission:    {:?}", mode.permission_default);
    println!("  harness:       {harness_name}");
    println!("  model:         {} / {}", config.model_provider, config.model);
    println!("  always-approve:{}", cli.always_approve);
    println!("  sandbox:       {:?}", cli.sandbox);
    println!("  output-format: {:?}", cli.output_format);
    if let Some(p) = prompt {
        println!("  prompt:        {p}");
        println!("(harness execution stub — use `gbx acp connect` for live backends)");
    } else {
        println!("Try: gbx modes | gbx acp doctor | gbx --help");
    }
    Ok(())
}
