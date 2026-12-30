# SmoothWin

SmoothWin is a distribution of [Smooth](https://github.com/fursonek/smooth) (`v0.7.1`) for Windows 11 paired with an interactive per-user GUI installer, self-contained portable mode, live wallpaper-theme synchronization, and six zero-conflict native companion tools from [WinRust](https://github.com/HuhDept/WinRust).

> Upstream Smooth documentation lives untouched in [README.md](README.md) and [CHANGELOG.md](CHANGELOG.md). SmoothWin-specific release notes live in [CHANGELOG.smoothwin.md](CHANGELOG.smoothwin.md), and architecture details live in [docs/SMOOTHWIN.md](docs/SMOOTHWIN.md).

## Quick Start

### Option 1 — Interactive Installer (Recommended)

1. Download **`Smooth-Setup-0.7.1-x64.exe`** from [Releases](https://github.com/sshihabb007/SmoothWin/releases/latest).
2. Run it — no administrator rights or UAC prompt required.
3. Click any tile on the visual desktop preview to pick which Smooth features and companion apps to install, or click the gear icon on a tile to adjust its options.
4. Want to test first? Click **Try without installing** to run Smooth alongside your regular Windows taskbar in a temporary folder that cleans up on exit.

Everything installs per-user under `%LOCALAPPDATA%\Programs\Smooth`, registers cleanly in **Settings → Apps → Installed apps** (with **Modify** and **Uninstall**), and never modifies system-wide `HKLM` keys or Windows system files.

### Option 2 — Portable ZIP (No Installation)

1. Download **`Smooth-0.7.1-portable-x64.zip`** and extract it anywhere (USB drive, local folder, etc.).
2. Double-click `smooth.exe` (or run `smooth.exe --try` to test beside the Windows taskbar).
3. Because `smooth-portable.txt` sits beside `smooth.exe`, all settings and history stay in `.\data\` instead of `%LOCALAPPDATA%\Smooth`. Delete the folder to remove everything.

To restore the Windows taskbar at any time, exit Smooth or run:

```powershell
smooth.exe --restore
```

## Included WinRust Companion Suite

All six companion apps are optional (toggle any of them in the installer), install per-user with zero UAC elevation, never write `HKLM` IFEO debugger hooks or autostart entries, and never interfere with the Windows desktop or taskbar. `rust-explorer.exe`, `rtaskmgr-win32.exe`, `photoview.exe`, and `wintools.exe` run with zero UAC; `wiztree.exe` prompts for UAC elevation at launch only when needed to read raw NTFS Master File Table (MFT) volumes directly:

| Companion | Binary | Start Menu Shortcut(s) | Smooth Integration |
|---|---|---|---|
| **Smooth Explorer** | `rust-explorer.exe` | `Smooth Explorer.lnk` | Native `[tools].file_manager` (`Win+E`, folders, Show in folder, Recycle Bin) + lazy hover image/video metadata |
| **Smooth Task Manager** | `rtaskmgr-win32.exe` | `Smooth Task Manager.lnk` | Native `[tools].task_manager` (`Ctrl+Shift+Esc`, bar & Win+X launches) |
| **Smooth PhotoView** | `photoview.exe` | `Smooth PhotoView.lnk` | Standalone fast image viewer with live Smooth theme sync |
| **Smooth Disk Analyzer** | `wiztree.exe` | `Smooth Disk Analyzer.lnk` | Fast NTFS disk space treemap |
| **Disk Usage CLI** | `rs-du.exe` | *(CLI beside `smooth.exe`)* | Instant command-line NTFS disk usage scanner |
| **WinTools Suite** | `wintools.exe` | `Smooth Notepad.lnk`, `Smooth Calculator.lnk`, `Smooth Media Player.lnk` | Lightweight Notepad, Calculator, and Media Player (`notify` excluded) |

### Live Wallpaper Theme Sync (Zero Polling)

Whenever Smooth updates its palette from your wallpaper or light/dark theme change, `smooth.exe` writes `%LOCALAPPDATA%\caelestia-colors.txt` only when colors actually change and broadcasts `WinRustStyleChanged`. Open companion apps repaint immediately with zero background polling threads or timers.

## Building & Syncing From Source

Clone with submodules initialized:

```powershell
git clone --recursive https://github.com/sshihabb007/SmoothWin.git
cd SmoothWin
.\scripts\build-dist.ps1
```

Build outputs are written to `dist/`:

- `Smooth-Setup-<ver>-x64.exe` — self-contained interactive GUI & CLI installer
- `Smooth-<ver>-portable-x64.zip` — portable archive with `smooth.exe`, all 6 companions, `smooth-portable.txt`, and `data/config.toml`
- Standalone `smooth.exe` and companion executables
- `SHA256SUMS.txt`

To pull updates from both upstream repositories (`fursonek/smooth` and `HuhDept/WinRust`) and verify patches:

```powershell
.\scripts\sync-upstreams.ps1 -Test
```

## Licensing & Attribution

Smooth and the SmoothWin installer are licensed under `GPL-3.0-only`. The six WinRust companion executables are dual-licensed under `MIT OR Apache-2.0` and run as separate executables. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for complete notices.
