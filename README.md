<div align="center">
  <h1>Dazi (打字记)</h1>
  <p>A minimalist, silent, 100% offline daily keystroke tracker built with <strong>Rust</strong> and <a href="https://github.com/DEEIX-AI/cpui"><strong>CPUI</strong></a>.</p>
  <p>
    <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a>
  </p>
  <p>
    <a href="https://github.com/fensu/dazi/actions/workflows/release.yml"><img src="https://github.com/fensu/dazi/actions/workflows/release.yml/badge.svg" alt="Build & Release"></a>
    <img src="https://img.shields.io/badge/network-0%20connections-16a34a" alt="Zero Network">
    <img src="https://img.shields.io/badge/tray%20private%20RAM-2.2%20MB-2563eb" alt="Memory 2.2 MB">
    <img src="https://img.shields.io/badge/i18n-ZH%20%7C%20EN%20%7C%20JA%20%7C%20KO-7c3aed" alt="i18n">
  </p>
</div>

<p align="center">
  <img src="docs/images/en_overview_light.png" width="49%" alt="Overview & Annual Heatmap (Light)">
  <img src="docs/images/zh_overview_dark.png" width="49%" alt="Overview & Annual Heatmap (Dark)">
</p>

<p align="center">
  <img src="docs/images/en_keyboard_dark.png" width="49%" alt="Full Keyboard Heatmap (Dark)">
  <img src="docs/images/zh_shortcuts_light.png" width="49%" alt="Shortcuts & Top Apps">
</p>

## Why Dazi?

Dazi quietly records how you spend your time on the keyboard — with **zero GPU context**, **zero network calls**, and **~2.2 MB private RAM** while sitting silently in your system tray.

- **Annual Contribution Heatmap**: GitHub-style 53×7 daily calendar heatmap with 4 color palettes (Emerald, Ocean, Amber, Violet). Hover any day to preview; click any day to inspect its 24-hour breakdown.
- **24-Hour Activity Chart**: See which hours of the day you type the most, distinct active typing minutes, earliest-to-latest active span (`09:00 → 21:53`), and peak typing speed (KPM).
- **Full Keyboard Heatmap & A–Z Frequency**: Proportional 75% ANSI keyboard with log-scaled keycap heat colors, A–Z frequency chart (alphabetical or sorted), Top 10 keys, category breakdown, and Left/Right hand balance.
- **Shortcut & Foreground App Stats**: Automatically tracks `Ctrl+C` / `Cmd+C`, `Ctrl+V`, `Ctrl+Z`, `Ctrl+S`, `Alt+Tab`, etc., plus optional foreground app names on **Windows & macOS** (never window titles) and an **App Blacklist** to ignore games (`cs2.exe`, `GenshinImpact.exe`, etc.).
- **Year in Review, CSV & Annual Poster PNG**: Monthly trend, weekday vs. weekend rhythm, longest streak, estimated finger travel distance, A4 page equivalent, CSV export, and **one-click 2x Retina Annual Poster PNG export**.
- **Conflict-Free Multi-Device Sync**: Point the data folder to OneDrive / iCloud / Syncthing via native folder picker; each computer writes `<year>-<device>.json` independently and merges automatically on load.
- **Gentle Wrist-Rest Reminder**: Optional (off by default) silent OS notification via `cpui-notify` after sustained continuous typing.
- **Built-in i18n (4 Languages)**: Switch instantly in Settings between **简体中文**, **English**, **日本語**, and **한국어** (window title, charts, and system tray menu all update live).
- **Manual Version Update & About**: Opt-in "Check for Updates" in Settings queries GitHub Releases only when clicked (downloads matching OS package or opens the release page), alongside an About & User Rights card (MIT License).
- **Silent Background & Login Autostart**: Single-instance tray app with native `.ico`/`.icns` icons. Closing the window hides it to the tray; toggle anytime with **`Ctrl+Alt+K`**. One-click silent launch at login (`--silent`).

<p align="center">
  <img src="docs/images/zh_year_light.png" width="49%" alt="Year in Review">
  <img src="docs/images/zh_poster_dark.png" width="49%" alt="Exported Annual Poster PNG">
</p>

## Privacy & Zero-Network Guarantee

Dazi is **100% local and offline** by default:
- Contains **no background HTTP client, telemetry, analytics, or auto-updater**. (Only clicking the manual **Check for Updates** button in Settings queries GitHub Releases via the OS `curl` command.)
- Runtime verification confirms **0 TCP connections** and **0 UDP endpoints**.
- **Never records typed text, sentences, passwords, or window titles** — only aggregate numeric counters stored locally as plain JSON:
  - Windows: `%LOCALAPPDATA%\dazi\data\<year>.json`
  - macOS: `~/Library/Application Support/dazi/data/<year>.json`
  - Linux: `~/.local/share/dazi/data/<year>.json`

## Footprint & Memory Benchmark

Measured on Windows 11 x64 (`target/release/dazi.exe`, compiled with Rust 1.96 + CPUI 0.4.3):

| Mode | Working Set | Private Memory | GPU Usage | TCP / UDP Sockets | Binary Size |
|---|---:|---:|---:|---:|---:|
| **Silent Tray (`--silent`)** | **12.43 MB** | **2.22 MB** | 0% (CPU) | **0 / 0** | 5.62 MB |
| **Dashboard Open (980×720)** | **22.95 MB** | **4.11 MB** | 0% (CPU) | **0 / 0** | 5.62 MB |

## Download & Installation

Prebuilt binaries for **Windows (`.exe` / `.zip`)**, **macOS Apple Silicon & Intel (`.dmg` / `.tar.gz`)**, and **Linux (`.tar.gz`)** are built automatically via GitHub Actions and attached to [Releases](https://github.com/fensu/dazi/releases).

### Permissions & Autostart Notes

- **Windows**: No administrator/UAC permission required. Global keystroke tracking (`WH_KEYBOARD_LL`) and silent startup (`HKCU\...\Run` with `--silent`) work out of the box for standard user accounts.
- **macOS**: Uses a listen-only `CGEventTap`. On first launch, grant permission in **System Settings → Privacy & Security → Input Monitoring** (or Accessibility). Silent login autostart uses `~/Library/LaunchAgents/io.dazi.keytracker.plist`.
- **Linux**: Supports **native Wayland** (GNOME, KDE, Hyprland, Sway) via `/dev/input/event*` (`evdev`) when your user is in the `input` group (`sudo usermod -aG input $USER` and re-login), and automatically falls back to X11/XWayland (`x11rb`) with zero permissions required. Silent login autostart uses `~/.config/autostart/dazi.desktop`.

## Build from Source

Requires Rust 1.89+ (Edition 2024):

```bash
# Run in development mode
cargo run

# Build optimized release binary
cargo build --release

# Run silently in the system tray
./target/release/dazi --silent
```

## Acknowledgements & Community

- [LINUX DO](https://linux.do) — Thanks to the LINUX DO community for inspiration and support.
- [CPUI](https://github.com/DEEIX-AI/cpui) — Lightweight CPU-rendered native UI framework for Rust.

## License

Licensed under the [MIT License](LICENSE).

