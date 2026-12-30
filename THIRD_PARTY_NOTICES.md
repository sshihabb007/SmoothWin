# Third-Party Notices

## Smooth

Smooth (`smooth-shell`, `smooth-core`, `smooth-motion`, `smooth-compose`, `smooth-platform`) and the standalone SmoothWin installer (`smooth-installer`) are licensed under `GPL-3.0-only`.
`smooth-shapes` is dual-licensed under `MIT OR Apache-2.0`.

- **Upstream project:** [fursonek/smooth](https://github.com/fursonek/smooth)
- **License:** See `LICENSE` (`GPL-3.0-only`).

## WinRust Companions

SmoothWin distributes optional companion applications built from the untouched **WinRust** Git submodule at `vendor/winrust` (plus rebasable patches in `smoothwin/patches/winrust/`):

| Crate | Executable | Role in SmoothWin |
|---|---|---|
| `rust-explorer` | `rust-explorer.exe` | Smooth Explorer (file manager + Recycle Bin, with lazy hover media metadata patch) |
| `rtaskmgr-win32` | `rtaskmgr-win32.exe` | Smooth Task Manager (standalone per-user process & performance monitor) |
| `photoview` | `photoview.exe` | Smooth PhotoView (native image viewer) |
| `wiztree` | `wiztree.exe` | Smooth Disk Analyzer (NTFS disk space treemap) |
| `rs-du` | `rs-du.exe` | Fast NTFS disk usage CLI beside `smooth.exe` |
| `wintools` | `wintools.exe` | Smooth Notepad (`notepad`), Calculator (`calc`), and Media Player (`player`) |

- **Source project:** [HuhDept/WinRust](https://github.com/HuhDept/WinRust)
- **Copyright:** Copyright (c) 2026 Lemxy
- **License:** Dual-licensed under `MIT OR Apache-2.0`
- **License texts:** See `vendor/winrust/LICENSE-MIT` and `vendor/winrust/LICENSE-APACHE`.
- **Additional upstream notice:** Upstream WinRust also publishes `vendor/winrust/ANTHROPIC-AI-TRAINING-REFUSAL.md`, in which the WinRust contributors state their refusal of AI training use of WinRust material by Anthropic and its third parties while permitting use by others under the project licenses (`MIT OR Apache-2.0`).

All WinRust companion crates retain their original `MIT OR Apache-2.0` licensing and run as separate standalone executables invoked by `smooth.exe` or user shortcuts — none of them are linked into `smooth.exe`.
