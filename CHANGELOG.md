# Changelog

All notable changes to **TF2 Viewmodel Studio** are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.0] - 2026-12-30

### Added
- Recursive `$includemodel` resolution in the 3D previewer (`src-tauri/src/source/mod.rs`, depth limit 4, cycle guard, case-insensitive deduplication), fixing separated `c_animations` hubs such as Kylul's Scout pack where Scout's arms and weapon previously disappeared off-camera.
- In-place compilation for single-level separated `$includemodel` hubs (`src-tauri/src/compiler/pipeline.rs`, `src-tauri/src/compiler/qc_patcher.rs`): preserves the original hub MDL, rebuilds each leaf sub-MDL with `$append` and weightlist filtering strictly to locally declared `$sequence` blocks, resolves hidden-layer SMD references per sub-MDL, and preserves referenced `weights_r_handposes` blocks (e.g. `pose_params.mdl`). Verified end-to-end against `KylulAnimsAIO.vpk` (24/24 Scout sub-MDLs) and live in TF2.
- Redacted Markdown compatibility report export (`src-tauri/src/diagnostics.rs`, Settings → Tools → `Export compatibility report (.md)`), covering SDK tools, `mastercomfig`, Casual Preloader status, `cfg/valve.rc` conflicts, `tf/custom` priority order, animation packs, and a 9-class model/animation matrix without absolute user paths.
- Modern Casual Preloader detection (`_casual_preloader*`, `_quickprecache*`, and legacy names) with Build Mod warning notices when Studio's output VPK is merged inside the preloader archive.

### Fixed
- Stopped `VpkArchive::is_studio_output()` and `is_studio_output_dir()` from hiding Casual Preloader archives or any mixed mod archive containing non-Studio entries.
- Aligned `tf/custom` sorting in `src-tauri/src/steam.rs` with TF2's case-insensitive priority order (`compare_custom_names`).
- Added `mdl`/`vvd`/`vtx` checksum validation, empty model rejection, `VvdError::OutOfBounds` checks, signed offset bounds checks in `vtx.rs`, finite-safe quaternion normalization, and `STUDIO_VIRTUAL_SEQ` (`declaresequence`) filtering so broken or stub models report explicit errors instead of rendering blank viewports.
- Ignored commented-out `$includemodel` lines in `qc_patcher.rs` (`qc_has_includemodel_directive`).
- Removed stale `merged_studio_output` assertions from local TF2 tests in `diagnostics.rs` and `vpk_fs.rs`.

### Changed
- Updated `README.md` with `$includemodel`, Casual Preloader guidance (do not bundle `__Horsie'sViewmodelEditor.vpk` inside the preloader), and compatibility report documentation.
- Added `scripts/check-docs.mjs` (`npm run check:docs`) to enforce IPC list sync and doc/manifest consistency in CI.

## [0.1.1] - 2026-12-30

### Fixed
- Fixed `Badwater` and `Process` TF2 skybox rendering in `src/viewport/environment.ts` by wrapping each cube face in `THREE.DataTexture` for Three.js `0.188.0` (`image[0].isDataTexture`), with a regression test in `tests/environment.test.ts`; re-captured `docs/screenshots/02-hud-skybox.png` and refreshed `docs/media/02-hud-preview.png` with the live `Process` skybox.
- Fixed Russian sidebar label truncation at `1440×900` (`Поджигатель`, `Пулемётчик`, `Двустволки`) by tightening class grid padding, adding slight tracking on class labels, shortening `scout.doublebarrels`, adding `title` tooltips on weapon group rows, and raising default sidebar width to `292px`.

### Security
- Replaced `"csp": null` in `src-tauri/tauri.conf.json` with a strict CSP (`default-src 'self'`, `script-src 'self'`, `style-src 'self' 'unsafe-inline'`, `img-src 'self' data:`, `font-src 'self' data:`, `connect-src 'self' ipc: http://ipc.localhost`, `object-src 'none'`, `base-uri 'self'`, `form-action 'self'`).

### Changed
- Rebuilt release artifacts so `authors = ["npchc"]` from `src-tauri/Cargo.toml` is embedded in the binary.

## [0.1.0] - 2026-12-30

### Added
- Real-time Source Engine 1 3D viewmodel preview (`tf2_misc_dir.vpk`, `tf2_textures_dir.vpk`, `tf/custom/*`) with GPU-skinned animations, `cl_flipviewmodels`, official Valve `min_viewmodel_offset`, exact 4:3 FOV projection, 3D gizmo, and Ghost overlay.
- Empirically verified `studiomdl.exe` transform parity (`YZX` Euler order, `M = R * T(localPos)`, 3-decimal float precision).
- Bidirectional **Horsie's Viewmodel Editor** (`settings_<class>.txt`) compatibility across all 9 classes, plus live `Remove_left_arm`, Huntsman `Remove_right_arm`, `Hidden`, `Keep_*_visible`, and `Static_*` preview.
- 1-click VPK compiler pipeline supporting Stock, Fixed Viewmodels, and custom animation packs, `cfg/valve.rc` conflict detection, `mastercomfig`-aware `autoexec.cfg` preload helper, ASCII fallback working directories, and `CrowbarSettingsGuard`.
- Offline TF2 graphics/viewmodel CVar detection, live VGUI HUD preview, `Studio`/`Grid` backdrops, VPK weapon Model Picker, scope-aware presets + `TF2VM1:` / `TF2VM1Z:` share codes, 30-step Undo (`Ctrl+Z`), `Simple`/`Pro` modes, and OS-locale `EN`/`RU` UI.
- External `CrowbarDecompiler.exe` selection UI in **Build Mod** (not bundled due to upstream licensing), MIT `LICENSE`, `THIRD_PARTY_NOTICES.md`, `README.md`, CI workflow, and 17 frontend unit tests alongside 49 active Rust tests.

### Known Issues
- `Badwater` and `Process` skyboxes currently fall back to the `Studio` gradient (`Studio` and `Grid` work normally).
