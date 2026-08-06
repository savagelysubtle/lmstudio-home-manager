# LM Studio Home Manager

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Rust](https://img.shields.io/badge/rust-1.70+-blue.svg)](https://www.rust-lang.org)

**A utility to manage LM Studio's home directory location via environment variables and filesystem junctions/symlinks.**

## The Problem

[LM Studio](https://lmstudio.ai/) is a popular desktop application for running local LLMs. Unlike most developer tools, it **hardcodes its data directory** location and doesn't respect environment variables for configuration.

| Tool      | Configurable? | Environment Variable   |
|-----------|---------------|------------------------|
| Ollama    | ✅ Yes        | `OLLAMA_MODELS`        |
| Cargo     | ✅ Yes        | `CARGO_HOME`           |
| pip       | ✅ Yes        | `PIP_CACHE_DIR`        |
| uv        | ✅ Yes        | `UV_CACHE_DIR`         |
| **LM Studio** | ❌ **No** | *None*                |

LM Studio typically stores:

- **Binary / app**: `%LOCALAPPDATA%\Programs\LM Studio\LM Studio.exe`
- **Operational data** (settings, manifests, chats, etc.): `C:\Users\<You>\.lmstudio` or `C:\Users\<You>\.cache\lm-studio`
- **Models**: under those same folders (`models/`), which can be tens of GB each.[19][27]

### Why This Matters

1. **Disk space management**: LLM models are **massive** (7–70GB+ each). Users with small C: SSDs need to store them elsewhere.
2. **Multi-drive setups**: Many users have fast SSD (C:) for OS/apps and large HDD/SSD (D:, E:) for data.
3. **Session cache bloat**: LM Studio's `.session_cache` folder can easily grow to **100–300GB** without user awareness.

**Related GitHub issue**: [lmstudio-ai/lmstudio-bug-tracker #230](https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/230)[4]

## Solution

This tool provides a workaround by:

1. **Managing filesystem junctions** (Windows) or **symlinks** (Unix) to redirect LM Studio's data directory.
2. **Monitoring and cleaning up session cache** that can grow very large.
3. **Providing a launcher** that ensures proper setup before starting LM Studio.

On Windows, the tool uses `mklink /J` (directory junctions). On Unix, standard symbolic links are used.[44][1]

## Installation

### From Source (Recommended)

```bash
# Clone the repository
git clone https://github.com/savagelysubtle/lmstudio-home-manager.git
cd lmstudio-home-manager

# Build the release binary
cargo build --release

# The binary is at: target/release/lmstudio-home-manager.exe (Windows)
# Or: target/release/lmstudio-home-manager (Linux/macOS)
```

### Add to PATH

```powershell
# Windows (PowerShell) - Add to user PATH
$env:PATH += ";D:\Coding\LmStudioDev\target\release"

# To make permanent, add to your PowerShell profile:
notepad $PROFILE
# Add: $env:PATH += ";D:\path\to\lmstudio-home-manager\target\release"
```

## Quick Start

For a **Roaming AppData** privacy-focused layout on Windows:

```powershell
# 1. Set your preferred LM Studio data location
setx LM_STUDIO_HOME "C:\Users\<You>\AppData\Roaming\LM Studio\Home"

# 2. Run setup to migrate data and create the junction
lmstudio-home-manager setup

# 3. Check status
lmstudio-home-manager status

# 4. Launch LM Studio (ensures junction is valid first)
lmstudio-home-manager launch
```

For a **multi-drive / ProgramData** layout (e.g. large D: drive):

```powershell
setx LM_STUDIO_HOME "D:\ProgramData\LM Studio"
lmstudio-home-manager setup
```

> **Note:** `LM_STUDIO_HOME` and the `[paths.home]` setting define the *base* directory. You can also override `models` and `cache` separately (see Configuration below).

## Usage

### Setup Junction/Symlink

```bash
# Use the path from config/env var (LM_STUDIO_HOME)
lmstudio-home-manager setup

# Or specify a custom target
lmstudio-home-manager setup --target "E:\AI\LMStudio"
```

This will:

1. Detect LM Studio’s default data directory (`~/.lmstudio` or `~/.cache/lm-studio`).
2. Migrate its contents into your configured `home`.
3. Remove the original directory.
4. Create a junction/symlink so LM Studio continues to use the new location transparently.[1]

### Check Status

```bash
lmstudio-home-manager status
```

Status includes:

- Junction/symlink status and target.
- LM Studio installation location.
- Target directory size and subdirectory sizes (models, cache, etc.).
- Session cache size and age breakdown.
- Whether LM Studio is running.
- Effective paths for `home`, `models`, and `cache` (including overrides).

### Launch LM Studio

```bash
# Launch and return immediately
lmstudio-home-manager launch

# Launch and wait for exit
lmstudio-home-manager launch --wait
```

This:

- Verifies the junction/symlink is valid.
- Finds the LM Studio executable (or uses `lmstudio.executable_path` if set).
- Starts LM Studio, optionally waiting for it to exit.

### Cache Management

```bash
# Check cache size
lmstudio-home-manager cache-status

# Preview what would be cleaned (dry run)
lmstudio-home-manager cleanup-cache --dry-run

# Clean files older than 7 days (default)
lmstudio-home-manager cleanup-cache --force

# Clean files older than 3 days
lmstudio-home-manager cleanup-cache --force --older-than-days 3
```

The tool will show:

- Total cache size.
- Threshold (`session_cache_max_gb`).
- Files by age (today, last week, last month, older).
- Auto-cleanup status.

### Configuration

```bash
# View current config
lmstudio-home-manager config --show

# Edit config file
lmstudio-home-manager config --edit
```

### Uninstall

```bash
# Remove junction only (preserves data)
lmstudio-home-manager uninstall

# Remove junction AND all data (DANGEROUS!)
lmstudio-home-manager uninstall --remove-data
```

## Configuration

Configuration is stored in:

- **Windows**: `%APPDATA%\lmstudio-home-manager\lmstudio-home-manager\config.toml`
- **Linux/macOS**: `~/.config/lmstudio-home-manager/config.toml`

### Example Config (Windows, Roaming + models on D:)

```toml
[paths]
# Main LM Studio home directory (where data will actually be stored)
home   = "C:\\Users\\user\\AppData\\Roaming\\LM Studio\\Home"

# Optional: Override path for models only (e.g. large D: drive)
models = "D:\\SharedContent\\lm-studio\\models"

# Optional: Override path for session cache only
cache  = "C:\\Users\\user\\AppData\\Local\\Programs\\LM Studio\\.session_cache"

[cleanup]
# Maximum allowed size of session cache in GB
session_cache_max_gb = 50

# Automatically clean up when threshold exceeded
auto_cleanup = false

# Days after which old cache files can be deleted
cache_retention_days = 7

[lmstudio]
# These default paths are usually derived from your home directory.
# You shouldn't need to change them unless LM Studio is using a custom location.
default_paths = [
    "C:\\Users\\user\\.lmstudio",
    "C:\\Users\\user\\.cache\\lm-studio",
]

# Optional: Custom path to LM Studio executable (auto-detected if not set)
# executable_path = "C:\\Users\\user\\AppData\\Local\\Programs\\LM Studio\\LM Studio.exe"

[updates]
# Check for LM Studio version changes
check_lmstudio_version = true

# Automatically update junctions after LM Studio updates
auto_update_junctions = true
```

> **Important:**  
> - `[paths.home]` / `LM_STUDIO_HOME` define the *base* directory for LM Studio data.  
> - `[paths.models]` and `[paths.cache]` override where **this tool** looks for models and cache. They don’t by themselves move existing data; `setup` is the step that migrates and creates the junction.  
> - If you change `default_paths`, make sure they exactly match LM Studio’s real data location (e.g. `C:\Users\user\.cache\lm-studio`), including proper backslashes.

### Environment Variables

| Variable           | Description                                |
|--------------------|--------------------------------------------|
| `LM_STUDIO_HOME`   | Main data directory (overrides config)     |
| `LM_STUDIO_MODELS` | Models directory (optional override)       |
| `LM_STUDIO_CACHE`  | Session cache directory (optional override)|

When both env vars and config are present, env vars win for the corresponding path.

## How It Works

### Windows (Junctions)

On Windows, this tool creates **directory