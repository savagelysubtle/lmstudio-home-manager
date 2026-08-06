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
            .args([
                "/C",
                "fsutil",
                "reparsepoint",
                "query",
                &path.to_string_lossy(),
            ])
            .output()
            .context("Failed to check junction status")?;

        // If the command succeeds and mentions "Mount Point" or "Symbolic Link", it's a reparse point
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(output.status.success()
            && (stdout.contains("Mount Point") || stdout.contains("Symbolic Link")))
    }

    /// Create a junction point (Windows directory symbolic link)