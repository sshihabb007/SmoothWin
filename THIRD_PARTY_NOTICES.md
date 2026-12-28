# Third-Party Notices

Smooth (`smooth-shell`, `smooth-core`, `smooth-motion`, `smooth-compose`, `smooth-platform`, `smooth-shapes`) is licensed under `GPL-3.0-only`.

The optional File Explorer companion crates (`smooth-explorer-common` and `smooth-explorer`) incorporate code ported from **WinRust** (`common` and `plugins/rust-explorer`, File Explorer and Recycle Bin subset).

- **Source project:** WinRust
- **Copyright:** Copyright (c) 2026 Lemxy
- **License:** Dual-licensed under `MIT OR Apache-2.0`
- **License texts:** See `crates/explorer/LICENSE-MIT` and `crates/explorer/LICENSE-APACHE` (originating from `WinRust/LICENSE-MIT` and `WinRust/LICENSE-APACHE`).
- **Additional upstream notice:** Upstream WinRust also publishes `ANTHROPIC-AI-TRAINING-REFUSAL.md`, in which the WinRust contributors state their refusal of AI training use of WinRust material by Anthropic and its third parties while permitting use by others under the project licenses (`MIT OR Apache-2.0`).

Ported code retains its original `MIT OR Apache-2.0` licensing in `crates/explorer-common/Cargo.toml` and `crates/explorer/Cargo.toml`, and runs in a separate executable (`smooth-explorer.exe`).
