# GameBanana Submission Draft — TF2 Viewmodel Studio v0.1.0

> Replace all `<...>` placeholders before posting.

## Title
TF2 Viewmodel Studio — Real-time 3D Viewmodel Editor & VPK Compiler

## Short Summary
Preview, position, rotate, and compile custom TF2 viewmodels in 3D with 1:1 Horsie's Viewmodel Editor compatibility, live TF2 HUD/skybox preview, and 1-click VPK compilation.

## Media Checklist
- [ ] Hero screenshot: 3D viewport editing Scattergun/Rocket Launcher with gizmo & Ghost overlay
- [ ] Screenshot: Live TF2 HUD + `badwater` / `process` skybox preview
- [ ] Screenshot: Build Mod dialog (Quick Build tab)
- [ ] Before/after in-game TF2 comparison (matches preview 1:1)
- [ ] Short GIF or video clip (10–20s): drag gizmo → compile → in-game result

## Description Body (Copy to GameBanana)

**TF2 Viewmodel Studio** is a free, open-source Windows desktop app for customizing Team Fortress 2 viewmodels in real time.

### Highlights
- **Real-time 3D preview** directly from your local TF2 VPKs & `tf/custom` (no Valve assets included)
- **Exact `studiomdl.exe` transform parity** — what you drag in 3D matches what compiles into TF2
- **100% Horsie's Viewmodel Editor compatibility** — import/export `settings_<class>.txt` for all 9 classes, plus live preview of `Remove_left_arm`, Huntsman `Remove_right_arm`, `Hidden`, `Keep_*_visible`, and `Static_*`
- **Built-in 1-click VPK compiler** — supports Stock, Fixed Viewmodels, and custom animation packs, detects `cfg/valve.rc` conflicts, and targets `mastercomfig`'s `overrides/autoexec.cfg` automatically
- **Live TF2 graphics & HUD preview** — reads your installed HUD, fonts, `mat_picmip`/`mat_phong`, `viewmodel_fov`, and `tf_use_min_viewmodels`
- **Presets & share codes** — compact `TF2VM1:` / `TF2VM1Z:` strings, 30-step Undo (`Ctrl+Z`), `Simple` / `Pro` modes, **EN / RU** interface

### Requirements
- Windows 10 / 11 (x64) + local Team Fortress 2 install
- WebView2 Runtime (built into Win11; install Evergreen Runtime on minimal Win10 if needed)
- **For VPK compilation only**: download `CrowbarDecompiler.exe` from `https://github.com/mrglaster/CrowbarDecompilerCMD` (or reuse your copy from Horsie's Viewmodel Editor) and select it in **Build Mod**. Not bundled due to upstream licensing. 3D preview works without it.

### FAQ
- **VAC-safe?** Yes — it only reads local files and generates a standard `tf/custom/*.vpk` mod. It never touches or injects into TF2's process.
- **Casual / `sv_pure 2`?** Enable preload when compiling (uses `cfg/valve.rc` when safe, or `autoexec.cfg` if another mod owns `valve.rc`).
- **Windows SmartScreen warning?** Binaries are currently unsigned. Check SHA256 and VirusTotal below, or build from source on GitHub.

### Verification & Links
- Source & Releases: `https://github.com/npchc/tf2-viewmodel-studio`
- VirusTotal (installer): `<VIRUSTOTAL_SETUP_URL>`
- VirusTotal (portable zip): `<VIRUSTOTAL_ZIP_URL>`
- SHA256:
  - `fe23d6e4cf84311a2a0cea6eac57a474267e72cb1cbabff773f9bca59f2f383b` — `TF2 Viewmodel Studio_0.1.0_x64-setup.exe`
  - `03c3c04c7ae7b5c871e27cd2e8aae9e59f6909cc6c592a7caaa19058cc685832` — `TF2-Viewmodel-Studio-0.1.0-win64-portable.zip`

### Credits
- `a-horsey` — Horsie's Viewmodel Editor & MIT-licensed preload assets (`preload_room.bsp` / `preloading.cfg`)
- `ZeqMacaw` & `mrglaster` — Crowbar / CrowbarDecompilerCMD (external, not bundled)
- Valve Corporation — Team Fortress 2 & Source SDK tools (`studiomdl.exe`, `vpk.exe`)
