# CODEMAP — TF2 Viewmodel Studio

## Stack & Commands
- **Desktop shell / backend**: Tauri v2, Rust (`stable-x86_64-pc-windows-msvc`, edition 2021), `serde`, `byteorder`, `base64`, `texture2ddecoder`, `thiserror`, `winreg`
- **Frontend**: React 19, TypeScript 5.8, Vite 6, Tailwind CSS v4, Three.js 0.188, Lucide Icons, `@fontsource/inter`, `@fontsource/jetbrains-mono`
- **Scripts** (`package.json`):
  - `npm run dev` — Vite dev server (`http://127.0.0.1:1420`)
  - `npm run typecheck` — `tsc --noEmit`
  - `npm run check:docs` — verify versions, repo paths, and IPC list (`scripts/check-docs.mjs`; pass `--write` via `npm run check:docs:write` to sync IPC list)
  - `npm test` — frontend unit tests (`scripts/run-tests.mjs` via `esbuild` + `node --test`)
  - `npm run build` — `tsc --noEmit && vite build`
  - `npm run tauri:dev` — `scripts/tauri-env.ps1 -Mode dev`
  - `npm run tauri:build` — `scripts/tauri-env.ps1 -Mode build`
  - `npm run test:rust` — `scripts/tauri-env.ps1 -Mode test` (`cargo test -- --nocapture`)
- **Ignored TF2 compiler E2E tests** (run inside `src-tauri/` with MSVC env from `scripts/tauri-env.ps1`):
  - `cargo test -- --ignored test_real_end_to_end_vpk_build_scout_and_sniper_huntsman`
  - `cargo test -- --ignored test_studiomdl_origin_angles_parity_and_floats`
- **Launcher**: `Launch TF2 Viewmodel Studio.bat` → `scripts/launch.ps1` (`auto`, `dev`, `rebuild`, `shortcut`, `check`, `silent`, `help`)

## Entry Points
- **Frontend**: `index.html` → `src/main.tsx` → `src/App.tsx`
- **Rust / Tauri**: `src-tauri/src/main.rs` → `src-tauri/src/lib.rs`
- **Rule extraction (offline dev script)**: `scripts/extract-horsie-rules.mjs` (reads read-only `tools/horsies-viewmodel-editor/_dev/batch/*.bat` → writes `src-tauri/src/horsie/compiler_rules.json`)

## Feature Map
| Area | Files |
| :--- | :--- |
| Steam/TF2 discovery & file-lock checks | `src-tauri/src/steam.rs` |
| Layered VPK filesystem (`tf/custom/*` → stock VPKs) & Casual Preloader detection | `src-tauri/src/vpk_fs.rs` |
| Compatibility diagnostics report (`tf/custom`, preloaders, per-class audit) | `src-tauri/src/diagnostics.rs` |
| Source Engine 1 binary parsers (`mdl`, `vvd`, `vtx`, `vmt`, `vtf`) | `src-tauri/src/source/{mdl,vvd,vtx,vmt,vtf}.rs` |
| Official Valve `min_viewmodel_offset` & weapon metadata (`items_game.txt`) | `src-tauri/src/source/items_game.rs` |
| Rig assembly, bonemerge, animation keyframes & arm overrides | `src-tauri/src/source/mod.rs` |
| Curated TF2 skyboxes (`badwater`, `process`) & lighting rig | `src-tauri/src/source/environment.rs`, `src/viewport/environment.ts` |
| TF2 graphics & viewmodel CVar auto-detection | `src-tauri/src/source/graphics.rs`, `src/viewport/graphicsProfile.ts`, `src/cameraConfig.ts`, `src/components/DetectedCameraBanner.tsx` |
| Live TF2 VGUI HUD preview (`.res`, fonts, VTFs) & class emblems | `src-tauri/src/source/hud.rs`, `src/components/Tf2HudOverlay.tsx`, `src/components/ui/Tf2ClassIcons.tsx` |
| Horsie 9-class catalog, `settings_<class>.txt` round-trip & compiler rules | `src-tauri/src/horsie/{mod,catalog,settings,compiler_rules}.rs`, `src-tauri/src/horsie/compiler_rules.json` |
| 1-click VPK compiler pipeline, QC/SMD patcher & Crowbar/SDK resolver | `src-tauri/src/compiler/{mod,pipeline,qc_patcher,tools}.rs`, `src/buildPlan.ts`, `src/components/BuildVpkModal.tsx` |
| 3D Viewport, `studiomdl` math parity, GPU `SkinnedMesh` & gizmo | `src/viewport/ViewmodelViewport.tsx`, `src/viewport/sourceMath.ts`, `src/components/ViewportToolbar.tsx`, `src/components/ViewportOverlays.tsx` |
| VPK weapon model picker & Horsie group mapping/alias resolution | `src/components/{ModelPicker,CompanionPicker}.tsx`, `src/weaponMapping.ts` |
| Scope-aware presets, shareable codec (`TF2VM1:` / `TF2VM1Z:`) & Undo | `src/presets.ts`, `src/presetCodec.ts`, `src/components/PresetSwitcher.tsx`, `src/components/PresetsModal.tsx`, `src/history.ts` |
| Studio shell, sidebar, inspector & utility modals | `src/App.tsx`, `src/components/{StudioHeader,WindowControls,BootScreen,Toast,ClassWeaponSidebar,InspectorPanel,SettingsModal,ImportExportModal,ShortcutsModal}.tsx` |
| Design tokens & shared UI primitives | `src/index.css`, `src/components/ui/{Badge,BrandMark,Button,Collapsible,LogViewer,ModalShell,NumberInput,Popover,PrecisionSlider,ResizeHandle,SegmentedControl,Select,Switch,Tf2ClassIcons}.tsx`, `src/components/ui/{index,usePresence}.ts` |
| Typed RU/EN i18n | `src/i18n/{index.tsx,types.ts,ru.ts,en.ts}` |
| Frontend types & Tauri IPC wrapper | `src/types.ts`, `src/api.ts`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` |

## Registered Tauri IPC Commands
<!-- IPC_COMMANDS:START -->
<!-- Auto-generated from src-tauri/src/lib.rs by scripts/check-docs.mjs (28 commands) -->
`cancel_vpk_build`, `clear_decompile_cache_cmd`, `detect_tf2`, `detect_tf2_graphics_cmd`, `export_compatibility_report_cmd`, `export_horsie_file`, `get_catalog`, `get_vpk_build_status`, `inspect_anim_vpk`, `inspect_compiler_env`, `list_installed_huds_cmd`, `list_vpk_weapons`, `load_class_emblems_cmd`, `load_hud_preview_cmd`, `load_map_environment_cmd`, `load_sequence_keyframes_cmd`, `load_viewmodel_mesh`, `load_viewmodel_rig_cmd`, `load_workspace_state`, `mount_tf2`, `parse_horsie_file`, `read_text_file`, `remove_autoexec_preload`, `reveal_in_explorer`, `save_workspace_state`, `start_vpk_build`, `update_autoexec_preload`, `write_text_file`
<!-- IPC_COMMANDS:END -->

## Bundled Resources (`src-tauri/resources/` via `src-tauri/tauri.conf.json`)
- `preload_files/maps/preload_room.bsp`, `preload_files/cfg/horsies_viewmodel_editor/preloading.cfg`, `preload_files/LICENSE` (MIT, `a-horsey` 2022)
- App icons: `src-tauri/icons/{32x32.png,128x128.png,icon.ico,app-icon.svg}`
- **External (not bundled)**: `CrowbarDecompiler.exe` (user-supplied via `BuildVpkModal`), optional `extra_animation_fixes/{acr_idle,eternal_idle}.smd`

## Tests, CI & Release Tooling
- Frontend unit tests: `scripts/run-tests.mjs`, `tests/{sourceMath,presetCodec,weaponMapping,history,environment,buildPlan}.test.ts`
- Doc & manifest checker: `scripts/check-docs.mjs`
- Release scripts: `scripts/release.ps1`, `scripts/package-release.ps1`
- CI & auto-release: `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `.github/ISSUE_TEMPLATE/bug_report.md`
- Project skill: `.agents/skills/tf2-qa-screenshots/SKILL.md`
- Media generator: `scripts/render-media.mjs` (`docs/screenshots/` → `docs/media/`)
- Docs: `LICENSE`, `THIRD_PARTY_NOTICES.md`, `README.md`, `CHANGELOG.md`, `AGENTS.md`, `docs/{SPEC,TODO}.md`
