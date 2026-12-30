# Changelog

All notable changes to **TF2 Viewmodel Studio** are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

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
