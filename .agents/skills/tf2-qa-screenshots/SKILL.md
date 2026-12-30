---
name: tf2-qa-screenshots
description: >-
  Captures verified English desktop release screenshots of TF2 Viewmodel Studio
  using cua-driver against the real native Tauri binary and local TF2 VPKs,
  safely backing up and restoring workspace.json and verifying tf/custom is
  untouched. Also documents running the ignored studiomdl parity and E2E VPK
  compiler tests. Use when capturing/updating README or release screenshots
  or verifying real UI/viewport rendering before a release.
---

# TF2 Viewmodel Studio — QA & Screenshot Capture

## Rules
- **Never** screenshot the Vite dev server in a regular browser — without Tauri IPC it only shows the `outsideTauri` error. Always drive the real native Tauri executable (`src-tauri/target/release/tf2-viewmodel-studio.exe`).
- **Context hygiene**: Delegate capture + visual `read_file` verification of multiple `.png` files to a `self` subagent returning **text-only** findings (paths, dimensions, byte sizes, defects).
- **Zero TF2 pollution**: Never click `Build VPK` during screenshot runs. Verify `tf/custom` and `tf/cfg` timestamps afterwards.
- **Settings preservation**: Always back up `%APPDATA%\com.tf2viewmodel.studio\workspace.json` before launch and restore it verbatim (verify SHA-256) after closing the app.

## Screenshot Capture Procedure
1. Read `C:\Users\mutant\.agents\skills\cua-driver\SKILL.md`.
2. Ensure no stray `tf2-viewmodel-studio.exe` process is running.
3. Back up `%APPDATA%\com.tf2viewmodel.studio\workspace.json` (if present) and record its SHA-256.
4. Launch `src-tauri/target/release/tf2-viewmodel-studio.exe` via `cua-driver`, wait for TF2 VPK mount and 3D render, resize window to `1440x900`.
5. Temporarily switch UI language to `EN` (for public GitHub screenshots) and avoid Cyrillic preset names or personal usernames in frame.
6. Capture clean window-only PNGs into `docs/screenshots/`:
   - `01-studio-editor.png`: Simple mode, Scout Scattergun (or Soldier Rocket Launcher) offset so active model, 3D gizmo, and Ghost overlay are clearly separated on `Studio` backdrop.
   - `02-hud-skybox.png`: Live TF2 HUD ON with `Badwater` or `Process` skybox (verify skybox actually renders — if broken, fall back to `Grid` and log as a bug!).
   - `03-build-modal.png`: `Build Mod` dialog open on `Quick Build` tab (do NOT click Build!).
   - `04-pro-inspector.png`: `Pro Mode · Horsie 1:1` showing `&::group` tags, weapon behavior flags, and a visible live effect (e.g., `Remove left arm`).
7. Inspect every PNG visually via `read_file` inside the subagent for clipping, truncation, silent rendering bugs, Cyrillic leaks, or taskbar/desktop clutter.
8. Close the app cleanly (`Alt+F4`), end the `cua-driver` session, restore `workspace.json`, confirm SHA-256 matches, and confirm `0` leftover processes.

## Optional Compiler & Parity QA
When math (`src/viewport/sourceMath.ts`), `qc_patcher.rs`, or animations changed:
1. Invoke Cargo with MSVC env from `scripts/tauri-env.ps1` (inside `src-tauri/`):
   - `cargo test --lib -- --ignored --nocapture test_studiomdl_origin_angles_parity_and_floats`
   - `cargo test --lib -- --ignored --nocapture test_real_end_to_end_vpk_build_scout_and_sniper_huntsman`
2. Both write into temp folders (`TempDirGuard`); still verify no test artifacts were created inside the user's TF2 directory.

## What Cannot Be Automated
- Real **in-game TF2** before/after comparison screenshots and gameplay GIFs must be captured manually by the user inside TF2.
