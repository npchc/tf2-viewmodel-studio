use crate::compiler::qc_patcher::{
    has_malformed_cfg_markers, has_marked_cfg_block, has_preload_exec_line,
};
use crate::compiler::{sanitize_vpk_name, DEFAULT_OUTPUT_VPK_NAME};
use crate::horsie::catalog::build_horsie_catalog;
use crate::horsie::compiler_rules::load_compiler_rules;
use crate::source::graphics::detect_tf2_graphics;
use crate::source::mdl::MdlFile;
use crate::source::vtx::VtxFile;
use crate::source::vvd::VvdFile;
use crate::source::resolve_anim_library;
use crate::steam::Tf2InstallInfo;
use crate::vpk_fs::{
    detect_casual_preloader, scan_custom_anim_sources, scan_nested_custom_dirs,
    scan_other_studio_outputs, Tf2Filesystem,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassCompatibilityEntry {
    pub class_id: String,
    pub arms_mdl: String,
    pub arms_source: Option<String>,
    pub arms_checksum_ok: bool,
    pub anim_mdl_source: Option<String>,
    pub anim_primary_source: Option<String>,
    pub anim_include_count: usize,
    pub anim_missing_includes: Vec<String>,
    pub anim_sequence_count: usize,
    pub anim_skipped_declare_count: usize,
    pub anim_is_separated_hub: bool,
    pub anim_has_external_blocks: bool,
    pub anim_sectioned_count: usize,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompatibilityReport {
    pub generated_at: String,
    pub app_version: String,
    pub tf2_has_misc_vpk: bool,
    pub tf2_has_textures_vpk: bool,
    pub studiomdl_arch: Option<String>,
    pub vpk_tool_arch: Option<String>,
    pub custom_layers_order: Vec<String>,
    pub nested_custom_dirs: Vec<String>,
    pub other_studio_outputs: Vec<String>,
    pub mastercomfig_detected: bool,
    pub mastercomfig_preset: Option<String>,
    pub casual_preloader_detected: bool,
    pub casual_preloader_sources: Vec<String>,
    pub casual_preloader_merged_studio: bool,
    pub casual_preloader_vgui: bool,
    pub casual_preloader_relocated_materials: bool,
    pub valve_rc_conflicts: Vec<String>,
    pub autoexec_status: HashMap<String, String>,
    pub anim_packs: Vec<String>,
    pub classes: Vec<ClassCompatibilityEntry>,
    pub warnings: Vec<String>,
}

fn check_cfg_status(path: &Path) -> String {
    match fs::read(path) {
        Ok(bytes) => {
            let is_utf8 = std::str::from_utf8(&bytes).is_ok();
            let raw = String::from_utf8_lossy(&bytes);
            let mut flags = Vec::new();
            flags.push(format!("{}B", bytes.len()));
            if !is_utf8 {
                flags.push("non-utf8".into());
            }
            if has_marked_cfg_block(&raw) {
                flags.push("studio-block".into());
            }
            if has_malformed_cfg_markers(&raw) {
                flags.push("malformed-markers".into());
            }
            if has_preload_exec_line(&raw) {
                flags.push("preload-exec".into());
            }
            format!("present ({})", flags.join(", "))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "absent".into(),
        Err(e) => format!("error: {e}"),
    }
}

fn check_model_checksums(vfs: &Tf2Filesystem, mdl_path: &str, mdl: &MdlFile) -> (bool, Vec<String>) {
    let mut issues = Vec::new();
    let mut ok = true;
    let stem = mdl_path.strip_suffix(".mdl").unwrap_or(mdl_path);

    match vfs.read_file(&format!("{stem}.vvd")) {
        Ok((bytes, src)) => match VvdFile::parse(&bytes) {
            Ok(vvd) => {
                if vvd.checksum != mdl.checksum {
                    ok = false;
                    issues.push(format!(
                        "VVD checksum mismatch ({src}): MDL=0x{:08x} vs VVD=0x{:08x}",
                        mdl.checksum, vvd.checksum
                    ));
                }
            }
            Err(e) => {
                ok = false;
                issues.push(format!("VVD parse error ({src}): {e}"));
            }
        },
        Err(e) => {
            ok = false;
            issues.push(format!("Missing VVD: {e}"));
        }
    }

    let vtx_path = [
        format!("{stem}.dx90.vtx"),
        format!("{stem}.dx80.vtx"),
        format!("{stem}.sw.vtx"),
    ]
    .into_iter()
    .find(|p| vfs.exists(p))
    .unwrap_or_else(|| format!("{stem}.dx90.vtx"));

    match vfs.read_file(&vtx_path) {
        Ok((bytes, src)) => match VtxFile::parse(&bytes) {
            Ok(vtx) => {
                if vtx.checksum != mdl.checksum {
                    ok = false;
                    issues.push(format!(
                        "VTX checksum mismatch ({src}): MDL=0x{:08x} vs VTX=0x{:08x}",
                        mdl.checksum, vtx.checksum
                    ));
                }
            }
            Err(e) => {
                ok = false;
                issues.push(format!("VTX parse error ({src}): {e}"));
            }
        },
        Err(e) => {
            ok = false;
            issues.push(format!("Missing VTX: {e}"));
        }
    }

    (ok, issues)
}

pub fn build_compatibility_report(
    vfs: &Tf2Filesystem,
    install: &Tf2InstallInfo,
    output_vpk_name: Option<&str>,
) -> CompatibilityReport {
    let tf2_root = Path::new(&install.tf2_root);
    let tf_dir = Path::new(&install.tf_dir);
    let vpk_name = sanitize_vpk_name(output_vpk_name.unwrap_or(DEFAULT_OUTPUT_VPK_NAME));

    let graphics = detect_tf2_graphics(vfs, tf2_root);
    let mastercomfig_detected = graphics.mastercomfig_preset.is_some()
        || vfs.read_custom_file("cfg/comfig/comfig.cfg").is_some()
        || !vfs.list_custom_files("cfg/presets/", ".cfg").is_empty();

    let preloader = detect_casual_preloader(vfs);
    let valve_rc_conflicts = vfs.find_custom_sources("cfg/valve.rc", Some(&vpk_name));
    let nested_custom_dirs = scan_nested_custom_dirs(tf_dir);
    let other_studio_outputs: Vec<String> = scan_other_studio_outputs(tf_dir, &[&vpk_name])
        .into_iter()
        .map(|(_, name)| format!("custom/{name}"))
        .collect();

    let mut autoexec_status = HashMap::new();
    for rel in [
        "cfg/valve.rc",
        "cfg/autoexec.cfg",
        "cfg/overrides/autoexec.cfg",
        "cfg/overrides/modules.cfg",
    ] {
        autoexec_status.insert(format!("tf/{rel}"), check_cfg_status(&tf_dir.join(rel)));
    }

    let anim_packs: Vec<String> = scan_custom_anim_sources(tf_dir, &[DEFAULT_OUTPUT_VPK_NAME, &vpk_name])
        .into_iter()
        .map(|(_, name, summary)| {
            let mut tags = Vec::new();
            if summary.is_fixed_viewmodels {
                tags.push("fixed-vm".to_string());
            }
            if !summary.incompatible_classes.is_empty() {
                tags.push(format!(
                    "includemodel:[{}]",
                    summary.incompatible_classes.join(",")
                ));
            }
            let suffix = if tags.is_empty() {
                String::new()
            } else {
                format!(" ({})", tags.join("; "))
            };
            format!("custom/{name} -> [{}]{suffix}", summary.classes.join(","))
        })
        .collect();

    let mut warnings = Vec::new();
    if preloader.detected && preloader.merged_studio_output {
        warnings.push(
            "Casual Preloader archive contains merged TF2 Viewmodel Studio / Horsie files (readme.txt / preload_room.bsp). Studio keeps this archive mounted so other merged mods remain visible."
                .into(),
        );
    }
    if !nested_custom_dirs.is_empty() {
        warnings.push(format!(
            "Nested wrapper folders detected in tf/custom/ (TF2 ignores these): {}",
            nested_custom_dirs.join(", ")
        ));
    }
    if !valve_rc_conflicts.is_empty() {
        warnings.push(format!(
            "Competing cfg/valve.rc overrides found: {}",
            valve_rc_conflicts.join(", ")
        ));
    }

    let catalog = build_horsie_catalog();
    let rules = load_compiler_rules();
    let mut anim_stem_by_class = HashMap::new();
    for cr in &rules.classes {
        anim_stem_by_class.insert(cr.id.as_str(), cr.mdl_stem.as_str());
    }

    let mut classes = Vec::with_capacity(catalog.len());
    for cls in &catalog {
        let mut issues = Vec::new();
        let (arms_source, arms_checksum_ok, arms_mdl_opt) = match vfs.read_file(&cls.arms_mdl) {
            Ok((bytes, src)) => match MdlFile::parse(bytes) {
                Ok(parsed) => {
                    let (cs_ok, cs_issues) = check_model_checksums(vfs, &cls.arms_mdl, &parsed);
                    issues.extend(cs_issues);
                    (Some(src), cs_ok, Some(parsed))
                }
                Err(e) => {
                    issues.push(format!("Arms MDL parse error ({src}): {e}"));
                    (Some(src), false, None)
                }
            },
            Err(e) => {
                issues.push(format!("Arms MDL missing: {e}"));
                (None, false, None)
            }
        };

        let anim_rel = anim_stem_by_class
            .get(cls.id.as_str())
            .map(|stem| format!("models/weapons/c_models/{stem}.mdl"));

        let mut anim_mdl_source = None;
        let mut anim_is_separated_hub = false;
        let mut anim_has_external_blocks = false;
        let mut anim_sectioned_count = 0usize;

        if let Some(ref rel) = anim_rel {
            if let Ok((bytes, src)) = vfs.read_file(rel) {
                anim_mdl_source = Some(src.clone());
                match MdlFile::parse(bytes) {
                    Ok(am) => {
                        anim_is_separated_hub =
                            !am.include_models.is_empty() && !am.has_real_sequences();
                        anim_has_external_blocks = am.anims.iter().any(|a| a.anim_block != 0);
                        anim_sectioned_count = am
                            .anims
                            .iter()
                            .filter(|a| a.section_frames > 0 && a.section_index != 0)
                            .count();
                        if anim_is_separated_hub {
                            issues.push(format!(
                                "Separated c_animations hub ({src}): {} $includemodel entries (supported in preview; excluded from VPK compilation unless flattened)",
                                am.include_models.len()
                            ));
                        }
                        if anim_has_external_blocks {
                            issues.push(format!(
                                "Animation MDL uses external .ani blocks ({src}); frames fall back to bind pose"
                            ));
                        }
                    }
                    Err(e) => issues.push(format!("Anim MDL parse error ({src}): {e}")),
                }
            }
        }

        let (
            anim_primary_source,
            anim_include_count,
            anim_missing_includes,
            anim_sequence_count,
            anim_skipped_declare_count,
        ) = if let Some(ref arms_mdl) = arms_mdl_opt {
            let lib = resolve_anim_library(vfs, arms_mdl);
            if !lib.missing_includes.is_empty() {
                issues.push(format!(
                    "Missing/unreadable $includemodel files: {}",
                    lib.missing_includes.join(", ")
                ));
            }
            if lib.sequences.is_empty() {
                issues.push("No playable animation sequences resolved".into());
            }
            (
                lib.primary_source,
                lib.include_paths.len(),
                lib.missing_includes,
                lib.sequences.len(),
                lib.skipped_declare_count,
            )
        } else {
            (None, 0, Vec::new(), 0, 0)
        };

        classes.push(ClassCompatibilityEntry {
            class_id: cls.id.clone(),
            arms_mdl: cls.arms_mdl.clone(),
            arms_source,
            arms_checksum_ok,
            anim_mdl_source,
            anim_primary_source,
            anim_include_count,
            anim_missing_includes,
            anim_sequence_count,
            anim_skipped_declare_count,
            anim_is_separated_hub,
            anim_has_external_blocks,
            anim_sectioned_count,
            issues,
        });
    }

    let custom_layers_order = vfs.custom_source_labels();

    CompatibilityReport {
        generated_at: format!("{}", chrono_lite_epoch_secs()),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        tf2_has_misc_vpk: install.has_misc_vpk,
        tf2_has_textures_vpk: install.has_textures_vpk,
        studiomdl_arch: install.studiomdl_arch.clone(),
        vpk_tool_arch: install.vpk_tool_arch.clone(),
        custom_layers_order,
        nested_custom_dirs,
        other_studio_outputs,
        mastercomfig_detected,
        mastercomfig_preset: graphics.mastercomfig_preset,
        casual_preloader_detected: preloader.detected,
        casual_preloader_sources: preloader.sources,
        casual_preloader_merged_studio: preloader.merged_studio_output,
        casual_preloader_vgui: preloader.has_vgui_preload,
        casual_preloader_relocated_materials: preloader.has_relocated_materials,
        valve_rc_conflicts,
        autoexec_status,
        anim_packs,
        classes,
        warnings,
    }
}

fn chrono_lite_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Formats a `CompatibilityReport` as a clean, redacted plain-text/Markdown report
/// safe to attach to GitHub issues (contains no usernames or absolute local paths).
pub fn format_compatibility_report_text(report: &CompatibilityReport) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "# TF2 Viewmodel Studio Compatibility Report (v{})",
        report.app_version
    ));
    lines.push(format!("Generated (unix): {}", report.generated_at));
    lines.push(String::new());

    lines.push("## Environment".into());
    lines.push(format!(
        "- Stock VPKs: misc={}, textures={}",
        report.tf2_has_misc_vpk, report.tf2_has_textures_vpk
    ));
    lines.push(format!(
        "- SDK tools: studiomdl={}, vpk={}",
        report.studiomdl_arch.as_deref().unwrap_or("missing"),
        report.vpk_tool_arch.as_deref().unwrap_or("missing")
    ));
    lines.push(format!(
        "- mastercomfig: {} (preset={})",
        report.mastercomfig_detected,
        report.mastercomfig_preset.as_deref().unwrap_or("none")
    ));
    lines.push(format!(
        "- Casual Preloader: {} (sources=[{}], merged_studio={}, vgui_preload={}, relocated_materials={})",
        report.casual_preloader_detected,
        report.casual_preloader_sources.join(", "),
        report.casual_preloader_merged_studio,
        report.casual_preloader_vgui,
        report.casual_preloader_relocated_materials
    ));
    lines.push(format!(
        "- Competing cfg/valve.rc: {}",
        if report.valve_rc_conflicts.is_empty() {
            "none".into()
        } else {
            report.valve_rc_conflicts.join(", ")
        }
    ));
    lines.push(format!(
        "- Other Studio/Horsie outputs: {}",
        if report.other_studio_outputs.is_empty() {
            "none".into()
        } else {
            report.other_studio_outputs.join(", ")
        }
    ));
    lines.push(format!(
        "- Nested wrapper dirs: {}",
        if report.nested_custom_dirs.is_empty() {
            "none".into()
        } else {
            report.nested_custom_dirs.join(", ")
        }
    ));
    lines.push(String::new());

    lines.push("## Config Files".into());
    let mut cfg_keys: Vec<&String> = report.autoexec_status.keys().collect();
    cfg_keys.sort();
    for k in cfg_keys {
        lines.push(format!("- `{k}`: {}", report.autoexec_status[k]));
    }
    lines.push(String::new());

    lines.push("## tf/custom Load Order (Highest Priority First)".into());
    if report.custom_layers_order.is_empty() {
        lines.push("- (none mounted)".into());
    } else {
        for (i, label) in report.custom_layers_order.iter().enumerate() {
            lines.push(format!("{}. `{label}`", i + 1));
        }
    }
    lines.push(String::new());

    lines.push("## Detected Animation Packs".into());
    if report.anim_packs.is_empty() {
        lines.push("- (none)".into());
    } else {
        for p in &report.anim_packs {
            lines.push(format!("- {p}"));
        }
    }
    lines.push(String::new());

    lines.push("## Class Matrix".into());
    lines.push("| Class | Arms Source | Checksum | Anim Source | Includes | Seqs (Skipped Stubs) | Sec | Hub | Issues |".into());
    lines.push("| :--- | :--- | :---: | :--- | :---: | :---: | :---: | :---: | :--- |".into());
    for c in &report.classes {
        lines.push(format!(
            "| {} | `{}` | {} | `{}` | {} | {} ({}) | {} | {} | {} |",
            c.class_id,
            c.arms_source.as_deref().unwrap_or("missing"),
            if c.arms_checksum_ok { "OK" } else { "FAIL" },
            c.anim_mdl_source.as_deref().unwrap_or("stock/none"),
            c.anim_include_count,
            c.anim_sequence_count,
            c.anim_skipped_declare_count,
            c.anim_sectioned_count,
            if c.anim_is_separated_hub { "yes" } else { "no" },
            if c.issues.is_empty() {
                "—".into()
            } else {
                c.issues.join("; ")
            }
        ));
    }

    if !report.warnings.is_empty() {
        lines.push(String::new());
        lines.push("## Warnings".into());
        for w in &report.warnings {
            lines.push(format!("- {w}"));
        }
    }

    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam::detect_tf2_install;

    #[test]
    fn test_compatibility_report_on_local_tf2() {
        let Some(install) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&install.tf2_root), true)
            .expect("mount local TF2 with custom");
        let report = build_compatibility_report(&vfs, &install, None);
        assert_eq!(report.classes.len(), 9);
        assert!(report.classes.iter().all(|c| c.arms_checksum_ok));
        assert!(report.classes.iter().all(|c| c.anim_sequence_count > 0));
        let md = format_compatibility_report_text(&report);
        assert!(md.contains("# TF2 Viewmodel Studio Compatibility Report"));
        assert!(!md.contains(&install.tf2_root), "report must not leak absolute user paths");
        if Path::new(&install.tf_dir).join("custom/_casual_preloader_dir.vpk").is_file() {
            assert!(report.casual_preloader_detected);
            assert!(report.casual_preloader_merged_studio);
        }
    }
}
