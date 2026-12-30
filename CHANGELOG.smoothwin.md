# SmoothWin Changes

SmoothWin-specific release notes. Upstream Smooth changes remain untouched in [CHANGELOG.md](CHANGELOG.md).

## 0.7.1

### Smooth v0.7.1 Upstream Base

- Rebased cleanly onto upstream [fursonek/smooth `v0.7.1`](CHANGELOG.md#071) with near-zero divergence: upstream `Cargo.toml`, `Cargo.lock`, `config.rs`, `settings.rs`, all 40 language files, and core UI files stay 100% upstream.
- Uses Smooth `v0.7.1`'s native `[tools].file_manager` and `[tools].task_manager` configuration instead of custom config fields, preserving any third-party file manager or task manager you already chose.

### Six Zero-Conflict WinRust Companion Apps

- Added the untouched [HuhDept/WinRust](https://github.com/HuhDept/WinRust) submodule (`vendor/winrust`) plus a clean, rebasable patch queue (`smoothwin/patches/winrust/`), delivering six lightweight native companions installed per-user with zero `HKLM` IFEO or autostart modifications (zero UAC for the installer, Explorer, Task Manager, PhotoView, and WinTools; WizTree elevates on launch only for raw NTFS MFT access):
  - **Smooth Explorer** (`rust-explorer.exe`) — tabs, dual pane, Recycle Bin (`--bin`), Show in folder (`/select,`), `Win+E`, plus lazy hover image/video resolution and duration metadata with a bounded 512-entry cache and strict OneDrive cloud-only guard.
  - **Smooth Task Manager** (`rtaskmgr-win32.exe`) — fast native process and performance monitor with optional `Ctrl+Shift+Esc` binding via `[tools].task_manager`.
  - **Smooth PhotoView** (`photoview.exe`) — fast native image viewer.
  - **Smooth Disk Analyzer & `rs-du`** (`wiztree.exe`, `rs-du.exe`) — instant NTFS disk space treemap and CLI scanner.
  - **Smooth WinTools Suite** (`wintools.exe`) — Smooth Notepad, Calculator, and Media Player shortcuts (`notify` excluded).
- Added zero-polling live theme synchronization: Smooth writes `%LOCALAPPDATA%\caelestia-colors.txt` only when its palette changes and broadcasts `WinRustStyleChanged` so open companion apps match your wallpaper automatically.

### Standalone Installer & Portable Distribution

- Moved `smooth-installer` into an independent Cargo workspace at `smoothwin/installer/` with its own `Cargo.lock`, decoupled from root Smooth dependencies.
- Redesigned the installer around a data-driven companion catalog with individual feature cards and settings modals for Smooth Explorer, Task Manager, PhotoView, Disk Tools, and WinTools Suite, full 16-language translations, level-9 compressed embedded payloads, dynamic `installed.json` tracking, and generic graceful shutdown (`WM_CLOSE`) of running companions before update or removal.
- Updated `scripts/build-dist.ps1` to build `smooth.exe` (`SMOOTH_REPO=sshihabb007/SmoothWin`), build all six patched WinRust companions in an ephemeral worktree that leaves `vendor/winrust` clean, and package `Smooth-Setup-0.7.1-x64.exe`, `Smooth-0.7.1-portable-x64.zip` (pre-wired with relative `[tools]` paths), standalone binaries, and `SHA256SUMS.txt`.
- Added `scripts/sync-upstreams.ps1` and `.github/workflows/smoothwin-release.yml` for repeatable dual-upstream syncing and attested x64 + ARM64 releases.
