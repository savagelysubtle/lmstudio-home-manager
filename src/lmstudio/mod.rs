//! LM Studio detection and launcher module

use anyhow::{bail, Context, Result};
use bytesize::ByteSize;
use colored::Colorize;
use std::path::PathBuf;
use std::process::Command;
use sysinfo::System;

use crate::config::AppConfig;
use crate::fs::{get_path_info, PathInfo};

/// Common LM Studio installation paths on Windows
#[cfg(windows)]
const LMSTUDIO_PATHS: &[&str] = &[
    "%LOCALAPPDATA%\\Programs\\LM Studio\\LM Studio.exe",
    "%PROGRAMFILES%\\LM Studio\\LM Studio.exe",
    "%USERPROFILE%\\AppData\\Local\\Programs\\LM Studio\\LM Studio.exe",
];

/// Common LM Studio installation paths on macOS
#[cfg(target_os = "macos")]
const LMSTUDIO_PATHS: &[&str] = &[
    "/Applications/LM Studio.app/Contents/MacOS/LM Studio",
    "~/Applications/LM Studio.app/Contents/MacOS/LM Studio",
];

/// Common LM Studio installation paths on Linux
#[cfg(target_os = "linux")]
const LMSTUDIO_PATHS: &[&str] = &[
    "/usr/bin/lmstudio",
    "/opt/lmstudio/lmstudio",
    "~/.local/bin/lmstudio",
    "/usr/local/bin/lmstudio",
];

/// Find LM Studio executable
pub fn find_lmstudio(config: &AppConfig) -> Result<PathBuf> {
    // First check config override
    if let Some(ref exe_path) = config.lmstudio.executable_path {
        if exe_path.exists() {
            return Ok(exe_path.clone());
        }
    }

    // Try common installation paths
    for path_pattern in LMSTUDIO_PATHS {
        let expanded = expand_path(path_pattern);
        if expanded.exists() {
            return Ok(expanded);
        }
    }

    // On Windows, try to find via registry or Start Menu
    #[cfg(windows)]
    {
        if let Some(path) = find_lmstudio_windows() {
            return Ok(path);
        }
    }

    bail!(
        "Could not find LM Studio installation. Please install LM Studio or set \
        'executable_path' in config.\n\
        Download from: https://lmstudio.ai/"
    );
}

/// Expand environment variables and ~ in path
fn expand_path(path: &str) -> PathBuf {
    let mut result = path.to_string();

    // Expand ~ to home directory
    if result.starts_with('~') {
        if let Some(home) = dirs::home_dir() {
            result = result.replacen('~', &home.to_string_lossy(), 1);
        }
    }

    // Expand environment variables
    #[cfg(windows)]
    {
        // Windows-style: %VAR%
        while let Some(start) = result.find('%') {
            if let Some(end) = result[start + 1..].find('%') {
                let var_name = &result[start + 1..start + 1 + end];
                if let Ok(value) = std::env::var(var_name) {
                    result = result.replace(&format!("%{}%", var_name), &value);
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }

    #[cfg(not(windows))]
    {
        // Unix-style: $VAR or ${VAR}
        result = shellexpand::env(&result)
            .unwrap_or(std::borrow::Cow::Borrowed(&result))
            .to_string();
    }

    PathBuf::from(result)
}

/// Windows-specific LM Studio finder
#[cfg(windows)]
fn find_lmstudio_windows() -> Option<PathBuf> {
    // Check common Windows locations
    let local_appdata = std::env::var("LOCALAPPDATA").ok()?;
    let candidate = PathBuf::from(&local_appdata)
        .join("Programs")
        .join("LM Studio")
        .join("LM Studio.exe");

    if candidate.exists() {
        return Some(candidate);
    }

    // Try to find via Windows search
    let output = Command::new("where")
        .arg("LM Studio.exe")
        .output()
        .ok()?;

    if output.status.success() {
        let path = String::from_utf8_lossy(&output.stdout);
        let first_line = path.lines().next()?;
        let candidate = PathBuf::from(first_line.trim());
        if candidate.exists() {
            return Some(candidate);
        }
    }

    None
}

/// Check if LM Studio is currently running
pub fn is_lmstudio_running() -> bool {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    for process in sys.processes().values() {
        let name = process.name().to_string_lossy().to_lowercase();
        if name.contains("lm studio") || name.contains("lmstudio") {
            return true;
        }
    }

    false
}

/// Launch LM Studio
pub fn launch(config: &AppConfig, wait: bool) -> Result<()> {
    let exe_path = find_lmstudio(config)?;

    println!(
        "  {} Found LM Studio at: {}",
        "✓".green(),
        exe_path.display()
    );

    if is_lmstudio_running() {
        println!(
            "  {} LM Studio is already running",
            "!".yellow()
        );
        return Ok(());
    }

    let mut cmd = Command::new(&exe_path);

    if wait {
        // Run and wait for exit
        let status = cmd
            .status()
            .with_context(|| format!("Failed to launch LM Studio: {}", exe_path.display()))?;

        if !status.success() {
            println!(
                "  {} LM Studio exited with code: {}",
                "!".yellow(),
                status.code().unwrap_or(-1)
            );
        }
    } else {
        // Spawn detached
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x00000008;
            cmd.creation_flags(DETACHED_PROCESS);
        }

        cmd.spawn()
            .with_context(|| format!("Failed to launch LM Studio: {}", exe_path.display()))?;

        println!(
            "  {} LM Studio launched",
            "✓".green()
        );
    }

    Ok(())
}

/// Show detailed status information
pub fn show_status(config: &AppConfig) -> Result<()> {
    println!("{}", "LM Studio Home Manager Status".bold().underline());
    println!();

    // Junction status
    println!("{}", "Junction/Symlink Status:".yellow().bold());
    let link_path = config.get_lmstudio_default_path();
    let target_path = &config.paths.home;

    match get_path_info(&link_path)? {
        PathInfo::NotExists => {
            println!(
                "  {} Default path: {} {}",
                "✗".red(),
                link_path.display(),
                "(does not exist)".dimmed()
            );
            println!(
                "    {} Run 'lmstudio-home setup' to create junction",
                "→".blue()
            );
        }
        PathInfo::Junction { target } => {
            println!(
                "  {} Junction exists: {}",
                "✓".green(),
                link_path.display()
            );
            if let Some(ref t) = target {
                println!("    {} Target: {}", "→".blue(), t.cyan());

                let target_matches = PathBuf::from(t) == *target_path;
                if target_matches {
                    println!(
                        "    {} Target matches config",
                        "✓".green()
                    );
                } else {
                    println!(
                        "    {} Target does NOT match config!",
                        "!".yellow()
                    );
                    println!(
                        "      Expected: {}",
                        target_path.display().to_string().cyan()
                    );
                }
            }
        }
        PathInfo::Directory => {
            println!(
                "  {} Path exists but is NOT a junction: {}",
                "!".yellow(),
                link_path.display()
            );
            println!(
                "    {} Run 'lmstudio-home setup' to migrate and create junction",
                "→".blue()
            );
        }
        _ => {
            println!(
                "  {} Unexpected path type: {}",
                "?".yellow(),
                link_path.display()
            );
        }
    }
    println!();

    // Target directory status
    println!("{}", "Target Directory:".yellow().bold());
    println!("  Path: {}", target_path.display().to_string().cyan());

    if target_path.exists() {
        println!("  {} Exists", "✓".green());

        // Calculate size
        if let Ok(size) = calculate_directory_size(target_path) {
            println!(
                "  Total size: {}",
                ByteSize(size).to_string().cyan()
            );
        }

        // Show subdirectory sizes
        show_subdirectory_sizes(target_path)?;
    } else {
        println!("  {} Does not exist", "✗".red());
    }
    println!();

    // Effective models/cache paths
    println!("{}", "Paths:".yellow().bold());
    println!(
        "  Models path: {}",
        config.get_models_path().display().to_string().cyan()
    );
    println!(
        "  Cache path:  {}",
        config.get_session_cache_path().display().to_string().cyan()
    );
    println!();
        
    // LM Studio installation
    println!("{}", "LM Studio Installation:".yellow().bold());
    match find_lmstudio(config) {
        Ok(exe_path) => {
            println!(
                "  {} Found at: {}",
                "✓".green(),
                exe_path.display()
            );
        }
        Err(_) => {
            println!("  {} LM Studio not found", "✗".red());
        }
    }

    // Running status
    if is_lmstudio_running() {
        println!("  {} LM Studio is currently running", "●".green());
    } else {
        println!("  {} LM Studio is not running", "○".dimmed());
    }
    println!();

    // Environment variables
    println!("{}", "Environment Variables:".yellow().bold());
    print_env_var("LM_STUDIO_HOME");
    print_env_var("LM_STUDIO_MODELS");
    print_env_var("LM_STUDIO_CACHE");
    println!();

    // Config file location
    let config_path = AppConfig::config_path()?;
    println!("{}", "Configuration:".yellow().bold());
    println!(
        "  Config file: {}",
        config_path.display().to_string().dimmed()
    );

    Ok(())
}

/// Print an environment variable's value
fn print_env_var(name: &str) {
    match std::env::var(name) {
        Ok(value) => println!("  {} = {}", name.cyan(), value.green()),
        Err(_) => println!("  {} {}", name.dimmed(), "(not set)".dimmed()),
    }
}

/// Calculate total size of a directory
fn calculate_directory_size(path: &PathBuf) -> Result<u64> {
    use walkdir::WalkDir;

    let mut total = 0u64;
    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            total += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }

    Ok(total)
}

/// Show sizes of important subdirectories
fn show_subdirectory_sizes(path: &PathBuf) -> Result<()> {
    let subdirs = ["models", ".session_cache", "cache", "logs", "user-data"];

    for subdir in subdirs {
        let subdir_path = path.join(subdir);
        if subdir_path.exists() {
            if let Ok(size) = calculate_directory_size(&subdir_path) {
                let size_str = ByteSize(size).to_string();
                let color_size = if size > 10 * 1024 * 1024 * 1024 {
                    // > 10GB
                    size_str.red()
                } else if size > 1024 * 1024 * 1024 {
                    // > 1GB
                    size_str.yellow()
                } else {
                    size_str.normal()
                };
                println!("    {}: {}", subdir.dimmed(), color_size);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expand_path_home() {
        let path = "~/test/path";
        let expanded = expand_path(path);
        assert!(!expanded.to_string_lossy().contains('~'));
    }

    #[test]
    fn test_is_lmstudio_running() {
        // This should not panic
        let _ = is_lmstudio_running();
    }
}

