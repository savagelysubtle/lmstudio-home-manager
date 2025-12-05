//! Configuration module - TOML config file and environment variable management

use anyhow::{Context, Result};
use colored::Colorize;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Main application configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Path configuration
    pub paths: PathsConfig,

    /// Cache cleanup settings
    pub cleanup: CleanupConfig,

    /// LM Studio settings
    pub lmstudio: LmStudioConfig,

    /// Update/maintenance settings
    pub updates: UpdatesConfig,
}

/// Path-related configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathsConfig {
    /// Main LM Studio home directory (where data will actually be stored)
    pub home: PathBuf,

    /// Optional: Override path for models only
    pub models: Option<PathBuf>,

    /// Optional: Override path for session cache only
    pub cache: Option<PathBuf>,
}

/// Session cache cleanup settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupConfig {
    /// Maximum allowed size of session cache in GB
    pub session_cache_max_gb: u64,

    /// Automatically clean up when threshold exceeded
    pub auto_cleanup: bool,

    /// Days after which old cache files can be deleted
    pub cache_retention_days: u32,
}

/// LM Studio application settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LmStudioConfig {
    /// Custom path to LM Studio executable (auto-detected if not set)
    pub executable_path: Option<PathBuf>,

    /// Default LM Studio data paths to check
    pub default_paths: Vec<PathBuf>,
}

/// Update and maintenance settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatesConfig {
    /// Check for LM Studio version changes
    pub check_lmstudio_version: bool,

    /// Automatically update junctions after LM Studio updates
    pub auto_update_junctions: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        let home_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));

        // Default target: D:\ProgramData\LM Studio on Windows, ~/.local/share/lm-studio on Unix
        #[cfg(windows)]
        let default_home = PathBuf::from("D:\\ProgramData\\LM Studio");

        #[cfg(not(windows))]
        let default_home = home_dir.join(".local/share/lm-studio");

        // Check for environment variable override
        let home = std::env::var("LM_STUDIO_HOME")
            .map(PathBuf::from)
            .unwrap_or(default_home);

        // LM Studio's default data locations to redirect
        let default_paths = vec![
            // Newer LM Studio versions
            home_dir.join(".lmstudio"),
            // Older LM Studio versions
            home_dir.join(".cache/lm-studio"),
        ];

        Self {
            paths: PathsConfig {
                home,
                models: None,
                cache: None,
            },
            cleanup: CleanupConfig {
                session_cache_max_gb: 50,
                auto_cleanup: false,
                cache_retention_days: 7,
            },
            lmstudio: LmStudioConfig {
                executable_path: None,
                default_paths,
            },
            updates: UpdatesConfig {
                check_lmstudio_version: true,
                auto_update_junctions: true,
            },
        }
    }
}

impl AppConfig {
    /// Get the configuration file path
    pub fn config_path() -> Result<PathBuf> {
        let proj_dirs = ProjectDirs::from("com", "lmstudio-home-manager", "lmstudio-home-manager")
            .context("Failed to determine config directory")?;

        Ok(proj_dirs.config_dir().join("config.toml"))
    }

    /// Load configuration from file, or create default if it doesn't exist
    pub fn load_or_create() -> Result<Self> {
        let config_path = Self::config_path()?;

        if config_path.exists() {
            Self::load(&config_path)
        } else {
            let config = Self::default();
            config.save()?;
            Ok(config)
        }
    }

    /// Load configuration from a specific path
    pub fn load(path: &PathBuf) -> Result<Self> {
        let contents = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path.display()))?;

        let config: Self = toml::from_str(&contents)
            .with_context(|| format!("Failed to parse config file: {}", path.display()))?;

        Ok(config)
    }

    /// Save configuration to file
    pub fn save(&self) -> Result<()> {
        let config_path = Self::config_path()?;

        // Create parent directories if needed
        if let Some(parent) = config_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config directory: {}", parent.display()))?;
        }

        let contents = toml::to_string_pretty(self)
            .context("Failed to serialize configuration")?;

        fs::write(&config_path, contents)
            .with_context(|| format!("Failed to write config file: {}", config_path.display()))?;

        Ok(())
    }

    /// Get the active LM Studio default path (newest version takes priority)
    pub fn get_lmstudio_default_path(&self) -> PathBuf {
        // Check which default path exists, preferring newer locations
        for path in &self.lmstudio.default_paths {
            if path.exists() {
                return path.clone();
            }
        }

        // Return the first (newest) path as default
        self.lmstudio
            .default_paths
            .first()
            .cloned()
            .unwrap_or_else(|| {
                dirs::home_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join(".lmstudio")
            })
    }

    /// Get the session cache path
    pub fn get_session_cache_path(&self) -> PathBuf {
        self.paths
            .cache
            .clone()
            .unwrap_or_else(|| self.paths.home.join(".session_cache"))
    }

    /// Get the models path
    pub fn get_models_path(&self) -> PathBuf {
        self.paths
            .models
            .clone()
            .unwrap_or_else(|| self.paths.home.join("models"))
    }
}

/// Display the current configuration
pub fn show_config(config: &AppConfig) -> Result<()> {
    let config_path = AppConfig::config_path()?;

    println!("{}", "LM Studio Home Manager Configuration".bold().underline());
    println!();

    println!("{}", "[paths]".yellow().bold());
    println!(
        "  home     = {}",
        format!("{:?}", config.paths.home).cyan()
    );
    if let Some(ref models) = config.paths.models {
        println!("  models   = {}", format!("{:?}", models).cyan());
    }
    if let Some(ref cache) = config.paths.cache {
        println!("  cache    = {}", format!("{:?}", cache).cyan());
    }
    println!();

    println!("{}", "[cleanup]".yellow().bold());
    println!(
        "  session_cache_max_gb   = {}",
        config.cleanup.session_cache_max_gb.to_string().cyan()
    );
    println!(
        "  auto_cleanup           = {}",
        config.cleanup.auto_cleanup.to_string().cyan()
    );
    println!(
        "  cache_retention_days   = {}",
        config.cleanup.cache_retention_days.to_string().cyan()
    );
    println!();

    println!("{}", "[lmstudio]".yellow().bold());
    if let Some(ref exe) = config.lmstudio.executable_path {
        println!("  executable_path = {}", format!("{:?}", exe).cyan());
    } else {
        println!("  executable_path = {}", "(auto-detect)".dimmed());
    }
    println!();

    println!("{}", "[updates]".yellow().bold());
    println!(
        "  check_lmstudio_version = {}",
        config.updates.check_lmstudio_version.to_string().cyan()
    );
    println!(
        "  auto_update_junctions  = {}",
        config.updates.auto_update_junctions.to_string().cyan()
    );
    println!();

    println!(
        "{} {}",
        "Config file:".dimmed(),
        config_path.display().to_string().dimmed()
    );

    Ok(())
}

/// Open the config file in the default editor
pub fn edit_config() -> Result<()> {
    let config_path = AppConfig::config_path()?;

    // Ensure config exists
    if !config_path.exists() {
        let config = AppConfig::default();
        config.save()?;
    }

    println!(
        "{} Opening config file: {}",
        "→".blue().bold(),
        config_path.display()
    );

    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &config_path.to_string_lossy()])
            .spawn()
            .context("Failed to open config file")?;
    }

    #[cfg(not(windows))]
    {
        let editor = std::env::var("EDITOR").unwrap_or_else(|_| "nano".to_string());
        std::process::Command::new(&editor)
            .arg(&config_path)
            .status()
            .context("Failed to open config file")?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = AppConfig::default();
        assert!(!config.paths.home.as_os_str().is_empty());
        assert!(config.cleanup.session_cache_max_gb > 0);
    }

    #[test]
    fn test_config_serialization() {
        let config = AppConfig::default();
        let serialized = toml::to_string_pretty(&config).unwrap();
        let _deserialized: AppConfig = toml::from_str(&serialized).unwrap();
    }
}

