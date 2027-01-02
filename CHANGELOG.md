# Changelog

All notable changes to **TF2 Viewmodel Studio** are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.3.1] - 2027-01-02

### Added
- Self-describing build provenance inside every compiled VPK: embeds `tf2vm_manifest.json` (schema v1: Studio version, UTC timestamp, output name, per-class source attribution, skipped `$includemodel` packs, standalone `v_models`, separated-hub sub-MDLs, and effective build options) alongside a human-readable `readme.txt` keeping `STUDIO_VPK_MARKER` on line 1.
- Extended `BuildResult` (`classSources`, `removedPreviousPaths`), `BuildRequest` (`replacePreviousPaths`), and `CompilerEnvInfo` (`replaceableStudioOutputs`, `outputInCustomDir`) for exact pre-build and post-build source reporting.
- Unified `<BuildPlanSummary />` in `BuildVpkModal` (Quick and Advanced tabs) plus actual compiled sources and removed previous VPK notice in the completion card, powered by the shared `src/buildPlan.ts` module (`tests/buildPlan.test.ts`).
- Optional safe auto-naming from active animation layers (`autoNameFromLayers`, default `false`) and one-click **From layers** fill: emits `__TF2VM_<tokens>.vpk` while preserving leading `!` priority prefixes, normalizing/hashing non-ASCII pack names, folding extras into `+N`, and capping stem length at 64 characters.
- Safe post-install replacement toggle for previous Studio-only `.vpk` files in the same output folder (removed only after atomic installation succeeds; Casual Preloader, loose directories, and non-Studio VPKs are never touched).

### Fixed
- Expanded `is_allowed_studio_entry`, `is_studio_output()`, and `is_studio_output_dir()` in `src-tauri/src/vpk_fs.rs` to allow `tf2vm_manifest.json`, catalog standalone Spy `v_models`, and validated manifest-declared hub sub-MDL model assets (`.mdl`/`.ani`/`.vvd`/`.phy`/`.vtx`) without falsely classifying Casual Preloader or mixed third-party mods as Studio outputs.

## [0.3.0] - 2027-01-02

### Added
- Standalone legacy `v_models` support for Spy watches (`inviswatch` including stock, Enthusiast's Timepiece, and The Quackenbirdt; `cloakanddagger`; `deadringer`) and `disguisekit` (`v_pda_spy.mdl`), loaded and compiled directly with embedded `draw`/`idle`/`holster` sequences. Only modified standalone groups are recompiled and packed (preserving nested paths such as `models/workshop_partner/...`).
- Watch companion preview (`CompanionPicker.tsx`): preview any of the 3 Spy watches alongside a Spy `Primary`/`Secondary`/`Melee` weapon in `idle` pose using each group's saved settings (persisted as `spyWatchCompanionGroup` in `workspace.json`).
- Frameless window chrome with custom titlebar window controls (`WindowControls.tsx`: minimize, maximize/restore, close, drag region, focus dimming, and outer border when unmaximized).
- Compiler build status polling (`BuildStatusSnapshot`, `get_build_status` IPC command) with run ID tracking and settlement guards in `src-tauri/src/compiler/mod.rs` and `src/components/BuildVpkModal.tsx`.

### Fixed
- Handled Valve's inherent `flip_viewmodel = 1` attribute on Sniper's Huntsman and Fortified Compound (`items_game.txt`) in both the 3D preview and `qc_patcher.rs` (`x_position`, `y_rotation`, and `z_rotation` conjugated across X) so offsets match the preview and every other weapon.
- Synchronized viewport HUD/overlay React state inside `ResizeObserver` via `flushSync` and skipped duplicate animation-loop renders right after resize, preventing 1-frame HUD/crosshair lag during window and pane resizing.
- Tightened `collect_declared_sequences` in `src-tauri/src/compiler/qc_patcher.rs` to require whitespace or quotes after `$sequence`.

### Changed
- Replaced animated pane width transitions with instant layout + `usePresence` fade-out overlays (`PANE_FADE_MS = 140`) for smoother sidebar/inspector toggling.
- Simplified `StudioHeader.tsx` (removed the redundant custom-VPK overlay label) and preserved compatibility with Horsie's original `.bat` files by omitting standalone `v_models` groups from exported `settings_<class>.txt`.
- Updated `src-tauri/capabilities/default.json` with window control permissions (`allow-start-dragging`, `allow-minimize`, `allow-toggle-maximize`, `allow-close`, `allow-is-maximized`, `allow-is-focused`).

### Known Issues
- With `cl_flipviewmodels 1`, TF2 hides the physical Spy watch cloak meter markings / blue screen overlay (`controlpanel0` VGUI panel) except briefly while holstering (known stock TF2 limitation).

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
