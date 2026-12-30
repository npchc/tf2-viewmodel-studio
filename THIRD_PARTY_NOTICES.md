# Third-Party Notices

TF2 Viewmodel Studio does not bundle or redistribute any Valve / Team Fortress 2 assets.
All models, textures, animations, skyboxes, configs, and HUD resources are read locally from the user's own TF2 installation.

## Bundled Third-Party Assets

### Horsie's Viewmodel Editor preload assets
- Files:
  - `src-tauri/resources/preload_files/maps/preload_room.bsp`
  - `src-tauri/resources/preload_files/cfg/horsies_viewmodel_editor/preloading.cfg`
  - `src-tauri/resources/preload_files/LICENSE`
- Copyright: (c) 2022 `a-horsey`
- License: MIT (see `src-tauri/resources/preload_files/LICENSE`)

## External User-Supplied Tools (Not Bundled)

### CrowbarDecompiler.exe
- Upstream CLI wrapper: `https://github.com/mrglaster/CrowbarDecompilerCMD` (no explicit license file found in upstream repo; not bundled or redistributed with TF2 Viewmodel Studio).
- Original Crowbar: `ZeqMacaw/Crowbar` (licensed under Creative Commons Attribution-ShareAlike 3.0 Unported — CC BY-SA 3.0).
- Users provide their own copy of `CrowbarDecompiler.exe` when compiling VPK mods. 3D preview does not require it.

### Valve Source SDK Tools (`studiomdl.exe`, `vpk.exe`)
- Read directly from the user's local Team Fortress 2 installation (`bin/x64/` or `bin/`). Not bundled or redistributed.

## Fonts & Core Libraries
- **Inter** and **JetBrains Mono** via `@fontsource/inter` and `@fontsource/jetbrains-mono` (SIL Open Font License 1.1).
- **React**, **Three.js**, **Lucide Icons**, **Tailwind CSS**, **Tauri**, **Rust crates** (`serde`, `byteorder`, `base64`, `texture2ddecoder`, `thiserror`, `winreg`) — governed by their respective MIT / Apache-2.0 licenses.

## Trademark Disclaimer
Team Fortress 2, Source, and Steam are trademarks and/or registered trademarks of Valve Corporation.
This project is an independent community tool and is not affiliated with, endorsed by, or sponsored by Valve Corporation.
