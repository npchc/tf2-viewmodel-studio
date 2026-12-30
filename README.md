# TF2 Viewmodel Studio

Real-time 3D viewmodel editor and VPK compiler for **Team Fortress 2** on Windows, with bidirectional compatibility with **Horsie's Viewmodel Editor** (`settings_<class>.txt`).

> **Zero Valve assets redistributed.** All models, textures, animations, skyboxes, configs, and HUD layouts are read strictly from your local Steam / Team Fortress 2 installation.

<!-- Add screenshots / GIFs here before publishing -->

## Features

- **Real-time Source Engine 1 3D preview** — reads `tf2_misc_dir.vpk`, `tf2_textures_dir.vpk`, and `tf/custom/*` directly with GPU-skinned animations (`idle`, `draw`, `fire`, `reload`, `inspect`, `backstab`), `cl_flipviewmodels`, official Valve `min_viewmodel_offset`, exact 4:3 FOV projection, 3D gizmo, and Ghost stock overlay.
- **Exact `studiomdl.exe` parity** — `$append <seq> origin X Y Z angles X Y Z` matches compiled TF2 output (`YZX` intrinsic Euler order, `M = R * T(localPos)`, 3-decimal float precision).
- **Horsie's Viewmodel Editor 1:1 round-trip** — imports and exports `settings_<class>.txt` across all 9 classes while preserving exact `&::<group>` tags, templates, arm masking (`remove_left_arm` / Huntsman `remove_right_arm`), `Hidden`, `Keep_*_visible`, and `Static_*` flags.
- **1-Click VPK compiler** — layers Stock → Fixed Viewmodels → Custom Animation VPKs, patches QC/SMDs, compiles with your local TF2 `studiomdl.exe` and `vpk.exe`, handles non-ASCII paths, backs up Crowbar settings safely, and detects `cfg/valve.rc` conflicts.
- **TF2 graphics, skybox & live HUD preview** — auto-detects viewmodel/graphics CVars (Registry, `video.txt`, `.cfg`, `mastercomfig`), previews curated TF2 skyboxes (`badwater`, `process`) alongside `studio`/`grid`, and overlays your installed stock or custom VGUI HUD.
- **Presets & sharing** — scope-aware preset library (`group` / `class` / `full`), compact share codes (`TF2VM1:` / `TF2VM1Z:`), 30-step coalesced Undo (`Ctrl+Z`), and `Simple` / `Pro` UI modes.
- **Bilingual UI** — English and Russian (`RU`/`EN`), auto-selected from your OS locale on first launch with an instant toggle in Settings.

## Requirements

- **Windows 10 / 11 (x64)**
- **Team Fortress 2** installed locally (with `tf/tf2_misc_dir.vpk` and `tf/tf2_textures_dir.vpk`)
- **Microsoft Edge WebView2 Runtime** (pre-installed on Windows 11; on minimal Windows 10 builds, download the [Evergreen Bootstrapper](https://developer.microsoft.com/en-us/microsoft-edge/webview2/))
- **External tool for VPK compilation only**: `CrowbarDecompiler.exe` (not bundled due to upstream licensing — see below). 3D preview works without it.

## Installation

Download the latest release from [GitHub Releases](https://github.com/npchc/tf2-viewmodel-studio/releases):

- **Installer (recommended)**: `TF2 Viewmodel Studio_0.1.0_x64-setup.exe`
- **Portable**: `TF2-Viewmodel-Studio-0.1.0-win64-portable.zip` (extract anywhere and run `tf2-viewmodel-studio.exe`)

### Setting up `CrowbarDecompiler.exe` (for compiling VPKs)

1. Download `CrowbarDecompiler.exe` from [mrglaster/CrowbarDecompilerCMD](https://github.com/mrglaster/CrowbarDecompilerCMD) (or reuse the copy bundled with Horsie's Viewmodel Editor).
2. Open **Build Mod** in TF2 Viewmodel Studio and click **Select CrowbarDecompiler.exe**.
3. Your path is saved in `workspace.json` for future builds.

> **Optional Spy idle SMD fixes**: External `acr_idle.smd` / `eternal_idle.smd` files are not bundled because they are derived from TF2 animations. If you already have them, place them in `extra_animation_fixes/` next to the app.

## TF2 FAQ (Casual, `sv_pure`, VAC, SmartScreen)

- **Is this VAC-safe?** Yes. It reads local VPK/config files and outputs a standard `tf/custom/*.vpk` animation mod — it never injects into, reads memory from, or modifies the TF2 process.
- **Does it work in Valve Casual (`sv_pure 2`)?** Custom animations/viewmodels require preloading on `sv_pure 2` servers. When building a VPK, enable preload and either let the builder patch `cfg/valve.rc` (when no other mod conflicts) or use the built-in `autoexec.cfg` helper (`tf/cfg/overrides/autoexec.cfg` is targeted automatically if `mastercomfig` is detected).
- **What if another mod already edits `cfg/valve.rc`?** The builder detects conflicts and leaves foreign `cfg/valve.rc` files untouched by default. Use the `autoexec.cfg` preload option shown in the Build Mod dialog instead.
- **What if TF2 is running while compiling?** Windows locks mounted VPKs; close TF2 before overwriting an active output VPK.
- **Why does Windows SmartScreen warn when launching?** Release binaries are currently unsigned. Verify downloads against the published `SHA256SUMS.txt` and VirusTotal links on the release page (or build from source below).

## Building From Source

Prerequisites: Node.js 22+, Rust (`stable-x86_64-pc-windows-msvc`), Visual Studio C++ Build Tools + Windows SDK.

```powershell
npm install
npm run typecheck
npm test
npm run build
npm run test:rust
npm run tauri:dev      # dev window
npm run tauri:build    # release exe + NSIS/MSI installers
```

Cargo/Tauri commands run through `scripts/tauri-env.ps1` to configure MSVC `link.exe` and Windows SDK paths automatically.

### Optional TF2 parity & E2E tests

Two `#[ignore]` tests in `src-tauri/src/compiler/pipeline.rs` compile against a local TF2 installation into temporary folders:

```powershell
# With MSVC env active (see scripts/tauri-env.ps1):
cd src-tauri
cargo test -- --ignored test_studiomdl_origin_angles_parity_and_floats
cargo test -- --ignored test_real_end_to_end_vpk_build_scout_and_sniper_huntsman
```

Note: Local dev test runs check gitignored `tools/horsies-viewmodel-editor/_dev/` if present.

## License & Credits

- Licensed under the [MIT License](./LICENSE).
- See [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md) for third-party attributions (`a-horsey` / Horsie's Viewmodel Editor, `ZeqMacaw/Crowbar`, `mrglaster/CrowbarDecompilerCMD`, fonts, and Valve trademark notice).
