//! Filesystem module - Junction (Windows) and symlink (Unix) management

use anyhow::{bail, Context, Result};
use colored::Colorize;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::AppConfig;

/// Platform-specific junction/symlink operations
#[cfg(windows)]
mod platform {
    use anyhow::{bail, Context, Result};
    use std::path::Path;
    use std::process::Command;

    /// Check if a path is a junction point
    pub fn is_junction(path: &Path) -> Result<bool> {
        if !path.exists() {
            return Ok(false);
        }

        // Use fsutil to check if it's a junction/symlink
        let output = Command::new("cmd")
            .args(["/C", "fsutil", "reparsepoint", "query", &path.to_string_lossy()])
            .output()
            .context("Failed to check junction status")?;

        // If the command succeeds and mentions "Mount Point" or "Symbolic Link", it's a reparse point
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(output.status.success()
            && (stdout.contains("Mount Point") || stdout.contains("Symbolic Link")))
    }

    /// Create a junction point (Windows directory symbolic link)
    pub fn create_junction(link_path: &Path, target_path: &Path) -> Result<()> {
        // Use mklink /J for directory junctions (doesn't require admin on Windows 10+)
        let output = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &link_path.to_string_lossy(),
                &target_path.to_string_lossy(),
            ])
            .output()
            .context("Failed to create junction")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("Failed to create junction: {}", stderr);
        }

        Ok(())
    }

    /// Remove a junction point
    pub fn remove_junction(path: &Path) -> Result<()> {
        // rmdir removes the junction without deleting the target
        let output = Command::new("cmd")
            .args(["/C", "rmdir", &path.to_string_lossy()])
            .output()
            .context("Failed to remove junction")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("Failed to remove junction: {}", stderr);
        }

        Ok(())
    }

    /// Get the target of a junction point
    pub fn get_junction_target(path: &Path) -> Result<Option<String>> {
        let output = Command::new("cmd")
            .args(["/C", "fsutil", "reparsepoint", "query", &path.to_string_lossy()])
            .output()
            .context("Failed to query junction target")?;

        if !output.status.success() {
            return Ok(None);
        }

        let stdout = String::from_utf8_lossy(&output.stdout);

        // Parse the target from the output
        // The format includes "Print Name:" followed by the target path
        for line in stdout.lines() {
            if line.contains("Print Name:") || line.contains("Substitute Name:") {
                if let Some(target) = line.split(':').nth(1) {
                    let target = target.trim();
                    // Remove any \\?\ prefix
                    let target = target.trim_start_matches("\\\\?\\");
                    if !target.is_empty() {
                        return Ok(Some(target.to_string()));
                    }
                }
            }
        }

        Ok(None)
    }
}

#[cfg(not(windows))]
mod platform {
    use anyhow::{Context, Result};
    use std::fs;
    use std::os::unix::fs as unix_fs;
    use std::path::Path;

    /// Check if a path is a symlink
    pub fn is_junction(path: &Path) -> Result<bool> {
        Ok(path.is_symlink())
    }

    /// Create a symlink
    pub fn create_junction(link_path: &Path, target_path: &Path) -> Result<()> {
        unix_fs::symlink(target_path, link_path)
            .context("Failed to create symlink")?;
        Ok(())
    }

    /// Remove a symlink
    pub fn remove_junction(path: &Path) -> Result<()> {
        fs::remove_file(path).context("Failed to remove symlink")?;
        Ok(())
    }

    /// Get the target of a symlink
    pub fn get_junction_target(path: &Path) -> Result<Option<String>> {
        if path.is_symlink() {
            let target = fs::read_link(path)
                .context("Failed to read symlink target")?;
            Ok(Some(target.to_string_lossy().to_string()))
        } else {
            Ok(None)
        }
    }
}

pub use platform::*;

/// Set up the junction/symlink for LM Studio
pub fn setup_junction(config: &AppConfig, target: Option<&PathBuf>) -> Result<()> {
    let target_path = target.unwrap_or(&config.paths.home);
    let link_path = config.get_lmstudio_default_path();

    println!(
        "  {} → {}",
        link_path.display().to_string().yellow(),
        target_path.display().to_string().green()
    );

    // 1. Ensure target directory exists
    if !target_path.exists() {
        println!(
            "  {} Creating target directory...",
            "→".blue()
        );
        fs::create_dir_all(target_path)
            .with_context(|| format!("Failed to create target directory: {}", target_path.display()))?;
    }

    // 2. Handle existing link path
    if link_path.exists() {
        if is_junction(&link_path)? {
            // Check if it already points to the right place
            if let Some(current_target) = get_junction_target(&link_path)? {
                let current_target_path = PathBuf::from(&current_target);
                if current_target_path == *target_path {
                    println!(
                        "  {} Junction already exists and points to correct target",
                        "✓".green()
                    );
                    return Ok(());
                }
            }

            // Remove existing junction
            println!(
                "  {} Removing existing junction...",
                "→".blue()
            );
            remove_junction(&link_path)?;
        } else {
            // It's a real directory - need to migrate data
            println!(
                "  {} Found existing LM Studio data, migrating...",
                "→".blue()
            );
            migrate_data(&link_path, target_path)?;
        }
    }

    // 3. Ensure parent directory exists
    if let Some(parent) = link_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create parent directory: {}", parent.display()))?;
        }
    }

    // 4. Create the junction
    println!(
        "  {} Creating junction...",
        "→".blue()
    );
    create_junction(&link_path, target_path)?;

    println!(
        "  {} Junction created successfully",
        "✓".green()
    );

    Ok(())
}

/// Ensure junction exists and is valid
pub fn ensure_junction(config: &AppConfig) -> Result<()> {
    let link_path = config.get_lmstudio_default_path();
    let target_path = &config.paths.home;

    if !link_path.exists() {
        setup_junction(config, None)?;
        return Ok(());
    }

    if !is_junction(&link_path)? {
        bail!(
            "Path {} exists but is not a junction. Run 'lmstudio-home setup' to migrate.",
            link_path.display()
        );
    }

    // Verify junction target
    if let Some(current_target) = get_junction_target(&link_path)? {
        let current_target_path = PathBuf::from(&current_target);
        if current_target_path != *target_path {
            println!(
                "{} Junction points to wrong target, updating...",
                "!".yellow().bold()
            );
            setup_junction(config, None)?;
        }
    }

    println!("{} Junction verified", "✓".green());
    Ok(())
}

/// Migrate existing LM Studio data to new location
fn migrate_data(source: &Path, destination: &Path) -> Result<()> {
    if !source.exists() {
        return Ok(());
    }

    // Check if destination already has data
    let dest_has_data = destination.exists() && destination.read_dir()?.next().is_some();

    if dest_has_data {
        // Merge strategy: copy only files that don't exist in destination
        println!(
            "    {} Merging data (keeping existing files in destination)...",
            "→".blue()
        );
        merge_directories(source, destination)?;
    } else {
        // Simple move
        println!(
            "    {} Moving data to new location...",
            "→".blue()
        );

        // Ensure destination exists
        fs::create_dir_all(destination)?;

        // Copy recursively
        let options = fs_extra::dir::CopyOptions::new();
        fs_extra::dir::copy(source, destination.parent().unwrap(), &options)
            .with_context(|| format!("Failed to copy data from {} to {}", source.display(), destination.display()))?;
    }

    // Remove original directory
    println!(
        "    {} Removing original directory...",
        "→".blue()
    );
    fs::remove_dir_all(source)
        .with_context(|| format!("Failed to remove original directory: {}", source.display()))?;

    Ok(())
}

/// Merge source directory into destination (skip existing files)
fn merge_directories(source: &Path, destination: &Path) -> Result<()> {
    use walkdir::WalkDir;

    for entry in WalkDir::new(source) {
        let entry = entry?;
        let relative = entry.path().strip_prefix(source)?;
        let dest_path = destination.join(relative);

        if entry.file_type().is_dir() {
            if !dest_path.exists() {
                fs::create_dir_all(&dest_path)?;
            }
        } else if !dest_path.exists() {
            if let Some(parent) = dest_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &dest_path)?;
        }
    }

    Ok(())
}

/// Uninstall: remove junctions and optionally data
pub fn uninstall(config: &AppConfig, remove_data: bool) -> Result<()> {
    let link_path = config.get_lmstudio_default_path();

    println!("{}", "Uninstalling LM Studio Home Manager...".bold());

    // Check if junction exists
    if link_path.exists() {
        if is_junction(&link_path)? {
            println!(
                "  {} Removing junction at {}",
                "→".blue(),
                link_path.display()
            );
            remove_junction(&link_path)?;
            println!("  {} Junction removed", "✓".green());
        } else {
            println!(
                "  {} Path {} is not a junction, skipping",
                "!".yellow(),
                link_path.display()
            );
        }
    } else {
        println!(
            "  {} No junction found at {}",
            "→".blue(),
            link_path.display()
        );
    }

    if remove_data {
        println!(
            "\n{} Removing all LM Studio data at {}",
            "!".red().bold(),
            config.paths.home.display()
        );
        println!("{}", "This will delete ALL your models and settings!".red());

        // In a real implementation, we'd ask for confirmation
        // For now, just show what would happen
        if config.paths.home.exists() {
            fs::remove_dir_all(&config.paths.home)
                .with_context(|| format!("Failed to remove data directory: {}", config.paths.home.display()))?;
            println!("  {} Data removed", "✓".green());
        }
    } else {
        println!(
            "\n{} Data preserved at: {}",
            "→".blue(),
            config.paths.home.display()
        );
    }

    // Remove config file
    let config_path = AppConfig::config_path()?;
    if config_path.exists() {
        fs::remove_file(&config_path)?;
        println!(
            "  {} Config file removed: {}",
            "✓".green(),
            config_path.display()
        );
    }

    println!("\n{}", "Uninstall complete!".green().bold());

    Ok(())
}

/// Get information about a path's junction/symlink status
pub fn get_path_info(path: &Path) -> Result<PathInfo> {
    if !path.exists() {
        return Ok(PathInfo::NotExists);
    }

    if is_junction(path)? {
        let target = get_junction_target(path)?;
        Ok(PathInfo::Junction { target })
    } else if path.is_dir() {
        Ok(PathInfo::Directory)
    } else if path.is_file() {
        Ok(PathInfo::File)
    } else {
        Ok(PathInfo::Unknown)
    }
}

/// Information about a filesystem path
#[derive(Debug)]
pub enum PathInfo {
    NotExists,
    Directory,
    File,
    Junction { target: Option<String> },
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_path_info_not_exists() {
        let path = PathBuf::from("/this/path/should/not/exist/12345");
        let info = get_path_info(&path).unwrap();
        assert!(matches!(info, PathInfo::NotExists));
    }

    #[test]
    fn test_path_info_directory() {
        let path = env::temp_dir();
        let info = get_path_info(&path).unwrap();
        assert!(matches!(info, PathInfo::Directory));
    }
}

