# TF2 Viewmodel Studio — TODO

## Active Milestone: Public Open-Source Windows Release Readiness (`v0.1.0`)
- [x] **Licensing & repo hygiene (Automated)**
  - [x] Removed unlicensed `CrowbarDecompiler.exe` and Valve-derived `acr_idle.smd`/`eternal_idle.smd` from `src-tauri/resources/` and `tauri.conf.json`; added external Crowbar picker banner (Quick + Advanced tabs) in `BuildVpkModal.tsx` and disabled unavailable Spy idle toggle cleanly
  - [x] Added root `LICENSE` (MIT), `THIRD_PARTY_NOTICES.md`, `README.md`, and `src-tauri/Cargo.toml` metadata (`npchc`)
  - [x] Initialized local `.git` repository (`main`, `.gitignore` excludes `tools/` & `release/`) and added `.github/workflows/ci.yml`
- [x] **Release defaults & automated tests**
  - [x] Switched default UI language in `src/App.tsx` to OS-locale auto-detect (`ru` if Russian, else `en`)
  - [x] Added 17 frontend unit tests (`scripts/run-tests.mjs` + `tests/{sourceMath,presetCodec,weaponMapping,history}.test.ts`)
  - [x] Verified `npm test` (17/17), `npm run build` (0 errors), `npm run test:rust` (49/49 passed, 0 warnings), and both ignored TF2 tests (`studiomdl` parity + E2E)
- [x] **Packaging & GitHub Release (`v0.1.0`)**
  - [x] Built `release/` artifacts (`TF2 Viewmodel Studio_0.1.0_x64-setup.exe`, clean `TF2-Viewmodel-Studio-0.1.0-win64-portable.zip`, `SHA256SUMS.txt`)
  - [x] Committed, pushed `main` + `v0.1.0` tag to `https://github.com/npchc/tf2-viewmodel-studio`, passed CI, and published GitHub Release `v0.1.0`
  - [x] Added VirusTotal links & captured 4 EN desktop screenshots (`docs/screenshots/01..04-*.png`)
- [x] **Remaining manual publish step**
  - [x] Update GitHub Social Preview with `docs/media/github-social-preview.png` (optional: add in-game TF2 before/after shots)
- [ ] **Next Update Backlog (`v0.1.1` / `v0.2`)**
  - [x] **Bug**: Fix `Badwater` / `Process` skyboxes not rendering in `src/viewport/environment.ts` (`buildCubeTextureFromPayload` passes plain `{ data, width, height }` instead of `THREE.DataTexture` to `THREE.CubeTexture` under Three.js `0.188.0`); re-capture `docs/screenshots/02-hud-skybox.png`
  - [x] Rebuild release so `authors = ["npchc"]` from `src-tauri/Cargo.toml` is embedded in the binary
  - [x] Polish minor Russian label truncation in sidebar at `1440×900` (`Поджигате...`, `Двустволки...`)
  - [x] Replace `"csp": null` in `src-tauri/tauri.conf.json` with a strict CSP
  - [ ] Optional: native Rust `MDL → QC+SMD` exporter to eliminate external `CrowbarDecompiler.exe`
  - [ ] Optional: clean-PC manual smoke test (no `workspace.json`, non-ASCII/multi-drive Steam paths, missing SDK tools UX)

## Completed Phases

### Phase 1: MVP 3D Preview & Horsie Compatibility (Done)
- [x] Tauri v2 + React 19 + TypeScript + Tailwind CSS v4 + Three.js workspace
- [x] Steam/TF2 auto-detection and layered VPK filesystem (`steam.rs`, `vpk_fs.rs`)
- [x] Source Engine 1 binary parsers (`mdl.rs`, `vvd.rs`, `vtx.rs`, `vtf.rs`, `vmt.rs`) + Bonemerge & animation frame evaluation
- [x] Horsie 9-class weapon catalog and bidirectional `settings_<class>.txt` parser/patcher
- [x] Three.js Source viewport (exact 4:3 FOV math, 3D gizmo, Ghost overlay, flip, minmode, aspect ratio, crosshair)

### Phase 2: GPU Animations, Live Horsie Flags & Calibration (Done)
- [x] GPU `THREE.SkinnedMesh` rig + full-sequence keyframe streaming (`load_viewmodel_rig_cmd`, `load_sequence_keyframes_cmd`)
- [x] Live 0ms `remove_left_arm` / Huntsman `remove_right_arm` masking, `Static_*` idle freeze, `Hidden` + `Keep_*_visible` per animation role, and speed controls
- [x] Official Valve `min_viewmodel_offset` parsing from `scripts/items/items_game.txt` (deterministic `BTreeMap` prefab resolution)

### Phase 3: 1-Click VPK Compiler (Done)
- [x] Generated `src-tauri/src/horsie/compiler_rules.json` via `scripts/extract-horsie-rules.mjs`
- [x] Rust compiler pipeline (`src-tauri/src/compiler/`): cached Crowbar decompilation with `CrowbarSettingsGuard`, ASCII fallback dirs, QC/SMD patcher, Fixed/Custom animation VPK layering, `studiomdl.exe` (`x64`/`x86`), `vpk.exe`, process cancellation, and atomic output handling
- [x] `cfg/valve.rc` conflict scanner + idempotent marker patching + `BuildVpkModal` UI (`Quick Build` / `Advanced`)
- [x] `mastercomfig`-aware `autoexec.cfg` preload helpers (`update_autoexec_preload`, `remove_autoexec_preload`) and decompile cache clearing (`clear_decompile_cache_cmd`)

### Phase 4: Presets & Shareable Codec (Done)
- [x] Scope-aware preset library (`group` / `class` / `full`) with built-ins, user preset CRUD persisted in `workspace.json`, and batch apply
- [x] Versioned shareable preset codec (`src/presetCodec.ts`: `TF2VM1:` / `TF2VM1Z:` with validation, clamping, and size caps)
- [x] Quick preset switcher (`PresetSwitcher.tsx`) and 30-step coalesced Undo stack (`src/history.ts`, `Ctrl+Z`)

### Phase 5: Empirical `studiomdl` Parity, UX Simplification & RU/EN i18n (Done)
- [x] Verified `$append origin/angles` against real local `studiomdl.exe` — fixed Euler order (`'YXZ'` → `'YZX'`) and matrix composition (`T * R` → `R * T`)
- [x] Replaced `round_i32()` truncation in `qc_patcher.rs` with 3-decimal float formatting (`format_qc_num`)
- [x] Local-space lerp/slerp + FK bonemerge playback, fixed `cl_flipviewmodels` culling & gizmo proxy, Gunslinger arm replacement & Hot Hand bodygroup override
- [x] Typed RU/EN i18n (`src/i18n/`), `Simple` / `Pro` progressive disclosure, `Escape`/backdrop modal close, and `?` shortcuts cheat sheet

### Phase 6: Design System & UI Refactor (Done)
- [x] Graphite neutral ramp + single TF2 ochre-amber accent, semantic status tokens, 3D axis colors, and offline `@fontsource/inter` + `@fontsource/jetbrains-mono` in `src/index.css`
- [x] Shared primitives in `src/components/ui/` (no native OS `<select>`/`checkbox`)
- [x] Extracted `StudioHeader`, `BootScreen`, `Toast`, `ViewportOverlays`; resizable sidebars; unified `ModalShell` across 5 modals (`SettingsModal`, `BuildVpkModal`, `PresetsModal`, `ImportExportModal`, `ShortcutsModal`)

### Phase 7: TF2 Environment, Graphics Detection, Live HUD & Model Picker (Done)
- [x] Offline TF2 graphics & viewmodel CVar auto-detection (`src-tauri/src/source/graphics.rs`, `src/viewport/graphicsProfile.ts`, `src/cameraConfig.ts`, `DetectedCameraBanner.tsx`)
- [x] Live TF2 VGUI HUD preview (`.res`, fonts, VTFs) and class emblems (`src-tauri/src/source/hud.rs`, `Tf2HudOverlay.tsx`, `ClassEmblemProvider`)
- [x] Curated TF2 VPK skyboxes (`badwater`, `process`) alongside `studio` and `grid` (`src-tauri/src/source/environment.rs`, `src/viewport/environment.ts`)
- [x] VPK weapon browser and Horsie group mapping/alias resolver (`ModelPicker.tsx`, `src/weaponMapping.ts`, persisted `previewModelsByGroup`)
- [x] Windows release launcher & freshness checker (`Launch TF2 Viewmodel Studio.bat`, `scripts/launch.ps1`)
- [x] Current Rust test suite: 51 `#[test]` functions across `src-tauri/src/` (49 active, 2 `#[ignore]` TF2 compiler/parity tests)

## Intentionally Removed
- TF2 `-netconport` Live Sync (`netcon.rs` and `LiveSyncModal`) was intentionally removed — do not re-introduce without explicit request.
