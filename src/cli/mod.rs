//! CLI module - Command-line interface definitions using clap

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// LM Studio Home Manager - Manage LM Studio's data directory location
#[derive(Parser, Debug)]
#[command(name = "lmstudio-home")]
#[command(author = "Steve <simpleflowworks@gmail.com>")]
#[command(version)]
#[command(about = "Manage LM Studio's home directory location", long_about = None)]
#[command(propagate_version = true)]
pub struct Cli {
    /// Enable verbose output
    #[arg(short, long, global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Set up junction/symlink to redirect LM Studio's data directory
    ///
    /// Creates a filesystem junction (Windows) or symlink (Unix) from
    /// LM Studio's default location to your chosen target directory.
    Setup {
        /// Target directory for LM Studio data (overrides config)
        /// If not specified, uses the path from config or LM_STUDIO_HOME env var
        #[arg(short, long, env = "LM_STUDIO_HOME")]
        target: Option<PathBuf>,
    },

    /// Show current status of LM Studio home configuration
    ///
    /// Displays information about:
    /// - Current junction/symlink status
    /// - LM Studio installation detected
    /// - Disk space usage
    /// - Session cache size
    Status,

    /// Launch LM Studio (creates junction if needed first)
    ///
    /// Ensures the junction is properly set up before launching LM Studio.
    /// Use this instead of launching LM Studio directly to ensure proper setup.
    Launch {
        /// Wait for LM Studio to exit before returning
        #[arg(short, long)]
        wait: bool,
    },

    /// Clean up session cache files
    ///
    /// LM Studio's .session_cache folder can grow very large (100-300GB).
    /// This command helps manage that by removing old cache files.
    #[command(name = "cleanup-cache")]
    CleanupCache {
        /// Show what would be deleted without actually deleting
        #[arg(short = 'n', long)]
        dry_run: bool,

        /// Force cleanup without confirmation
        #[arg(short, long)]
        force: bool,

        /// Only delete files older than N days (default: 7)
        #[arg(short, long, default_value = "7")]
        older_than_days: u32,
    },

    /// Show session cache status and disk usage
    #[command(name = "cache-status")]
    CacheStatus,

    /// View or edit configuration
    Config {
        /// Show current configuration
        #[arg(short, long)]
        show: bool,

        /// Open config file in default editor
        #[arg(short, long)]
        edit: bool,
    },

    /// Remove all junctions/symlinks created by this tool
    ///
    /// Removes the junction/symlink but optionally preserves data.
    Uninstall {
        /// Also remove all LM Studio data (DANGEROUS!)
        #[arg(long)]
        remove_data: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn verify_cli() {
        Cli::command().debug_assert();
    }
}

