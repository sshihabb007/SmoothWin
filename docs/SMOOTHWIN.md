# SmoothWin Architecture & Maintainer Guide

SmoothWin combines two independent Rust upstreams — **Smooth** (`fursonek/smooth`) and **WinRust** (`HuhDept/WinRust`) — with a standalone per-user installer while keeping future upstream merges near-effortless and idle resource usage at zero.

## Dual-Upstream Layout

```text
SmoothWin/
├── crates/                          # Upstream fursonek/smooth (kept near 0-diff)
│   ├── core/src/release.rs          #   1-line compile-time SMOOTH_REPO override
│   ├── platform/src/smoothwin.rs    #   Owned SmoothWin platform module (portable dir, tool paths, companion spawn)
│   └── shell/src/smoothwin.rs       #   Owned SmoothWin shell module (live theme sync, launch/reveal/CLI/install hooks)
├── vendor/winrust/                  # Untouched Git submodule -> https://github.com/HuhDept/WinRust.git
├── smoothwin/
│   ├── patches/winrust/             # Rebasable git patches applied only in ephemeral build worktrees
│   │   └── 001-explorer-media-meta.patch
│   └── installer/                   # Independent Cargo workspace ([workspace], own Cargo.lock & target/)
├── scripts/
│   ├── build-dist.ps1               # End-to-end x64 release builder (Smooth + patched WinRust + Installer + ZIP + SHA256)
│   └── sync-upstreams.ps1           # Idempotent dual-upstream sync + patch check + optional full test run
└── .github/workflows/
    └── smoothwin-release.yml        # SmoothWin release pipeline (x64 full suite + ARM64 smooth.exe + attestations)
```

### Upstream 1: `fursonek/smooth` Minimal Seam

To prevent merge conflicts on upstream releases, SmoothWin leaves upstream `Cargo.toml`, `Cargo.lock`, `crates/core/src/config.rs`, `crates/core/src/tasks.rs`, all 40 `crates/core/src/lang/*.txt` files, `crates/shell/src/views/settings.rs`, `widgets.rs`, `search.rs`, `state.rs`, `win.rs`, `README.md`, `CHANGELOG.md`, `docs/DESIGN.md`, and `.github/workflows/release.yml` completely unchanged.

SmoothWin behavior lives in two owned modules plus tiny 1–3 line hooks:

1. **Compile-time update repo (`crates/core/src/release.rs`)**: `SMOOTH_REPO` env override (`sshihabb007/SmoothWin` in release builds; defaults to `fursonek/smooth` during tests so every upstream test passes unchanged).
2. **Portable data directory & companion launcher (`crates/platform/src/smoothwin.rs`)**:
   - 3-tier resolution: `SMOOTH_HOME` → `<exe_dir>\data` when `smooth-portable.txt` sits beside `smooth.exe` → `%LOCALAPPDATA%\Smooth` → temp dir.
   - Relative `[tools]` path resolution against `current_exe().parent()` so portable folders can be moved freely without breaking `[tools].file_manager` or `[tools].task_manager`.
   - Child-only environment injection (`WINRUST_STYLE=caelestia`) when spawning companion executables; never mutates `smooth.exe`'s own environment.
3. **Shell integration (`crates/shell/src/smoothwin.rs`)**:
   - **Live theme bridge (`sync_theme`)**: Formats Smooth's `Palette` as `key=RRGGBB\n` (`bg`, `line`, `hover`, `active`, `accent`, `text`, `dim`), deduplicates against the last written content in a `OnceLock<Mutex<String>>` so unchanged repaints do zero disk I/O, writes `%LOCALAPPDATA%\caelestia-colors.txt` atomically, and posts `RegisterWindowMessageW("WinRustStyleChanged")` non-blockingly via `PostMessageW(HWND_BROADCAST, ...)`.
   - **Native `[tools]` launch & reveal hooks**: Routes `shell:RecycleBinFolder` (`--bin`), `Act::Reveal` (`/select,<path>`), `Tool::Files`, `Tool::TaskManager`, and `--explorer [path]` through configured `[tools]` entries.
   - **Hotkey hooks (`crates/platform/src/keys.rs`)**: `Win+E` activates automatically when `[tools].file_manager` is configured; `Ctrl+Shift+Esc` activates automatically when `[tools].task_manager` is configured. Both remain untouched native Windows keys when their `[tools]` slot is empty.
   - **Installer handoff**: Preserves `ModifyPath` in HKCU Uninstall registration when `Smooth-Setup.exe` sits beside `smooth.exe`, computes `EstimatedSize` from `installed.json`, and protects portable installs from accidental uninstall.

### Upstream 2: `HuhDept/WinRust` Submodule + Patch Queue

`vendor/winrust` is pinned as a clean Git submodule pointing to `https://github.com/HuhDept/WinRust.git`. Local edits are never committed inside the submodule.

SmoothWin's custom enhancements live as standard Git patches under `smoothwin/patches/winrust/`:

- **`001-explorer-media-meta.patch`**: Adds image/video resolution and video duration to Smooth Explorer's hover tooltip and preview with strict resource bounds:
  - Lazy worker thread spawned only on the first image/video hover (0 idle threads at startup).
  - Bounded 512-entry `(size, mtime)` cache.
  - Strict `CLOUD_RECALL_ATTRS` (`0x0044_0000`) guard so cloud-only OneDrive files are never hydrated on hover.
- **`embed-resource-pure/`**: Zero-dependency pure-Rust `embed-resource` shim used automatically by `scripts/build-dist.ps1` and `scripts/sync-upstreams.ps1` only inside ephemeral worktrees when `cl.exe`/`rc.exe` are absent on MSVC-less `xwin + rust-lld` hosts; CI and full Visual Studio hosts use upstream `--locked` builds directly.

During builds (`scripts/build-dist.ps1`) and `-Test` syncs (`scripts/sync-upstreams.ps1`), the scripts create an ephemeral `git worktree` under `.smoothwin-build/`, apply all patches in lexical order, compile with `CARGO_PROFILE_RELEASE_LTO=fat` and `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1` using a shared `CARGO_TARGET_DIR` (`vendor/winrust/target`) for fast incremental rebuilds, and unconditionally remove the worktree in a `finally {}` block.

### Zero-Conflict Guarantees

- `rust-explorer.exe` is never invoked with `--desktop` (never touches Desktop, Fences, `Progman`, or `WorkerW`).
- `rust-explorer.exe`, `rtaskmgr-win32.exe`, `photoview.exe`, `wiztree.exe`, `rs-du.exe`, and `wintools.exe` install per-user without UAC elevation, never write `HKLM` Image File Execution Options (IFEO) debugger hijacks, and never create their own autostart entries. `rust-explorer.exe`, `rtaskmgr-win32.exe`, `photoview.exe`, and `wintools.exe` require zero UAC at runtime; `wiztree.exe` prompts UAC (`runas`) at launch only to read raw NTFS MFT volumes.
- `wintools.exe` is exposed only through explicit Start Menu shortcuts for `notepad`, `calc`, and `player`; `notify` is omitted because Smooth owns desktop notifications.
- Every companion runs as a separate process with zero static linking into `smooth.exe` and zero background daemons.

## Standalone Installer Workspace (`smoothwin/installer/`)

`smoothwin/installer/Cargo.toml` declares an explicit `[workspace]` header and maintains its own `Cargo.lock` so installer dependencies never alter root `Cargo.toml` or `Cargo.lock`.

Key design points:

- **Data-driven `CompanionSpec` table (`src/features.rs`)**: Declares every companion's executable name, owning `FeatureId`, optional `Tool` config slot (`Tool::Files` / `Tool::TaskManager`), legacy filenames (`smooth-explorer.exe` upgrade cleanup), and Start Menu shortcut definitions (including `wintools.exe` subcommand args and icon indices).
- **Dynamic payload embedding (`build.rs`, `src/engine/payload.rs`)**: Compresses `smooth.exe` and every available companion binary in `SMOOTH_INSTALLER_PAYLOAD_DIR` with `miniz_oxide` level 9 and SHA-256 verification.
- **Third-party tool preservation (`src/engine/config_merge.rs`)**: Updates `[tools].file_manager` and `[tools].task_manager` only when enabled, and clears a slot on deselection or uninstall only if it points to a SmoothWin-managed binary (`rust-explorer.exe`, legacy `smooth-explorer.exe`, or `rtaskmgr-win32.exe`).
- **Generic graceful shutdown (`src/engine/swap.rs`)**: Uses `EnumWindows` + `QueryFullProcessImageNameW` + `WM_CLOSE` to close any running companion before swapping or removing its binary, avoiding Windows file-lock failures.
- **Safe ownership tracking (`src/engine/owned.rs`)**: Records all installed binaries in `installed.json` so Modify and Uninstall remove only SmoothWin-owned files and never delete unrelated user files or folders.

## Developer Commands

```powershell
# Test root Smooth workspace
cargo test --workspace --locked

# Test standalone installer workspace
cargo test --manifest-path smoothwin\installer\Cargo.toml --locked

# Sync both upstreams, verify patches, and run all three test suites
.\scripts\sync-upstreams.ps1 -Test

# Build full x64 distribution into dist/
.\scripts\build-dist.ps1
```
