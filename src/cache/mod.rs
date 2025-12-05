//! Cache management module - Session cache monitoring and cleanup

use anyhow::Result;
use bytesize::ByteSize;
use colored::Colorize;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};
use walkdir::WalkDir;

use crate::config::AppConfig;

/// Information about the session cache
#[derive(Debug)]
pub struct CacheInfo {
    /// Total size in bytes
    pub total_size: u64,
    /// Number of files
    pub file_count: usize,
    /// Number of directories
    pub dir_count: usize,
    /// Oldest file timestamp
    pub oldest_file: Option<SystemTime>,
    /// Newest file timestamp
    pub newest_file: Option<SystemTime>,
    /// Files by age category
    pub files_by_age: AgeBreakdown,
}

/// Breakdown of files by age
#[derive(Debug, Default)]
pub struct AgeBreakdown {
    /// Files from today
    pub today: usize,
    /// Files from the last week
    pub week: usize,
    /// Files from the last month
    pub month: usize,
    /// Files older than a month
    pub older: usize,
}

impl CacheInfo {
    /// Analyze a cache directory
    pub fn analyze(cache_path: &PathBuf) -> Result<Self> {
        let mut total_size = 0u64;
        let mut file_count = 0usize;
        let mut dir_count = 0usize;
        let mut oldest_file: Option<SystemTime> = None;
        let mut newest_file: Option<SystemTime> = None;
        let mut files_by_age = AgeBreakdown::default();

        let now = SystemTime::now();
        let day = Duration::from_secs(24 * 60 * 60);
        let week = Duration::from_secs(7 * 24 * 60 * 60);
        let month = Duration::from_secs(30 * 24 * 60 * 60);

        for entry in WalkDir::new(cache_path)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file() {
                file_count += 1;
                if let Ok(metadata) = entry.metadata() {
                    total_size += metadata.len();

                    if let Ok(modified) = metadata.modified() {
                        // Track oldest/newest
                        match &oldest_file {
                            None => oldest_file = Some(modified),
                            Some(oldest) if modified < *oldest => oldest_file = Some(modified),
                            _ => {}
                        }
                        match &newest_file {
                            None => newest_file = Some(modified),
                            Some(newest) if modified > *newest => newest_file = Some(modified),
                            _ => {}
                        }

                        // Categorize by age
                        if let Ok(age) = now.duration_since(modified) {
                            if age < day {
                                files_by_age.today += 1;
                            } else if age < week {
                                files_by_age.week += 1;
                            } else if age < month {
                                files_by_age.month += 1;
                            } else {
                                files_by_age.older += 1;
                            }
                        }
                    }
                }
            } else if entry.file_type().is_dir() && entry.path() != cache_path {
                dir_count += 1;
            }
        }

        Ok(Self {
            total_size,
            file_count,
            dir_count,
            oldest_file,
            newest_file,
            files_by_age,
        })
    }
}

/// Show cache status
pub fn show_status(config: &AppConfig) -> Result<()> {
    let cache_path = config.get_session_cache_path();

    println!("{}", "Session Cache Status".bold().underline());
    println!();

    println!(
        "  Cache path: {}",
        cache_path.display().to_string().cyan()
    );

    if !cache_path.exists() {
        println!(
            "  {} Cache directory does not exist",
            "→".blue()
        );
        return Ok(());
    }

    let info = CacheInfo::analyze(&cache_path)?;

    // Total size with color coding
    let size_str = ByteSize(info.total_size).to_string();
    let threshold_bytes = config.cleanup.session_cache_max_gb * 1024 * 1024 * 1024;

    let colored_size = if info.total_size > threshold_bytes {
        size_str.red().bold()
    } else if info.total_size > threshold_bytes / 2 {
        size_str.yellow()
    } else {
        size_str.green()
    };

    println!();
    println!("  Total size: {}", colored_size);
    println!(
        "  Threshold:  {} {}",
        ByteSize(threshold_bytes).to_string().dimmed(),
        format!("({}GB)", config.cleanup.session_cache_max_gb).dimmed()
    );

    // Warning if over threshold
    if info.total_size > threshold_bytes {
        println!();
        println!(
            "  {} Cache size exceeds threshold!",
            "!".red().bold()
        );
        println!(
            "  {} Run 'lmstudio-home cleanup-cache' to free up space",
            "→".blue()
        );
    }

    println!();
    println!("  {} files in {} directories", info.file_count, info.dir_count);

    // Age breakdown
    println!();
    println!("{}", "  Files by age:".yellow());
    println!("    Today:       {}", info.files_by_age.today);
    println!("    Last week:   {}", info.files_by_age.week);
    println!("    Last month:  {}", info.files_by_age.month);
    println!(
        "    Older:       {}",
        if info.files_by_age.older > 0 {
            info.files_by_age.older.to_string().yellow().to_string()
        } else {
            info.files_by_age.older.to_string()
        }
    );

    // Time range
    if let (Some(oldest), Some(newest)) = (info.oldest_file, info.newest_file) {
        if let (Ok(oldest_ago), Ok(newest_ago)) = (
            SystemTime::now().duration_since(oldest),
            SystemTime::now().duration_since(newest),
        ) {
            println!();
            println!(
                "  Oldest file: {}",
                format_duration(oldest_ago).dimmed()
            );
            println!(
                "  Newest file: {}",
                format_duration(newest_ago).dimmed()
            );
        }
    }

    // Auto-cleanup status
    println!();
    if config.cleanup.auto_cleanup {
        println!(
            "  {} Auto-cleanup is enabled",
            "✓".green()
        );
        println!(
            "    Retention: {} days",
            config.cleanup.cache_retention_days
        );
    } else {
        println!(
            "  {} Auto-cleanup is disabled",
            "○".dimmed()
        );
    }

    Ok(())
}

/// Format a duration in human-readable form
fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    if secs < 60 {
        format!("{} seconds ago", secs)
    } else if secs < 3600 {
        format!("{} minutes ago", secs / 60)
    } else if secs < 86400 {
        format!("{} hours ago", secs / 3600)
    } else {
        format!("{} days ago", secs / 86400)
    }
}

/// Clean up old cache files
pub fn cleanup(config: &AppConfig, dry_run: bool, force: bool, older_than_days: u32) -> Result<()> {
    let cache_path = config.get_session_cache_path();

    println!("{}", "Session Cache Cleanup".bold().underline());
    println!();

    if !cache_path.exists() {
        println!(
            "  {} Cache directory does not exist: {}",
            "→".blue(),
            cache_path.display()
        );
        return Ok(());
    }

    let cutoff = SystemTime::now() - Duration::from_secs(older_than_days as u64 * 24 * 60 * 60);

    println!(
        "  Cleaning files older than {} days",
        older_than_days.to_string().cyan()
    );

    if dry_run {
        println!("  {} Dry run - no files will be deleted", "→".yellow());
    }

    println!();

    let mut files_to_delete = Vec::new();
    let mut total_size = 0u64;

    // Find files to delete
    for entry in WalkDir::new(&cache_path)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            if let Ok(metadata) = entry.metadata() {
                if let Ok(modified) = metadata.modified() {
                    if modified < cutoff {
                        total_size += metadata.len();
                        files_to_delete.push((entry.path().to_path_buf(), metadata.len()));
                    }
                }
            }
        }
    }

    if files_to_delete.is_empty() {
        println!(
            "  {} No files older than {} days found",
            "✓".green(),
            older_than_days
        );
        return Ok(());
    }

    println!(
        "  Found {} files ({}) to delete",
        files_to_delete.len().to_string().yellow(),
        ByteSize(total_size).to_string().yellow()
    );

    // Confirmation (unless force or dry_run)
    if !force && !dry_run {
        println!();
        println!(
            "  {} Use --force to confirm deletion, or --dry-run to preview",
            "!".yellow()
        );
        return Ok(());
    }

    if dry_run {
        // Show what would be deleted (limited to first 10)
        println!();
        println!("  Would delete:");
        for (path, size) in files_to_delete.iter().take(10) {
            println!(
                "    {} ({})",
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "?".to_string())
                    .dimmed(),
                ByteSize(*size).to_string().dimmed()
            );
        }
        if files_to_delete.len() > 10 {
            println!(
                "    ... and {} more files",
                files_to_delete.len() - 10
            );
        }
        return Ok(());
    }

    // Actually delete files
    println!();
    let mut deleted_count = 0;
    let mut deleted_size = 0u64;
    let mut error_count = 0;

    for (path, size) in &files_to_delete {
        match fs::remove_file(path) {
            Ok(()) => {
                deleted_count += 1;
                deleted_size += size;
            }
            Err(e) => {
                tracing::warn!("Failed to delete {}: {}", path.display(), e);
                error_count += 1;
            }
        }
    }

    // Clean up empty directories
    cleanup_empty_dirs(&cache_path)?;

    println!(
        "  {} Deleted {} files ({})",
        "✓".green(),
        deleted_count.to_string().green(),
        ByteSize(deleted_size).to_string().green()
    );

    if error_count > 0 {
        println!(
            "  {} Failed to delete {} files",
            "!".yellow(),
            error_count
        );
    }

    Ok(())
}

/// Remove empty directories after cleanup
fn cleanup_empty_dirs(path: &PathBuf) -> Result<()> {
    // Walk bottom-up to remove empty directories
    let mut dirs: Vec<PathBuf> = WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_dir())
        .map(|e| e.path().to_path_buf())
        .collect();

    // Sort by depth (deepest first)
    dirs.sort_by(|a, b| b.components().count().cmp(&a.components().count()));

    for dir in dirs {
        if dir != *path {
            // Don't remove the root cache directory
            if let Ok(mut entries) = dir.read_dir() {
                if entries.next().is_none() {
                    // Directory is empty
                    let _ = fs::remove_dir(&dir);
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_duration() {
        assert!(format_duration(Duration::from_secs(30)).contains("seconds"));
        assert!(format_duration(Duration::from_secs(120)).contains("minutes"));
        assert!(format_duration(Duration::from_secs(7200)).contains("hours"));
        assert!(format_duration(Duration::from_secs(172800)).contains("days"));
    }
}

