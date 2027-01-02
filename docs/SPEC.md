# TF2 Viewmodel Studio — Specification

For file locations, scripts, and registered IPC commands, see [CODEMAP.md](../CODEMAP.md). For active bugs and planned work, see [TODO.md](./TODO.md).

## Goal & Asset Policy
Public open-source **Windows** desktop 3D visual viewmodel customizer for Team Fortress 2 featuring:
- Real-time Source Engine 1 preview using assets read directly from the user's local TF2 installation.
- Bidirectional compatibility with **Horsie's Viewmodel Editor** (`settings_<class>.txt`).
- Native 1-click VPK compilation via external user-supplied `CrowbarDecompiler.exe` and local TF2 SDK tools (`studiomdl.exe`, `vpk.exe`).

**Asset & licensing policy**: Zero Valve assets and zero unlicensed binaries (`CrowbarDecompiler.exe`, decompiled Spy `.smd` fixes) are bundled or redistributed. Local TF2 files (`tf2_misc_dir.vpk`, `tf2_textures_dir.vpk`, `tf/custom/*`, `tf/cfg/*`) are read strictly from disk on the user's machine. External reference scripts under `tools/` are gitignored and never shipped.

## Core Contracts
- **State persistence**: `workspace.json` under Tauri `app_data_dir()` stores settings by class, raw templates, build options (including optional `autoNameFromLayers`), user presets, active preset ID, language, `uiMode`, camera, `previewModelsByGroup`, and `spyWatchCompanionGroup`. Decompile cache lives under `%LOCALAPPDATA%\tf2-viewmodel-studio\decompile_cache_v1`.
- **VFS layering order**: `tf/custom/*.vpk` and custom directories override stock `tf2_misc_dir.vpk` / `tf2_textures_dir.vpk`.
- **Arm & bodygroup overrides**: Engineer Gunslinger replaces `c_engineer_arms.mdl`; Pyro Hot Hand sets `righthand = 1` on `c_pyro_arms.mdl`; arm masking (`remove_left_arm`, Sniper Huntsman `remove_right_arm`) and sequence roles derive from `src-tauri/src/horsie/compiler_rules.json`.
- **Graphics CVar precedence**: Windows Registry `HKCU\Software\Valve\Source\tf\Settings` → `tf/cfg/video.txt` → user/`mastercomfig` `.cfg` files (best-effort offline detection).
- **Horsie round-trip**: `settings_<class>.txt` parser/patcher preserves exact `&::<group>` tags and surrounding templates in place.
- **Standalone legacy `v_models` (Spy watches & Disguise Kit)**:
  - Groups carrying `standalone_v_models` (`inviswatch` covering stock `v_watch_spy.mdl`, `v_ttg_watch_spy.mdl`, and `workshop_partner/weapons/v_models/v_hm_watch/v_hm_watch.mdl`; `cloakanddagger` → `v_watch_leather_spy.mdl`; `deadringer` → `v_watch_pocket_spy.mdl`; `disguisekit` → `v_pda_spy.mdl`) are loaded directly without bonemerge using their embedded `draw`/`idle`/`holster` sequences.
  - Only modified standalone groups are recompiled and packed (`.mdl` + `.vvd` + `.dx90.vtx` preserving nested paths such as `models/workshop_partner/...`), avoiding unnecessary overrides of untouched watches or third-party skins.
  - They are intentionally omitted from exported `settings_<class>.txt` to keep original Horsie's Viewmodel Editor `.bat` files compatible; Studio persists them in `workspace.json` and `TF2VM1:` presets.
  - **Companion preview**: Only the 3 watch groups (`inviswatch`, `cloakanddagger`, `deadringer`) support pairing with a Spy `Primary`/`Secondary`/`Melee` weapon in `idle` pose using that group's saved settings (preserved during `Compare Stock`). `disguisekit` (`v_pda_spy.mdl`) is excluded because it occupies slot 4 with a right-hand model.
  - **Known limitations**: With `cl_flipviewmodels 1`, TF2 hides the physical watch cloak meter markings / blue screen overlay (`controlpanel0` VGUI panel) except briefly while holstering (known stock TF2 limitation). Live Valve Casual (`sv_pure 1`) verification was performed with Casual Preloader (`_casual_preloader_dir.vpk`) installed.
- **Compiler safety**:
  - `CrowbarSettingsGuard` backs up and restores `%APPDATA%\CrowbarDecompiler 0.71\Crowbar Settings.xml` on `Drop`.
  - `studiomdl.exe` / `vpk.exe` run inside ASCII fallback working directories to support non-ASCII/Unicode user paths.
  - Preload patching leaves foreign `cfg/valve.rc` files untouched by default, uses idempotent markers, and targets `tf/cfg/overrides/autoexec.cfg` when `mastercomfig` is detected.
  - Windows file locks (`ERROR_SHARING_VIOLATION` / `ERROR_LOCK_VIOLATION`) are detected and surfaced clearly; temp build artifacts are cleaned via `TempDirGuard` / `TempFileGuard`.
  - **Build provenance & safe cleanup**: Every compiled VPK embeds `tf2vm_manifest.json` (schema v1: Studio version, UTC timestamp, output name, per-class source attribution, skipped `$includemodel` packs, standalone `v_models`, separated-hub sub-MDLs, and effective build options) alongside a human-readable `readme.txt` keeping `STUDIO_VPK_MARKER` on line 1. `is_studio_output()` / `is_studio_output_dir()` allow `tf2vm_manifest.json`, catalog standalone Spy `v_models`, and validated manifest-declared hub sub-MDL model assets while still rejecting Casual Preloader and any third-party/non-model file. Default output name remains `__Horsie'sViewmodelEditor.vpk`; opt-in auto-naming produces `__TF2VM_<tokens>.vpk` (preserving leading `!` priority prefixes, normalizing/hashing tokens, capping stem length at 64 chars) and may remove explicitly listed previous Studio-only `.vpk` files in the same output folder **after** atomic installation succeeds.
- **Skyboxes & Three.js upload**: `src-tauri/src/source/environment.rs` normalizes curated skyboxes (`badwater` → `sky_hydro_01`, `process` → `sky_trainyard_01`) to 512px RGBA faces. In `src/viewport/environment.ts`, faces must be wrapped in `THREE.DataTexture` (Three.js 0.188 checks `image[0].isDataTexture` for `CubeTexture` raw RGBA upload).
- **Preset codec**: Share codes use versioned prefixes `TF2VM1:` / `TF2VM1Z:` with validation, clamping, and size caps (`src/presetCodec.ts`).
- **CSP**: `src-tauri/tauri.conf.json` enforces a strict Content Security Policy (allowing `'self'`, `'unsafe-inline'` styles, `data:` images/fonts, and `ipc:` / `http://ipc.localhost`).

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
- `src-tauri/src/compiler/qc_patcher.rs` formats numbers with up to 3 decimals (trailing zeros stripped) via `format_qc_num` to match `studiomdl.exe` without integer truncation.
- **Inherent item flip (`flip_viewmodel = 1`)**: Valve's `items_game.txt` marks `weapon_huntsman` (Huntsman & Fortified Compound) with `"flip_viewmodel" "1"`, mirroring the first-person viewmodel horizontally across X (inverting `cl_flipviewmodels`). The preview flips the raw model and `min_viewmodel_offset` inside `customRoot`/`ghostRoot`, and `qc_patcher.rs` conjugates `$append origin/angles` by `S_x = diag(-1, 1, 1)` (`x_position`, `y_rotation`, `z_rotation` negated) for `sniper::huntsman` and `sniper::huntsmaninspect` so user offsets match the preview and every other weapon.

## Out of Scope / Intentionally Removed
- TF2 `-netconport` Live Sync (`netcon.rs` and `LiveSyncModal`) was intentionally removed and is not part of the product architecture.
