# TF2 Viewmodel Studio — Agent Profile

## What This Project Is
Public open-source **Windows** desktop app for customizing Team Fortress 2 viewmodels in real time:
- Source Engine 1 3D preview (Tauri v2 + Rust backend, React 19 + TypeScript + Vite + Tailwind CSS v4 + Three.js frontend).
- Bidirectional compatibility with **Horsie's Viewmodel Editor** (`settings_<class>.txt`).
- Built-in 1-click VPK compiler (external user-supplied `CrowbarDecompiler.exe` + local TF2 `studiomdl.exe` + `vpk.exe`).
- Live TF2 config/graphics/HUD/skybox preview read directly from the user's local TF2 installation.

**Current focus**: Post-`v0.1.0` public open-source maintenance on GitHub (next: fix `Badwater`/`Process` skybox bug, minor RU label polish, strict CSP, repeatable CI releases).

**Maintainer note**: The owner (`npchc`) is new to GitHub releases, licensing audits, and release DevOps. Keep explanations simple, provide ready-to-paste text/commands, never assume platform familiarity, and never push tags, delete repos, or publish externally without explicit confirmation.

See [CODEMAP.md](./CODEMAP.md) for file locations and IPC commands, [docs/SPEC.md](./docs/SPEC.md) for architecture and math contracts, [docs/TODO.md](./docs/TODO.md) for completed work and next-release bugs, and [CHANGELOG.md](./CHANGELOG.md) for version history.

## Release Automation & Skills
- **Local skill**: `.agents/skills/tf2-qa-screenshots/SKILL.md` (verified `cua-driver` desktop screenshots + `workspace.json` SHA-256 restore + ignored `studiomdl` parity/E2E checks).
- **Global skills** (`~/.gemini/config/skills/`): `oss-release-guard` (licensing/security/hygiene audit before publishing) and `release-publish` (version bump, CI Draft Release, GitHub copy-paste cards).
- **Release pipeline**: `scripts/release.ps1 -Version X.Y.Z` syncs versions & runs checks; pushing tag `vX.Y.Z` triggers `.github/workflows/release.yml` to build on `windows-latest` and open a Draft GitHub Release with `setup.exe`, clean `portable.zip`, and `SHA256SUMS.txt`.

## Workspace State
- GitHub repository: `https://github.com/npchc/tf2-viewmodel-studio` (`main`, `sha1` object format; tag `v0.1.0` published).
- Target OS & toolchain: Windows only, `stable-x86_64-pc-windows-msvc` ([src-tauri/rust-toolchain.toml](./src-tauri/rust-toolchain.toml)). Always invoke Cargo/Tauri through [scripts/tauri-env.ps1](./scripts/tauri-env.ps1) (or the matching `npm run` scripts) so MSVC `link.exe` and Windows SDK paths are configured.
- Runtime app state is persisted as `workspace.json` under Tauri's `app_data_dir()` (`src-tauri/src/commands.rs`). Decompile cache lives under `%LOCALAPPDATA%\tf2-viewmodel-studio\decompile_cache_v1`.
- Staged release outputs go in gitignored `release/`.

## Non-Negotiable Rules & Invariants
1. **Zero Valve assets**: Never bundle or redistribute Valve assets, VPK contents, textures, models, or maps. Read everything from the user's local Steam/TF2 installation (`tf2_misc_dir.vpk`, `tf2_textures_dir.vpk`, `tf/custom/*`, `tf/cfg/*`).
2. **`tools/` is read-only external reference**: `tools/horsies-viewmodel-editor/` is gitignored and only consumed by `scripts/extract-horsie-rules.mjs` to regenerate `src-tauri/src/horsie/compiler_rules.json`. Never edit or commit anything inside `tools/`.
3. **Exact `studiomdl.exe` transform parity**:
   - In `src/viewport/sourceMath.ts`, `$append <seq> origin X Y Z angles X Y Z` uses intrinsic Euler order `'YZX'` and matrix composition `M = R * T(localPos)` (never revert to `'YXZ'` or `T * R`).
   - In `src-tauri/src/compiler/qc_patcher.rs`, preserve 3-decimal floats via `format_qc_num` (never re-introduce integer truncation).
4. **Horsie & TF2 asset fidelity**:
   - Preserve exact `&::<group>` tags and templates on `settings_<class>.txt` round-trip.
   - Arm masking (`remove_left_arm`, Sniper Huntsman `remove_right_arm`) and sequence roles come from `src-tauri/src/horsie/compiler_rules.json`.
   - Special arm overrides in `src-tauri/src/source/mod.rs`: Engineer Gunslinger (`c_engineer_gunslinger.mdl`) replaces `c_engineer_arms.mdl`; Pyro Hot Hand (`c_slapping_glove.mdl`) sets arms bodygroup `righthand = 1`.
5. **Compiler safety & arbitrary-PC robustness**:
   - Always keep `CrowbarSettingsGuard` (`src-tauri/src/compiler/tools.rs`), which temporarily renames `%APPDATA%\CrowbarDecompiler 0.71\Crowbar Settings.xml` and restores it on `Drop`.
   - Preserve ASCII fallback working directories for `studiomdl.exe` / `vpk.exe` (non-ASCII/Unicode user paths are expected in the wild).
   - Preserve `cfg/valve.rc` conflict detection and idempotent marker-based patching, `mastercomfig`-aware `autoexec.cfg` targeting (`tf/cfg/overrides/autoexec.cfg` vs `tf/cfg/autoexec.cfg`), and Windows file-lock detection (`ERROR_SHARING_VIOLATION` / `ERROR_LOCK_VIOLATION`).
6. **Licensing & third-party redistribution rules**:
   - Do **not** bundle or commit `CrowbarDecompiler.exe` (upstream `mrglaster/CrowbarDecompilerCMD` has no license file) or decompiled TF2 SMDs (`acr_idle.smd`, `eternal_idle.smd`). Users supply `CrowbarDecompiler.exe` externally; local dev/test runs read gitignored `tools/horsies-viewmodel-editor/_dev/`.
   - Keep `preload_files/` MIT attribution (`a-horsey`, 2022) in `THIRD_PARTY_NOTICES.md`.

## Locked Decisions
- **Live Sync / `netcon` intentionally removed**: `netcon.rs` and `LiveSyncModal` were deliberately cut. Do **not** re-introduce them unless the user explicitly asks.
- **Design system locked**: Graphite neutral ramp + single TF2 ochre-amber accent defined in `src/index.css`; offline bundled `@fontsource/inter` and `@fontsource/jetbrains-mono` (`latin` + `cyrillic`); shared primitives in `src/components/ui/` (no native OS `<select>` or `<checkbox>`).
- **UX & i18n locked**: `Simple` / `Pro` progressive disclosure (`uiMode`) and zero-dependency typed `RU`/`EN` i18n (`src/i18n/`). Default language auto-detects OS locale in `src/App.tsx` (`ru` if Russian, else `en`), persisted in `workspace.json`.
- **Backdrop scope**: Curated TF2 skyboxes are intentionally limited to `badwater` (`sky_hydro_01`) and `process` (`sky_trainyard_01`), alongside `studio` and `grid` (`src-tauri/src/source/environment.rs`, `src/viewport/environment.ts`).

## Working With Local TF2
- Agents may read local TF2 VPKs/configs and may run real E2E VPK builds or install test mods into `tf/custom`.
- **Mandatory rollback**: Any test modification inside the user's real TF2 directory (`tf/custom/*`, `tf/cfg/valve.rc`, `autoexec.cfg`, etc.) **must be completely reverted/cleaned up** before ending the task. Prefer temp dirs (see `TempDirGuard` in `src-tauri/src/compiler/pipeline.rs`) whenever installation into `tf/custom` is not needed.

## Verification Bar (by Layer)
- **Frontend / TS / UI**: `npm run typecheck && npm test && npm run build` (`npm test` runs `node scripts/run-tests.mjs` via `esbuild` + `node --test`).
- **Rust backend / parsers / compiler**: `npm run test:rust` (`powershell -ExecutionPolicy Bypass -File scripts/tauri-env.ps1 -Mode test`). Note: 51 `#[test]` functions exist across `src-tauri/src/`; 49 run by default (some inspect local TF2 VPKs if present) and 2 in `src-tauri/src/compiler/pipeline.rs` are `#[ignore]`.
- **Transform math / `qc_patcher.rs` / animations**: Verify parity against local `studiomdl.exe` by running the ignored tests in `src-tauri/src/compiler/pipeline.rs`:
  - `test_studiomdl_origin_angles_parity_and_floats`
  - `test_real_end_to_end_vpk_build_scout_and_sniper_huntsman`
  - Clean up any temporary/TF2 artifacts afterwards.

## Keeping Docs Current
- Update [CODEMAP.md](./CODEMAP.md) whenever files or modules are added, removed, moved, or change responsibility.
- Update [docs/TODO.md](./docs/TODO.md), [docs/SPEC.md](./docs/SPEC.md), and the **Locked Decisions** section above whenever features complete, blockers change, or architecture/decisions shift.
- Skip doc edits for trivial typo, formatting, or localized style tweaks.
