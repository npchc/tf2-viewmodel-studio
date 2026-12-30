# TF2 Viewmodel Studio — Specification

## Goal
Public open-source **Windows** desktop 3D visual viewmodel customizer for Team Fortress 2 featuring:
- Real-time Source Engine 1 preview using assets read directly from the user's local TF2 installation.
- Bidirectional compatibility with **Horsie's Viewmodel Editor** (`settings_<class>.txt`).
- Native 1-click VPK compilation via external user-supplied `CrowbarDecompiler.exe` and local TF2 SDK tools (`studiomdl.exe`, `vpk.exe`).

**Asset & licensing policy**: Zero Valve assets and zero unlicensed binaries (`CrowbarDecompiler.exe`, decompiled Spy `.smd` fixes) are bundled or redistributed. Local TF2 files (`tf2_misc_dir.vpk`, `tf2_textures_dir.vpk`, `tf/custom/*`, `tf/cfg/*`) are read strictly from disk on the user's machine. External reference scripts under `tools/` are gitignored and never shipped.

## Tech Stack
- **Shell & Backend**: Tauri v2, Rust (`stable-x86_64-pc-windows-msvc`, edition 2021)
- **Frontend**: React 19, TypeScript 5.8, Vite 6, Tailwind CSS v4, Three.js 0.188, Lucide Icons, offline `@fontsource/inter` + `@fontsource/jetbrains-mono` (`latin` + `cyrillic`)
- **State Persistence**: `workspace.json` in Tauri `app_data_dir()` (settings by class, raw templates, build options, user presets, active preset ID, language, `uiMode`, camera, `previewModelsByGroup`). Decompile cache lives in `%LOCALAPPDATA%\tf2-viewmodel-studio\decompile_cache_v1`.

## Architecture
- **Steam & VFS**:
  - `src-tauri/src/steam.rs`: TF2 path detection (Windows Registry + `libraryfolders.vdf` + manual override), `bin/x64` vs `bin` tool resolution, and Windows sharing/lock detection (`ERROR_SHARING_VIOLATION` / `ERROR_LOCK_VIOLATION`).
  - `src-tauri/src/vpk_fs.rs`: Layered virtual filesystem (`tf/custom/*.vpk` and custom dirs → `tf2_misc_dir.vpk` / `tf2_textures_dir.vpk`).
- **Source Engine 1 Loaders & Parsers** (`src-tauri/src/source/`):
  - `mdl.rs`, `vvd.rs`, `vtx.rs`: StudioHDR v48 models, bones, bodyparts, skin families, `$includemodel`, sequences, vertex fixups, optimized triangle strips, and frame animation evaluation.
  - `vmt.rs`, `vtf.rs`: Material KeyValues (`$basetexture`, `$bumpmap`, `$translucent`, `$alphatest`, phong/rimlight/envmap) and VTF RGBA decoding.
  - `items_game.rs`: Deterministic `BTreeMap` prefab resolution for official Valve `min_viewmodel_offset` vectors and weapon metadata.
  - `mod.rs`: GPU `THREE.SkinnedMesh` rig assembly (`load_viewmodel_rig`), full-sequence local-space keyframe streaming (`load_sequence_keyframes`), legacy CPU loader (`load_viewmodel` for cross-verification), and special arm overrides (Gunslinger replaces `c_engineer_arms.mdl`; Hot Hand sets `righthand = 1` on `c_pyro_arms.mdl`).
  - `environment.rs`: Curated TF2 VPK skyboxes (`badwater` → `sky_hydro_01`, `process` → `sky_trainyard_01`), normalized to 512px cube-face RGBA textures.
  - `graphics.rs`: Offline best-effort detector for TF2 graphics & viewmodel CVars (`mat_phong`, `mat_bumpmap`, `mat_picmip`, `mat_filtertextures`, `mat_specular`, `r_rimlight`, `mat_dxlevel`, `mat_forceaniso`, `viewmodel_fov`, `fov_desired`, `min_viewmodels`, `flip_viewmodels`, `r_drawviewmodel`, per-class overrides, `mastercomfig` preset). Precedence starts at Windows Registry `HKCU\Software\Valve\Source\tf\Settings` → `tf/cfg/video.txt` → user/mastercomfig `.cfg` files.
  - `hud.rs`: Reads stock and custom TF2 HUDs (`stock`, `custom:dir:<name>`, `custom:vpk:<name>`) including `info.vdf`, VGUI `.res` layouts, fonts, VTF textures, and class emblems.
- **Horsie Layer** (`src-tauri/src/horsie/`):
  - `catalog.rs`: 9-class TF2 weapon group catalog mapped to `c_*_arms.mdl` + `c_*.mdl` models and sequence roles.
  - `settings.rs`: Bidirectional parser, serializer, and template-preserving in-place patcher for `settings_<class>.txt` (preserves `&::<group>` tags).
  - `compiler_rules.rs` + `compiler_rules.json`: Generated offline by `scripts/extract-horsie-rules.mjs` from read-only `tools/horsies-viewmodel-editor/_dev/batch/*.bat` (per-group animation roles and per-class weightlists).
- **VPK Compiler Pipeline** (`src-tauri/src/compiler/`):
  - `tools.rs`: Resolves `studiomdl.exe`/`vpk.exe` (`x64`/`x86`), external user-supplied `CrowbarDecompiler.exe` (or local `tools/` in dev/test), MIT preload assets, optional external Spy idle fixes, ASCII fallback working directories, and `CrowbarSettingsGuard` (`%APPDATA%\CrowbarDecompiler 0.71\Crowbar Settings.xml` backup/restore).
  - `qc_patcher.rs`: Patches QC/SMD files preserving 3-decimal floats (`format_qc_num`), exact Huntsman `remove_right_arm` Sniper `_R` bones, sequence blend removal, Spy idle fixes, particle strips, and idempotent marker-based `cfg/valve.rc` / `autoexec.cfg` patching.
  - `pipeline.rs`: Orchestrates Stock → Fixed → Custom VPK layering, cached Crowbar decompilation (`TempDirGuard` / `TempFileGuard` cleanup), `studiomdl.exe`, `vpk.exe`, optional preload staging (`preload_room.bsp`, `preloading.cfg`), conflict detection, cancellation (`taskkill /F /T /PID`), and progress/log events.
- **Frontend** (`src/`):
  - `viewport/sourceMath.ts`: Source 4:3 FOV projection (`CalcFovY`), `$append` transform parity, `valveMinmodeToThree`, animation role detection, and live `Hidden` / `Keep_*_visible` / `Static_*` preview evaluation.
  - `viewport/ViewmodelViewport.tsx`: Three.js renderer with GPU `SkinnedMesh` local-space lerp/slerp + FK bonemerge, 0ms weightlist triangle masking (unmasked Ghost overlay), `TransformControls` gizmo (safe under `cl_flipviewmodels` and `(0,0,0)`), aspect letterboxing, crosshair overlay, and backdrop modes (`studio`, `grid`, `badwater`, `process`).
  - `viewport/environment.ts` & `viewport/graphicsProfile.ts`: CubeTexture skybox builder, lighting rig, and effective texture/shading profile resolution from detected TF2 CVars.
  - `components/`: Dark graphite studio UI built on `src/components/ui/` primitives (no native `<select>`/`checkbox`), `Simple`/`Pro` progressive disclosure, `RU`/`EN` i18n, live VGUI `Tf2HudOverlay`, `DetectedCameraBanner`, `ModelPicker` (powered by `weaponMapping.ts`), `PresetSwitcher` + `PresetsModal` (scope-aware built-in/user presets + `TF2VM1:`/`TF2VM1Z:` codec in `presetCodec.ts`), `BuildVpkModal`, `SettingsModal`, `ImportExportModal`, `ShortcutsModal`, and 30-step coalesced Undo (`history.ts`).

## Coordinate & `$append` Transform Parity
Horsie modifies `c_<class>_animations.mdl` via:
`$append <sequence> origin <X_position> <Y_position> <Z_position> angles <X_rotation> <Y_rotation> <Z_rotation>`

Empirically verified against local TF2 `studiomdl.exe` (`src/viewport/sourceMath.ts`):
- Local origin shift in Three.js camera space: `localPosition = (xPosition, -zPosition, -yPosition)` (`+X` right, `+Y` forward/away = `-Z`, `+Z` down = `-Y`).
- Angles (degrees), intrinsic Euler order `'YZX'` (`R_y(yaw) * R_z(roll) * R_x(pitch)`):
  - `xRotation` (pitch): `+` pitches barrel down (`-rotX`).
  - `yRotation` (roll): `+` rolls CCW from viewer (`+rotZ`).
  - `zRotation` (yaw): `+` yaws barrel left / CCW from above (`+rotY`).
- Matrix composition in `studiomdl.exe` is `M = R * T(localPos)` (origin offset is rotated by `R` around camera origin `(0, 0, 0)`), matching Three.js `position = R * localPosition`, `quaternion = R`.
- `qc_patcher.rs` formats numbers with up to 3 decimals (trailing zeros stripped) to match `studiomdl.exe` without integer truncation.

## Out of Scope / Intentionally Removed
- TF2 `-netconport` Live Sync (`netcon.rs` and `LiveSyncModal`) was intentionally removed and is not part of the product architecture.

## Status & Next Milestone
Core functionality (preview, VPK compiler, HUD/graphics/skybox preview, presets, i18n, and design system) is implemented. The active milestone is **Public Open-Source Windows Release Readiness** — see [TODO.md](./TODO.md) for concrete release blockers and checklist items.
