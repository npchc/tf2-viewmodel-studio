<h1>
  <img src="src-tauri/icons/app-icon.svg" alt="" width="28" height="28" valign="middle" />
  TF2 Viewmodel Studio
</h1>

3D viewmodel editor and VPK builder for **Team Fortress 2** on Windows. Reads models, animations, configs, and HUD files from your local TF2 folder and works with **Horsie's Viewmodel Editor** (`settings_<class>.txt`).

[![Release](https://img.shields.io/github/v/release/npchc/tf2-viewmodel-studio?style=flat-square&color=d9922b&label=release)](https://github.com/npchc/tf2-viewmodel-studio/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/npchc/tf2-viewmodel-studio/ci.yml?branch=main&style=flat-square&label=ci)](https://github.com/npchc/tf2-viewmodel-studio/actions/workflows/ci.yml)
[![License](https://img.shields.io/github/license/npchc/tf2-viewmodel-studio?style=flat-square&label=license)](./LICENSE)

![TF2 Viewmodel Studio editor](docs/media/01-editor.png)

No Valve assets are included in this repo or its releases. Everything is read locally from your Steam / TF2 installation.

## Download

Get the latest Windows build from [Releases](https://github.com/npchc/tf2-viewmodel-studio/releases/latest):

- Installer: `TF2.Viewmodel.Studio_0.2.0_x64-setup.exe`
- Portable: `TF2-Viewmodel-Studio-0.2.0-win64-portable.zip` (unzip anywhere and run `tf2-viewmodel-studio.exe`)

Requires **Windows 10 / 11 (x64)**, a local **Team Fortress 2** install, and **WebView2 Runtime** (built into Windows 11; minimal Windows 10 setups may need the [WebView2 Evergreen Bootstrapper](https://developer.microsoft.com/en-us/microsoft-edge/webview2/)).

### Setting up `CrowbarDecompiler.exe` (only for building VPKs)

3D preview works out of the box. To compile a VPK, you need `CrowbarDecompiler.exe` (not bundled because the upstream repo has no license file):

1. Download it from [mrglaster/CrowbarDecompilerCMD](https://github.com/mrglaster/CrowbarDecompilerCMD), or reuse the copy inside Horsie's Viewmodel Editor.
2. Open **Build Mod** in the app and pick **Select CrowbarDecompiler.exe**.

The path is saved after that. If you have Spy idle fixes (`acr_idle.smd`, `eternal_idle.smd`), drop them into `extra_animation_fixes/` next to the app.

## What it does

- Live 3D preview loaded straight from `tf2_misc_dir.vpk`, `tf2_textures_dir.vpk`, and `tf/custom/*` (animations, `cl_flipviewmodels`, `tf_use_min_viewmodels`, 4:3 FOV, gizmo, Ghost stock overlay).
- Transform math matches `studiomdl.exe` output, so what you move in the viewport matches what compiles.
- Imports and exports `settings_<class>.txt` for Horsie's Viewmodel Editor across all 9 classes, keeping `&::<group>` tags, templates, arm masking, hidden/static flags, and per-animation visibility rules.
- Compiles a single VPK into `tf/custom` using your local `studiomdl.exe` and `vpk.exe`, with Stock, Fixed Viewmodels, and custom animation packs (including single-level `$includemodel` hubs like Kylul's Scout pack, where each sub-MDL is rebuilt in place). Handles non-ASCII paths, backs up Crowbar settings, checks for `cfg/valve.rc` conflicts, and targets `mastercomfig`'s `overrides/autoexec.cfg` when present.
- Works alongside Modern Casual Preloader (`_casual_preloader_dir.vpk` and legacy names) and keeps it mounted in the previewer. Warns in Build Mod if Studio's own VPK was accidentally merged into the preloader.
- Exports a redacted compatibility report (`.md`) from Settings → Tools with SDK tool status, `mastercomfig` and Casual Preloader detection, `tf/custom` load order, and a 9-class model/animation matrix (no absolute user paths).
- Reads viewmodel and graphics cvars from Registry, `video.txt`, `.cfg`, and `mastercomfig`, and overlays your installed stock or custom HUD.
- Presets with share codes, undo (`Ctrl+Z`), Simple / Pro modes, and English / Russian UI (auto-picked from your Windows language, changeable in Settings).

## Screenshots

| HUD preview (Process skybox) | Build Mod (VPK compiler) |
| :---: | :---: |
| [![HUD preview](docs/media/02-hud-preview.png)](docs/media/02-hud-preview.png) | [![Build Mod dialog](docs/media/03-build-vpk.png)](docs/media/03-build-vpk.png) |

![Pro Mode with Horsie 1:1 controls](docs/media/04-pro-mode.png)

## FAQ

**Is this VAC-safe?**
Yes. It only reads local files and writes a normal `tf/custom/*.vpk` mod. It never attaches to, injects into, or reads memory from TF2.

**Does it work in Casual (`sv_pure 2`)?**
Custom animations need preloading on `sv_pure 2`. Turn on preload in Build Mod: the builder either patches `cfg/valve.rc` (if no other mod owns it) or lets you use `autoexec.cfg` (`tf/cfg/overrides/autoexec.cfg` if `mastercomfig` is installed).

**Another mod already edits `cfg/valve.rc`?**
The builder leaves foreign `cfg/valve.rc` files alone by default. Use the `autoexec.cfg` preload option in Build Mod instead.

**Using Modern Casual Preloader?**
Do not add `__Horsie'sViewmodelEditor.vpk` to Casual Preloader's mod list. Studio already preloads itself through `cfg/valve.rc` and `preloading.cfg`. If you bundle it inside Casual Preloader, an older copy of its files (for example `c_spy_animations.mdl`) stays frozen inside `_casual_preloader_dir.vpk` and overrides any animation pack that sorts later alphabetically (like `KylulAnimsAIO.vpk`). Remove it from Casual Preloader and rebuild the preloader archive.

**Can I build while TF2 is open?**
Close TF2 first if you're overwriting an active VPK. Windows locks files that TF2 has mounted.

**Why does Windows SmartScreen warn?**
Builds aren't code-signed yet. You can check downloads against `SHA256SUMS.txt` on the release page, or build from source below.

## Building from source

Needs Node.js 22+, Rust (`stable-x86_64-pc-windows-msvc`), and Visual Studio C++ Build Tools with the Windows SDK.

```powershell
npm install
npm run typecheck
npm test
npm run build
npm run test:rust
npm run tauri:dev      # dev window
npm run tauri:build    # release exe + installers
```

Cargo and Tauri run through `scripts/tauri-env.ps1` so MSVC `link.exe` and Windows SDK paths are set automatically.

<details>
<summary>Optional TF2 parity tests</summary>

Three `#[ignore]` tests in `src-tauri/src/compiler/pipeline.rs` compile against a local TF2 install using temp directories:

```powershell
cd src-tauri
cargo test -- --ignored test_studiomdl_origin_angles_parity_and_floats
cargo test -- --ignored test_real_end_to_end_vpk_build_scout_and_sniper_huntsman
cargo test -- --ignored test_real_end_to_end_vpk_build_kylul_aio_scout_includemodel
```

Local dev runs also check gitignored `tools/horsies-viewmodel-editor/_dev/` if present.

</details>

## License & credits

[MIT License](./LICENSE). Third-party attributions (`a-horsey` / Horsie's Viewmodel Editor, `ZeqMacaw/Crowbar`, `mrglaster/CrowbarDecompilerCMD`, bundled fonts, Valve trademark notice) are in [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md).
