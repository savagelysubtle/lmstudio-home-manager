//! LM Studio Home Manager
//!
//! A utility to manage LM Studio's home directory location via environment
//! variables and filesystem junctions/symlinks.
//!
//! # Problem
//! LM Studio hardcodes its data directory (`~/.lmstudio` or `~/.cache/lm-studio`)
//! and doesn't support environment variables for configuration. This tool provides
//! a workaround by:
//! 1. Managing filesystem junctions (Windows) or symlinks (Unix)
//! 2. Monitoring and cleaning up session cache
//! 3. Providing a launcher that ensures proper setup before starting LM Studio

mod cache;
mod cli;
mod config;
mod fs;
mod lmstudio;

use anyhow::Result;
use clap::Parser;
use colored::Colorize;
use tracing_subscriber::EnvFilter;

use cli::{Cli, Commands};
use config::AppConfig;

fn main() -> Result<()> {
    // Initialize logging
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();

    // Parse CLI arguments
    let cli = Cli::parse();

    // Load or create config
    let config = AppConfig::load_or_create()?;

    // Handle commands
    match cli.command {
        Commands::Setup { target } => {
            let target_path = target.unwrap_or_else(|| config.paths.home.clone());
            println!(
                "{} Setting up LM Studio home at: {}",
                "→".blue().bold(),
                target_path.display().to_string().cyan()
            );
            fs::setup_junction(&config, Some(&target_path))?;
            println!("{} Setup complete!", "✓".green().bold());
        }

        Commands::Status => {
            lmstudio::show_status(&config)?;
        }

        Commands::Launch { wait } => {
            println!(
                "{} Verifying junction setup...",
                "→".blue().bold()
            );
            fs::ensure_junction(&config)?;
            println!("{} Launching LM Studio...", "→".blue().bold());
            lmstudio::launch(&config, wait)?;
        }

        Commands::CleanupCache {
            dry_run,
            force,
            older_than_days,
        } => {
            cache::cleanup(&config, dry_run, force, older_than_days)?;
        }

        Commands::CacheStatus => {
            cache::show_status(&config)?;
        }

        Commands::Config { show, edit } => {
            if show {
                config::show_config(&config)?;
            } else if edit {
                config::edit_config()?;
            } else {
                config::show_config(&config)?;
            }
        }

        Commands::Uninstall { remove_data } => {
            fs::uninstall(&config, remove_data)?;
        }
    }

    Ok(())
}
