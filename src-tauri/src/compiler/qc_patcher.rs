use crate::horsie::compiler_rules::{ClassCompilerRules, GroupCompilerRules};
use crate::horsie::settings::GroupSettings;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

/// Reads a text file tolerating Windows-1252 / ANSI bytes used by Crowbar & Horsie SMDs.
pub fn read_text_lossy(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("Read failed ({}): {e}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn write_text_crlf(path: &Path, content: &str) -> Result<(), String> {
    let normalized = content.replace("\r\n", "\n").replace('\n', "\r\n");
    fs::write(path, normalized.as_bytes())
        .map_err(|e| format!("Write failed ({}): {e}", path.display()))
}

fn is_flag_on(settings: &GroupSettings, key_no_bullet: &str) -> bool {
    let want = key_no_bullet.to_ascii_lowercase();
    for (k, v) in &settings.extra {
        let stripped = k.trim_start_matches('•').to_ascii_lowercase();
        if stripped == want {
            let vl = v.trim().to_ascii_lowercase();
            return vl == "y" || vl == "yes" || vl == "true" || vl == "1";
        }
    }
    false
}

fn get_extra_value(settings: &GroupSettings, key_no_bullet: &str) -> Option<String> {
    let want = key_no_bullet.to_ascii_lowercase();
    for (k, v) in &settings.extra {
        let stripped = k.trim_start_matches('•').to_ascii_lowercase();
        if stripped == want {
            return Some(v.trim().to_ascii_lowercase());
        }
    }
    None
}

fn format_qc_num(v: f32) -> String {
    let rounded = (v * 1000.0).round() / 1000.0;
    if rounded.abs() < 0.0005 {
        return "0".to_string();
    }
    let s = format!("{rounded:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// True for weapon groups whose `items_game.txt` definition sets `"flip_viewmodel" "1"`.
/// In TF2, only Sniper's Huntsman / Fortified Compound (`weapon_huntsman`) sets this flag,
/// causing the engine to mirror the entire first-person viewmodel horizontally across X.
fn is_item_flipped_group(class_id: &str, tag: &str) -> bool {
    class_id == "sniper" && matches!(tag, "huntsman" | "huntsmaninspect")
}

/// Formats `$append ... origin X Y Z angles X Y Z`, compensating for TF2's horizontal
/// X-mirror (`S_x = diag(-1, 1, 1)`) on `flip_viewmodel = 1` weapons:
///   x_position -> -x_position, y_rotation (roll) -> -y_rotation, z_rotation (yaw) -> -z_rotation.
fn origin_angles_clause_for_group(class_id: &str, tag: &str, settings: &GroupSettings) -> String {
    let sign = if is_item_flipped_group(class_id, tag) {
        -1.0
    } else {
        1.0
    };
    format!(
        "origin {} {} {} angles {} {} {}",
        format_qc_num(settings.x_position * sign),
        format_qc_num(settings.y_position),
        format_qc_num(settings.z_position),
        format_qc_num(settings.x_rotation),
        format_qc_num(settings.y_rotation * sign),
        format_qc_num(settings.z_rotation * sign)
    )
}

fn is_zero_transform(settings: &GroupSettings) -> bool {
    settings.x_position.abs() < 0.0005
        && settings.y_position.abs() < 0.0005
        && settings.z_position.abs() < 0.0005
        && settings.x_rotation.abs() < 0.0005
        && settings.y_rotation.abs() < 0.0005
        && settings.z_rotation.abs() < 0.0005
}

fn compact_ws(line: &str) -> String {
    line.chars().filter(|c| !c.is_whitespace()).collect()
}

fn sequence_header_matches(line: &str, seq_name: &str) -> bool {
    let compact = compact_ws(line).to_ascii_lowercase();
    let target = format!("$sequence\"{}\"{{", seq_name.to_ascii_lowercase());
    compact == target
}

/// Returns true when `qc_text` contains an uncommented `$includemodel` directive.
pub fn qc_has_includemodel_directive(qc_text: &str) -> bool {
    let mut in_block_comment = false;
    for raw_line in qc_text.lines() {
        let mut cleaned = String::with_capacity(raw_line.len());
        let bytes = raw_line.as_bytes();
        let mut i = 0;
        let mut in_quote = false;
        while i < bytes.len() {
            if in_block_comment {
                if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    in_block_comment = false;
                    i += 2;
                    continue;
                }
                i += 1;
                continue;
            }
            if !in_quote && i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
                break;
            }
            if !in_quote && i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                in_block_comment = true;
                i += 2;
                continue;
            }
            let ch = bytes[i] as char;
            if ch == '"' {
                in_quote = !in_quote;
            }
            cleaned.push(ch);
            i += 1;
        }
        let first_tok = cleaned.split_whitespace().next().unwrap_or("");
        if first_tok.eq_ignore_ascii_case("$includemodel") {
            return true;
        }
    }
    false
}

/// Applies Horsie's compatibility fixes for custom animation VPKs and rejects
/// Separated C_animations (`$includemodel`). Fixed bug: `weights_r_handposes` rename
/// runs properly on every class QC instead of only Spy, while preserving weightlists
/// that are actively referenced (e.g. Kylul Scout's `pose_params.mdl`).
pub fn fix_custom_qc_and_smd(
    qc_text: &str,
    mdl_stem: &str,
    source_label: &str,
    smd_dir: &Path,
) -> Result<String, String> {
    fix_custom_qc_with_target(
        qc_text,
        mdl_stem,
        &format!("weapons/c_models/{mdl_stem}.mdl"),
        source_label,
        smd_dir,
        false,
    )
}

/// Applies Horsie's compatibility fixes targeting an explicit `$modelname` relative path
/// (without a leading `models/` prefix). Used both for monolithic class animation MDLs
/// and for leaf sub-MDLs referenced by separated `$includemodel` hubs.
pub fn fix_custom_qc_with_target(
    qc_text: &str,
    mdl_stem: &str,
    target_modelname_rel: &str,
    source_label: &str,
    smd_dir: &Path,
    allow_includemodel: bool,
) -> Result<String, String> {
    if !allow_includemodel && qc_has_includemodel_directive(qc_text) {
        return Err(format!(
            "Custom animation pack '{source_label}' uses Separated c_animations ($includemodel) in {mdl_stem}.qc, which is incompatible with viewmodel editing."
        ));
    }

    // Some sub-MDLs (e.g. Kylul Scout `pose_params.mdl`) actively reference
    // `weights_r_handposes` across pose sequences; only rename unused declarations.
    let weightlist_is_referenced = qc_text.lines().any(|line| {
        let lower = line.trim().to_ascii_lowercase();
        lower.starts_with("weightlist \"weights_r_handposes\"")
    });

    let mut out = Vec::new();
    let target_modelname = format!("$modelname \"{target_modelname_rel}\"");
    let mut replaced_modelname = false;

    for line in qc_text.lines() {
        let t = line.trim_start();
        if !replaced_modelname && t.to_ascii_lowercase().starts_with("$modelname ") {
            out.push(target_modelname.clone());
            replaced_modelname = true;
            continue;
        }
        if !weightlist_is_referenced && t.contains("$weightlist \"weights_r_handposes\" {") {
            out.push(line.replace(
                "\"weights_r_handposes\"",
                "\"weights_r_handposes_BUGGED\"",
            ));
            continue;
        }
        out.push(line.to_string());
    }

    if mdl_stem == "c_pyro_animations" {
        let passtime_smd = smd_dir.join("PASSTIME_ball_throw_end.smd");
        // In Horsie, PASSTIME_ball_throw_end activity fix actually lives in the QC block
        // referencing it; rewrite any missing/mismatched activity line inside that sequence.
        let _ = passtime_smd;
        let mut fixed = Vec::with_capacity(out.len());
        let mut in_pass = false;
        let mut has_act = false;
        for line in out {
            let trimmed = line.trim();
            if sequence_header_matches(&line, "PASSTIME_ball_throw_end") {
                in_pass = true;
                has_act = false;
                fixed.push(line);
                continue;
            }
            if in_pass {
                if trimmed.to_ascii_lowercase().starts_with("activity ") {
                    fixed.push("\tactivity \"ACT_BALL_VM_THROW_END\" 1".to_string());
                    has_act = true;
                    continue;
                }
                if trimmed == "}" {
                    if !has_act {
                        fixed.push("\tactivity \"ACT_BALL_VM_THROW_END\" 1".to_string());
                    }
                    in_pass = false;
                    fixed.push(line);
                    continue;
                }
            }
            fixed.push(line);
        }
        return Ok(fixed.join("\n"));
    }

    Ok(out.join("\n"))
}

/// Replaces standalone `snap` lines inside `$sequence` blocks with `fadein 0.0` / `fadeout 0.1`
/// and strips default `fadein 0.2` / `fadeout 0.2` lines (matching `replace_snap.bat`).
pub fn replace_snap(qc_text: &str) -> String {
    let mut out = Vec::new();
    let mut snap_detected = false;

    for line in qc_text.lines() {
        let trimmed = line.trim();
        if trimmed == "snap" {
            snap_detected = true;
            continue;
        }
        if trimmed == "fadein 0.2" || trimmed == "fadeout 0.2" {
            continue;
        }
        if trimmed == "}" {
            if snap_detected {
                out.push("fadein 0.0".to_string());
                out.push("fadeout 0.1".to_string());
                snap_detected = false;
            }
            out.push(line.to_string());
            continue;
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

/// Removes `blendlayer`/`addlayer` lines referencing any hidden sequence (custom animations only).
/// Fixed Horsie bug: checks ALL sequences in the slice, not only index 0.
pub fn remove_blend_of_sequences(qc_text: &str, target_seqs: &[&str]) -> String {
    if target_seqs.is_empty() {
        return qc_text.to_string();
    }
    let lowered: Vec<String> = target_seqs
        .iter()
        .map(|s| format!("\"{}\"", s.to_ascii_lowercase()))
        .collect();
    let mut out = Vec::new();
    for line in qc_text.lines() {
        let l = line.to_ascii_lowercase();
        let is_layer = l.contains("blendlayer") || l.contains("addlayer");
        if is_layer && lowered.iter().any(|tok| l.contains(tok.as_str())) {
            continue;
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

/// Comments out `{ event 6002` inside matching `$sequence` blocks.
pub fn remove_shell_events(qc_text: &str, target_seqs: &[String]) -> String {
    if target_seqs.is_empty() {
        return qc_text.to_string();
    }
    let targets: HashSet<String> = target_seqs
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let mut in_target = false;
    let mut out = Vec::new();

    for line in qc_text.lines() {
        let compact = compact_ws(line).to_ascii_lowercase();
        if let Some(rest) = compact.strip_prefix("$sequence\"") {
            if let Some(name) = rest.strip_suffix("\"{") {
                if targets.contains(name) {
                    in_target = true;
                }
            }
        }
        if compact == "}" {
            in_target = false;
            out.push(line.to_string());
            continue;
        }
        if in_target && line.contains("{ event 6002") {
            out.push(line.replace("{ event 6002", "////{ event 6002"));
        } else {
            out.push(line.to_string());
        }
    }
    out.join("\n")
}

/// Replaces `Weapon_RPG.Reload` / `Weapon_QuakeRPG.Reload` inside reload sequences for `&::original`.
pub fn replace_original_reload_sound(qc_text: &str, reload_seqs: &[String]) -> String {
    let targets: HashSet<String> = reload_seqs
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let mut in_target = false;
    let mut out = Vec::new();

    for line in qc_text.lines() {
        let compact = compact_ws(line).to_ascii_lowercase();
        if let Some(rest) = compact.strip_prefix("$sequence\"") {
            if let Some(name) = rest.strip_suffix("\"{") {
                if targets.contains(name) {
                    in_target = true;
                }
            }
        }
        if compact == "}" {
            in_target = false;
            out.push(line.to_string());
            continue;
        }
        if in_target {
            out.push(
                line.replace("Weapon_RPG.Reload", "Weapon_RPG.WorldReload")
                    .replace("Weapon_QuakeRPG.Reload", "Weapon_RPG.WorldReload"),
            );
        } else {
            out.push(line.to_string());
        }
    }
    out.join("\n")
}

/// Removes `AE_CL_CREATE_PARTICLE_EFFECT` strictly inside `$sequence "ed_draw" { ... }`.
/// Fixed Horsie bug: original `findstr /v` stripped it from the entire Scout QC.
pub fn strip_sequence_particle_effects(qc_text: &str, seq_name: &str) -> String {
    let mut in_target = false;
    let mut out = Vec::new();

    for line in qc_text.lines() {
        if sequence_header_matches(line, seq_name) {
            in_target = true;
            out.push(line.to_string());
            continue;
        }
        if compact_ws(line) == "}" {
            in_target = false;
            out.push(line.to_string());
            continue;
        }
        if in_target && line.to_ascii_lowercase().contains("ae_cl_create_particle_effect") {
            continue;
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

/// Extracts SMD header through `skeleton` line plus all rows of `time 0`.
fn extract_smd_header_and_frame0(smd_text: &str) -> Option<(Vec<String>, Vec<String>)> {
    let mut header = Vec::new();
    let mut frame0 = Vec::new();
    let mut in_skeleton = false;
    let mut in_time0 = false;
    let mut found_time0 = false;

    for line in smd_text.lines() {
        let trimmed = line.trim();
        if !in_skeleton {
            header.push(line.to_string());
            if trimmed.eq_ignore_ascii_case("skeleton") {
                in_skeleton = true;
            }
            continue;
        }
        if trimmed.eq_ignore_ascii_case("time 0") {
            in_time0 = true;
            found_time0 = true;
            continue;
        }
        if in_time0 {
            if trimmed.to_ascii_lowercase().starts_with("time ")
                || trimmed.eq_ignore_ascii_case("end")
            {
                break;
            }
            if !trimmed.is_empty() {
                frame0.push(line.to_string());
            }
        }
    }

    if found_time0 && !header.is_empty() {
        Some((header, frame0))
    } else {
        None
    }
}

/// Replaces every `time N` frame in `target_smd_text` with `time 0` extracted from `source_smd_text`.
/// Handles both `smd_statinator` (source = idle) and `smd_instantinator` (source = backstab_idle).
pub fn freeze_smd_to_frame0(source_smd_text: &str, target_smd_text: &str) -> Result<String, String> {
    let (header, frame0) = extract_smd_header_and_frame0(source_smd_text)
        .ok_or_else(|| "Source SMD missing skeleton/time 0 frame".to_string())?;

    let mut time_lines = Vec::new();
    let mut in_skel = false;
    for line in target_smd_text.lines() {
        let trimmed = line.trim();
        if !in_skel {
            if trimmed.eq_ignore_ascii_case("skeleton") {
                in_skel = true;
            }
            continue;
        }
        if trimmed.to_ascii_lowercase().starts_with("time ") {
            time_lines.push(trimmed.to_string());
        }
    }
    if time_lines.is_empty() {
        return Err("Target SMD has no time frames".to_string());
    }

    let mut out = header;
    for tl in time_lines {
        out.push(tl);
        out.extend(frame0.iter().cloned());
    }
    out.push("end".to_string());
    Ok(out.join("\n"))
}

fn format_weightlist_block(name: &str, entries: &[(String, f32)]) -> String {
    let mut out = String::new();
    out.push_str(&format!("$weightlist \"{name}\" {{\n"));
    for (bone, weight) in entries {
        if (*weight - 1.0).abs() < 1e-6 {
            out.push_str(&format!("  \"{bone}\" 1\n"));
        } else if weight.abs() < 1e-6 {
            out.push_str(&format!("  \"{bone}\" 0\n"));
        } else {
            out.push_str(&format!("  \"{bone}\" {weight}\n"));
        }
    }
    out.push_str("}\n");
    out
}

fn format_hidden_layer_sequence(name: &str, smd_rel_path: &str) -> String {
    format!(
        "$sequence \"{name}\" {{\n\
         \t\"{smd_rel_path}\"\n\
         \tfadein 0.2\n\
         \tfadeout 0.2\n\
         \tframe 0 0\n\
         \tfps 1\n\
         \thidden\n\
         \trealtime\n\
         \tloop\n\
         \tweightlist \"{name}\"\n\
         \tblend \"bone_destroyer\" 0 0\n\
         }}\n"
    )
}

/// Collects locally defined `$sequence` names (excluding `$declaresequence` stubs) in lowercase.
fn collect_declared_sequences(qc_text: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in qc_text.lines() {
        let trimmed = line.trim_start();
        if !trimmed.to_ascii_lowercase().starts_with("$sequence") {
            continue;
        }
        let after_kw = &trimmed["$sequence".len()..];
        if !matches!(after_kw.as_bytes().first(), Some(b' ' | b'\t' | b'"')) {
            continue;
        }
        let rest = after_kw.trim_start();
        if let Some(after_quote) = rest.strip_prefix('"') {
            if let Some(end) = after_quote.find('"') {
                set.insert(after_quote[..end].to_ascii_lowercase());
            }
        } else if let Some(tok) = rest.split_whitespace().next() {
            set.insert(tok.to_ascii_lowercase());
        }
    }
    set
}

fn append_target_seq(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("$append ")?;
    let tok = rest.split_whitespace().next()?;
    Some(tok.trim_matches('"'))
}

fn resolve_hidden_layer_smd_rel(mdl_stem: &str, smd_dir: &Path) -> String {
    let preferred = format!("{mdl_stem}_anims\\PASSTIME_ball_idle.smd");
    if smd_dir.join("PASSTIME_ball_idle.smd").is_file() {
        return preferred;
    }
    if let Ok(entries) = fs::read_dir(smd_dir) {
        let mut smds: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.is_file()
                    && p.extension()
                        .and_then(|x| x.to_str())
                        .is_some_and(|x| x.eq_ignore_ascii_case("smd"))
                {
                    e.file_name().to_str().map(|s| s.to_string())
                } else {
                    None
                }
            })
            .collect();
        smds.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
        if let Some(first) = smds.into_iter().next() {
            return format!("{mdl_stem}_anims\\{first}");
        }
    }
    preferred
}

fn is_keep_visible_active(settings: &GroupSettings, keep_key: &str) -> bool {
    is_flag_on(settings, keep_key)
}

fn hide_origin_base(group: &GroupCompilerRules, settings: &GroupSettings) -> String {
    let is_medigun = group.attack_seqs.get(1).map(|s| s.as_str()) == Some("fire_loop");
    let is_flamethrower = group.attack_seqs.first().map(|s| s.as_str()) == Some("ft_fire");
    let is_double_barrel = group.attack_seqs.first().map(|s| s.as_str()) == Some("db_fire");

    let mut val = "origin 0 -170 5";
    if is_medigun {
        val = "origin 0 -9999 9999";
    }
    if is_flamethrower {
        val = "origin 0 -999 -999";
    }
    if is_flag_on(settings, "Keep_flames_visible(y/n)") {
        val = "origin 0 -85 35";
    }
    if is_flag_on(settings, "Keep_beam_visible(y/n)") {
        val = "origin 0 -85 50";
    }
    if is_double_barrel {
        val = "origin 0 -242 5";
    }
    if group.tag == "sapper" {
        val = "origin 0 -9999 9999";
    }
    val.to_string()
}

fn hide_origin_attack(group: &GroupCompilerRules, settings: &GroupSettings) -> String {
    let is_medigun = group.attack_seqs.get(1).map(|s| s.as_str()) == Some("fire_loop");
    let is_flamethrower = group.attack_seqs.first().map(|s| s.as_str()) == Some("ft_fire");
    let is_double_barrel = group.attack_seqs.first().map(|s| s.as_str()) == Some("db_fire");
    let is_fire_seq2 = group.attack_seqs.get(1).map(|s| s.as_str()) == Some("fire");

    let mut val = "origin 0 -170 5".to_string();
    if is_medigun {
        val = "origin 0 -9999 9999".to_string();
    }
    if is_flamethrower {
        val = "origin 0 -999 -999 blend \"animation_destroyer\" 0 0".to_string();
    }
    if is_flag_on(settings, "Keep_flames_visible(y/n)") {
        val = "origin 0 -85 35".to_string();
    }
    if is_flag_on(settings, "Keep_beam_visible(y/n)") {
        val = "origin 0 -85 50".to_string();
    }
    if is_double_barrel {
        val = "origin 0 -242 5".to_string();
    }
    if group.tag == "sapper" {
        val = "origin 0 -9999 9999".to_string();
    }
    if !is_fire_seq2 && !is_flamethrower && !is_flag_on(settings, "Keep_tracers_visible(y/n)") {
        val = "origin 0 -400 0 blend \"animation_destroyer\" 0 0".to_string();
    }
    if is_flag_on(settings, "Turn_beam_into_trail_when_hidden(y/n)") && is_medigun {
        val = "origin 0 -9999 999 blend \"animation_destroyer\" 0 0".to_string();
    }
    val
}

fn hide_origin_after_attack(group: &GroupCompilerRules, settings: &GroupSettings) -> String {
    let mut val = hide_origin_base(group, settings);
    if val == "origin 0 -9999 9999" && group.tag != "sapper" {
        val = "origin 0 -9999 999".to_string();
    }
    val
}

fn apply_shell_fixes_for_group(
    class_id: &str,
    tag: &str,
    is_custom_anim: bool,
    appends: &mut Vec<String>,
) {
    let add = |buf: &mut Vec<String>, seq: &str, wl: &str| {
        buf.push(format!("$append {seq} addlayer \"{wl}\""));
    };

    if class_id == "scout" && tag == "shortstop" && !is_custom_anim {
        for seq in ["ss_idle", "ss_draw", "ss_fire", "ss_alt_fire"] {
            add(appends, seq, "remove_shell_shortstop");
        }
        appends.push("$append ss_reload blendlayer \"remove_shell_shortstop\" 27 27 36 36 noblend".to_string());
    } else if class_id == "soldier" && tag == "shotguns" {
        if is_custom_anim {
            for seq in ["reload_start", "reload_loop", "reload_end", "draw", "idle", "fire"] {
                add(appends, seq, "remove_shell");
            }
        } else {
            for seq in ["reload_start", "reload_end"] {
                add(appends, seq, "remove_shell");
            }
        }
    } else if class_id == "soldier" && tag == "secondaryinspect" && is_custom_anim {
        for seq in ["secondary_inspect_start", "secondary_inspect_idle", "secondary_inspect_end"] {
            add(appends, seq, "remove_shell");
        }
    } else if class_id == "pyro" && tag == "shotguns" {
        if is_custom_anim {
            for seq in ["reload_start", "reload_loop", "reload_end", "draw", "idle", "fire"] {
                add(appends, seq, "remove_shell");
            }
        } else {
            for seq in ["reload_start", "reload_end", "draw", "idle", "fire"] {
                add(appends, seq, "remove_shell");
            }
        }
    } else if class_id == "pyro" && tag == "secondariesinspect" {
        for seq in ["secondary_inspect_start", "secondary_inspect_idle", "secondary_inspect_end"] {
            add(appends, seq, "remove_shell");
        }
    } else if class_id == "demoman" && tag == "grenadelaunchers" {
        for seq in ["g_draw", "g_idle", "g_fire", "g_auto_fire"] {
            add(appends, seq, "remove_shell");
        }
    } else if class_id == "spy" && tag == "revolvers" {
        for seq in ["reload", "reload2", "draw", "idle", "fire"] {
            add(appends, seq, "remove_shell");
        }
        if !is_custom_anim {
            appends.push("$append reload blendlayer \"remove_shell_fix\" 0 0 8 8 noblend".to_string());
            appends.push("$append reload2 blendlayer \"remove_shell_fix\" 0 0 8 8 noblend".to_string());
        }
    } else if class_id == "engineer" && tag == "shotguns" {
        for seq in [
            "fj_idle",
            "fj_fire",
            "fj_reload_start",
            "fj_reload_loop",
            "fj_reload_end",
            "fj_fire_alt",
            "fj_draw",
        ] {
            add(appends, seq, "remove_shell");
        }
    } else if class_id == "engineer" && tag == "shotgunsinspects" {
        for seq in ["primary_inspect_start", "primary_inspect_idle", "primary_inspect_end"] {
            add(appends, seq, "remove_shell");
        }
    }
}

/// Applies all Horsie QC & SMD modifications for a single class into the decompiled temp directory.
pub fn patch_class_qc_and_smds(
    class_rules: &ClassCompilerRules,
    group_settings: &std::collections::HashMap<String, GroupSettings>,
    qc_dir: &Path,
    is_custom_anim: bool,
    warnings: &mut Vec<String>,
) -> Result<usize, String> {
    patch_qc_and_smds_inner(
        class_rules,
        group_settings,
        qc_dir,
        &class_rules.mdl_stem,
        is_custom_anim,
        false,
        warnings,
    )
}

/// Applies Horsie QC & SMD modifications to a leaf sub-MDL from a separated `$includemodel` hub.
/// Filters `$append` directives and injected weightlist layers strictly to sequences actually
/// defined in this sub-MDL so `studiomdl.exe` compiles cleanly without `unknown sequence` errors.
pub fn patch_sub_mdl_qc_and_smds(
    class_rules: &ClassCompilerRules,
    group_settings: &std::collections::HashMap<String, GroupSettings>,
    qc_dir: &Path,
    sub_mdl_stem: &str,
    warnings: &mut Vec<String>,
) -> Result<usize, String> {
    patch_qc_and_smds_inner(
        class_rules,
        group_settings,
        qc_dir,
        sub_mdl_stem,
        true,
        true,
        warnings,
    )
}

fn patch_qc_and_smds_inner(
    class_rules: &ClassCompilerRules,
    group_settings: &std::collections::HashMap<String, GroupSettings>,
    qc_dir: &Path,
    target_stem: &str,
    is_custom_anim: bool,
    filter_to_present_seqs: bool,
    warnings: &mut Vec<String>,
) -> Result<usize, String> {
    let qc_path = qc_dir.join(format!("{target_stem}.qc"));
    let smd_dir = qc_dir.join(format!("{target_stem}_anims"));
    let mut qc_text = read_text_lossy(&qc_path)?;

    // Global snap replacement once per QC (matches apply_for_*.bat line 9)
    qc_text = replace_snap(&qc_text);
    let declared_seqs = if filter_to_present_seqs {
        Some(collect_declared_sequences(&qc_text))
    } else {
        None
    };
    let hidden_smd_rel = resolve_hidden_layer_smd_rel(target_stem, &smd_dir);

    let mut appends: Vec<String> = Vec::new();
    let mut weightlist_blocks: Vec<(String, String, String)> = Vec::new();
    let mut added_weightlists = false;
    let mut added_right_arm_weightlist = false;
    let mut patched_groups = 0usize;

    for group in &class_rules.groups {
        let Some(settings) = group_settings.get(&group.tag) else {
            // Even for untouched groups, Horsie still calls snap_to_draws.
            if let Some(ref draw) = group.draw_seq {
                appends.push(format!("$append {draw} snap fadein 0.0 fadeout 0.1"));
            }
            continue;
        };
        patched_groups += 1;

        let hidden = settings.hidden;
        let pos_rot = origin_angles_clause_for_group(&class_rules.id, &group.tag, settings);

        // 1. snap_to_draws
        if let Some(ref draw) = group.draw_seq {
            appends.push(format!("$append {draw} snap fadein 0.0 fadeout 0.1"));
        }

        // 2. hide_weapon
        if hidden {
            let hide_base = hide_origin_base(group, settings);
            let hide_atk = hide_origin_attack(group, settings);
            let hide_post = hide_origin_after_attack(group, settings);
            let mut hidden_seqs: Vec<&str> = Vec::new();

            if let Some(ref draw) = group.draw_seq {
                if is_keep_visible_active(settings, "Keep_draw_visible(y/n)") {
                    appends.push(format!("$append {draw} {pos_rot}"));
                } else {
                    appends.push(format!("$append {draw} {hide_base} fadein 0.0 fadeout 0.0 snap"));
                    hidden_seqs.push(draw.as_str());
                }
            }
            if let Some(ref idle) = group.idle_seq {
                if is_keep_visible_active(settings, "Keep_idle_visible(y/n)") {
                    appends.push(format!("$append {idle} {pos_rot}"));
                } else {
                    appends.push(format!("$append {idle} {hide_base} fadein 0.0 fadeout 0.0 snap"));
                    hidden_seqs.push(idle.as_str());
                }
            }
            for atk in &group.attack_seqs {
                if is_keep_visible_active(settings, "Keep_attack_visible(y/n)") {
                    appends.push(format!("$append {atk} {pos_rot}"));
                } else {
                    appends.push(format!("$append {atk} {hide_atk} fadein 0.0 fadeout 0.0 snap"));
                    hidden_seqs.push(atk.as_str());
                }
            }
            for rel in &group.reload_seqs {
                if is_keep_visible_active(settings, "Keep_reload_visible(y/n)") {
                    appends.push(format!("$append {rel} {pos_rot}"));
                } else {
                    appends.push(format!("$append {rel} {hide_post} fadein 0.0 fadeout 0.0 snap"));
                    hidden_seqs.push(rel.as_str());
                }
            }
            for oth in &group.other_seqs {
                appends.push(format!("$append {oth} {hide_post} fadein 0.0 fadeout 0.0 snap"));
                hidden_seqs.push(oth.as_str());
            }
            for sec in &group.secondary_attack_seqs {
                if is_keep_visible_active(settings, "Keep_secondary_attack_visible(y/n)") {
                    appends.push(format!("$append {sec} {pos_rot}"));
                } else {
                    appends.push(format!("$append {sec} {hide_post} fadein 0.0 fadeout 0.0 snap"));
                    hidden_seqs.push(sec.as_str());
                }
            }

            // 3a. Spy hide backstabs
            if class_rules.id == "spy" {
                let keep_bs = is_keep_visible_active(settings, "Keep_backstab_visible(y/n)");
                for bs in [&group.backstab_attack_seq, &group.backstab_stun_seq].into_iter().flatten() {
                    if keep_bs {
                        appends.push(format!("$append {bs} {pos_rot}"));
                    } else {
                        appends.push(format!("$append {bs} {hide_post} fadein 0.0 fadeout 0.0 snap"));
                        hidden_seqs.push(bs.as_str());
                    }
                }
                let keep_det = is_keep_visible_active(settings, "Keep_backstab_detection_visible(y/n)");
                let instant_det = is_flag_on(settings, "Instant_backstab_detection(y/n)");
                for (is_down, det) in [
                    (false, &group.backstab_detect_seq_up),
                    (true, &group.backstab_detect_seq_down),
                    (false, &group.backstab_detect_seq_idle),
                ] {
                    if let Some(seq) = det {
                        if keep_det && !(is_down && instant_det) {
                            appends.push(format!("$append {seq} {pos_rot}"));
                        } else {
                            appends.push(format!("$append {seq} {hide_post} fadein 0.0 fadeout 0.0 snap"));
                            hidden_seqs.push(seq.as_str());
                        }
                    }
                }
            }

            if is_custom_anim {
                qc_text = remove_blend_of_sequences(&qc_text, &hidden_seqs);
            }
        }

        // 3b. Spy backstab animation transforms
        if class_rules.id == "spy" {
            let allow_bs = !hidden || is_keep_visible_active(settings, "Keep_backstab_visible(y/n)");
            let allow_det = !hidden || is_keep_visible_active(settings, "Keep_backstab_detection_visible(y/n)");

            // Instant backstab detection
            if allow_det
                && !is_flag_on(settings, "Static_backstab_detection(y/n)")
                && is_flag_on(settings, "Instant_backstab_detection(y/n)")
            {
                if let Some(ref bs_idle_smd_name) = group.backstab_detect_smd_idle {
                    let src_path = smd_dir.join(bs_idle_smd_name);
                    if src_path.is_file() {
                        let src_text = read_text_lossy(&src_path)?;
                        if let Some(ref seq) = group.backstab_detect_seq_up {
                            appends.push(format!("$append {seq} snap fadein 0.0 fadeout 0.0"));
                        }
                        if let Some(ref seq) = group.backstab_detect_seq_down {
                            appends.push(format!("$append {seq} snap fadein 0.0 fadeout 0.1"));
                        }
                        if let Some(ref seq) = group.backstab_detect_seq_idle {
                            appends.push(format!("$append {seq} snap fadein 0.0 fadeout 0.0"));
                        }
                        for opt_smd in [&group.backstab_detect_smd_up, &group.backstab_detect_smd_idle]
                            .into_iter()
                            .flatten()
                        {
                            let tp = smd_dir.join(opt_smd);
                            if tp.is_file() {
                                let tgt_text = read_text_lossy(&tp)?;
                                let patched = freeze_smd_to_frame0(&src_text, &tgt_text)?;
                                write_text_crlf(&tp, &patched)?;
                            }
                        }
                        if let (Some(ref idle_smd_name), Some(ref down_smd_name)) =
                            (&group.idle_smd, &group.backstab_detect_smd_down)
                        {
                            let idle_p = smd_dir.join(idle_smd_name);
                            let down_p = smd_dir.join(down_smd_name);
                            if idle_p.is_file() && down_p.is_file() {
                                let i_txt = read_text_lossy(&idle_p)?;
                                let d_txt = read_text_lossy(&down_p)?;
                                write_text_crlf(&down_p, &freeze_smd_to_frame0(&i_txt, &d_txt)?)?;
                            }
                        }
                    }
                }
            }

            // Replace backstab with normal attack
            if allow_bs && is_flag_on(settings, "Replace_backstab_with_normal_attack(y/n)") {
                let choice = get_extra_value(
                    settings,
                    "Choose_normal_attack(poke/horizontal_swipe/diagonal_swipe)",
                )
                .unwrap_or_else(|| "poke".to_string());
                let normal_smd = match choice.as_str() {
                    "horizontal_swipe" => group.horizontal_stab_smd.as_deref(),
                    "diagonal_swipe" => group.diagonal_stab_smd.as_deref(),
                    _ => group.poke_stab_smd.as_deref(),
                };
                if let (Some(src_name), Some(dst_name)) = (normal_smd, group.backstab_attack_smd.as_deref()) {
                    let src = smd_dir.join(src_name);
                    let dst = smd_dir.join(dst_name);
                    if src.is_file() && dst.is_file() {
                        let _ = fs::copy(&src, &dst);
                    }
                }
            }

            // Static backstab
            if allow_bs && is_flag_on(settings, "Static_backstab(y/n)") {
                if let Some(ref idle_smd_name) = group.idle_smd {
                    let idle_p = smd_dir.join(idle_smd_name);
                    if idle_p.is_file() {
                        let idle_txt = read_text_lossy(&idle_p)?;
                        for seq in [&group.backstab_attack_seq, &group.backstab_stun_seq].into_iter().flatten() {
                            appends.push(format!("$append {seq} fadein 0.2 fadeout 0.2"));
                        }
                        for smd_name in [&group.backstab_attack_smd, &group.backstab_stun_smd].into_iter().flatten() {
                            let tp = smd_dir.join(smd_name);
                            if tp.is_file() {
                                let t_txt = read_text_lossy(&tp)?;
                                write_text_crlf(&tp, &freeze_smd_to_frame0(&idle_txt, &t_txt)?)?;
                            }
                        }
                    }
                }
            }

            // Static backstab detection
            if allow_det && is_flag_on(settings, "Static_backstab_detection(y/n)") {
                if let Some(ref idle_smd_name) = group.idle_smd {
                    let idle_p = smd_dir.join(idle_smd_name);
                    if idle_p.is_file() {
                        let idle_txt = read_text_lossy(&idle_p)?;
                        for seq in [
                            &group.backstab_detect_seq_up,
                            &group.backstab_detect_seq_down,
                            &group.backstab_detect_seq_idle,
                        ]
                        .into_iter()
                        .flatten()
                        {
                            appends.push(format!("$append {seq} fadein 0.2 fadeout 0.2"));
                        }
                        for smd_name in [
                            &group.backstab_detect_smd_up,
                            &group.backstab_detect_smd_down,
                            &group.backstab_detect_smd_idle,
                        ]
                        .into_iter()
                        .flatten()
                        {
                            let tp = smd_dir.join(smd_name);
                            if tp.is_file() {
                                let t_txt = read_text_lossy(&tp)?;
                                write_text_crlf(&tp, &freeze_smd_to_frame0(&idle_txt, &t_txt)?)?;
                            }
                        }
                    }
                }
            }
        }

        // 4. change_position_and_rotation
        if !hidden && !is_zero_transform(settings) {
            for seq in &group.position_seqs {
                appends.push(format!("$append {seq} {pos_rot}"));
            }
        }

        // 5. Static animation SMDs (using idle frame 0)
        if let Some(ref idle_smd_name) = group.idle_smd {
            let idle_path = smd_dir.join(idle_smd_name);
            let idle_txt_opt = if idle_path.is_file() {
                read_text_lossy(&idle_path).ok()
            } else {
                None
            };

            let allow_reload = !hidden || is_keep_visible_active(settings, "Keep_reload_visible(y/n)");
            let allow_draw = !hidden || is_keep_visible_active(settings, "Keep_draw_visible(y/n)");
            let allow_idle = !hidden || is_keep_visible_active(settings, "Keep_idle_visible(y/n)");
            let allow_attack = !hidden || is_keep_visible_active(settings, "Keep_attack_visible(y/n)");
            let allow_sec = !hidden || is_keep_visible_active(settings, "Keep_secondary_attack_visible(y/n)");
            let more_static_idle = is_flag_on(settings, "More_static_idle(y/n)");

            let static_reload = allow_reload && is_flag_on(settings, "Static_reload(y/n)");
            let static_draw = allow_draw && is_flag_on(settings, "Static_draw(y/n)");
            let static_idle = allow_idle && is_flag_on(settings, "Static_idle(y/n)");
            let static_attack = allow_attack && is_flag_on(settings, "Static_attack(y/n)");
            let static_sec = allow_sec && is_flag_on(settings, "Static_secondary_attack(y/n)");

            if let Some(ref idle_txt) = idle_txt_opt {
                if static_reload {
                    for seq in &group.reload_seqs {
                        appends.push(format!("$append {seq} fadein 0.2 fadeout 0.2"));
                    }
                    freeze_smd_list(idle_txt, &smd_dir, &group.reload_smds, warnings)?;
                }
                if static_draw {
                    if let Some(ref draw) = group.draw_seq {
                        appends.push(format!("$append {draw} snap fadein 0.0 fadeout 0.2"));
                        if draw == "ed_draw" {
                            qc_text = strip_sequence_particle_effects(&qc_text, "ed_draw");
                        }
                    }
                    if let Some(ref draw_smd) = group.draw_smd {
                        freeze_smd_list(idle_txt, &smd_dir, std::slice::from_ref(draw_smd), warnings)?;
                    }
                }
                if static_idle {
                    if let Some(ref idle) = group.idle_seq {
                        appends.push(format!("$append {idle} fadein 0.2 fadeout 0.2"));
                    }
                    freeze_smd_list(idle_txt, &smd_dir, std::slice::from_ref(idle_smd_name), warnings)?;
                }
                if static_attack {
                    if !more_static_idle {
                        for seq in &group.attack_seqs {
                            appends.push(format!("$append {seq} fadein 0.2 fadeout 0.2"));
                        }
                    }
                    freeze_smd_list(idle_txt, &smd_dir, &group.attack_smds, warnings)?;
                }
                if static_sec {
                    for seq in &group.secondary_attack_seqs {
                        appends.push(format!("$append {seq} fadein 0.2 fadeout 0.2"));
                    }
                    freeze_smd_list(idle_txt, &smd_dir, &group.secondary_attack_smds, warnings)?;
                }
            }
        }

        // 6. remove_shells
        if is_flag_on(settings, "Remove_shells(y/n)")
            && !matches!(class_rules.id.as_str(), "demoman" | "medic" | "spy")
        {
            qc_text = remove_shell_events(&qc_text, &group.position_seqs);
        }

        // 7. original_sound_to_stock
        if group.tag == "original" && is_flag_on(settings, "Replace_reload_sound_with_stock(y/n)") {
            qc_text = replace_original_reload_sound(&qc_text, &group.reload_seqs);
        }

        // 8. remove_left_arm / remove_right_arm (Sniper Huntsman bug fix!)
        let wants_left_arm = is_flag_on(settings, "Remove_left_arm(y/n)");
        let wants_right_arm = class_rules.id == "sniper" && is_flag_on(settings, "Remove_right_arm(y/n)");
        let any_keep_visible = !hidden
            || is_keep_visible_active(settings, "Keep_draw_visible(y/n)")
            || is_keep_visible_active(settings, "Keep_attack_visible(y/n)")
            || is_keep_visible_active(settings, "Keep_reload_visible(y/n)")
            || is_keep_visible_active(settings, "Keep_idle_visible(y/n)")
            || is_keep_visible_active(settings, "Keep_secondary_attack_visible(y/n)");

        if (wants_left_arm || wants_right_arm) && any_keep_visible {
            if !added_weightlists {
                for (wl_name, entries) in &class_rules.weightlists {
                    if wl_name == "remove_right_arm" {
                        continue;
                    }
                    weightlist_blocks.push((
                        wl_name.clone(),
                        format_weightlist_block(wl_name, entries),
                        format_hidden_layer_sequence(wl_name, &hidden_smd_rel),
                    ));
                }
                added_weightlists = true;
            }
            if wants_right_arm && !added_right_arm_weightlist {
                if let Some(entries) = class_rules.weightlists.get("remove_right_arm") {
                    weightlist_blocks.push((
                        "remove_right_arm".to_string(),
                        format_weightlist_block("remove_right_arm", entries),
                        format_hidden_layer_sequence("remove_right_arm", &hidden_smd_rel),
                    ));
                    added_right_arm_weightlist = true;
                }
            }

            let layer_name = if wants_right_arm {
                "remove_right_arm"
            } else {
                "remove_left_arm"
            };
            for seq in &group.position_seqs {
                appends.push(format!("$append {seq} addlayer \"{layer_name}\""));
            }

            if is_flag_on(settings, "Static_reload(y/n)") {
                for rel in &group.reload_seqs {
                    appends.push(format!("$append {rel} addlayer \"remove_shell\""));
                }
            }
            if wants_left_arm {
                apply_shell_fixes_for_group(&class_rules.id, &group.tag, is_custom_anim, &mut appends);
            }
        }
    }

    if let Some(ref declared) = declared_seqs {
        appends.retain(|line| match append_target_seq(line) {
            Some(seq) => declared.contains(&seq.to_ascii_lowercase()),
            None => true,
        });
    }

    let final_weightlists: Vec<(String, String)> = weightlist_blocks
        .into_iter()
        .filter(|(wl_name, _, _)| {
            if declared_seqs.is_none() {
                return true;
            }
            let needle = format!("\"{}\"", wl_name.to_ascii_lowercase());
            appends.iter().any(|l| {
                let ll = l.to_ascii_lowercase();
                (ll.contains("addlayer") || ll.contains("blendlayer")) && ll.contains(&needle)
            })
        })
        .map(|(_, wl_block, seq_block)| (wl_block, seq_block))
        .collect();

    let append_count = appends.len();
    if !final_weightlists.is_empty() || !appends.is_empty() {
        qc_text.push('\n');
        qc_text.push_str("// --- TF2 Viewmodel Studio (Horsie-compatible) ---\n");
        for (wl_block, seq_block) in final_weightlists {
            qc_text.push_str(&wl_block);
            qc_text.push_str(&seq_block);
        }
        for line in appends {
            qc_text.push_str(&line);
            qc_text.push('\n');
        }
    }

    write_text_crlf(&qc_path, &qc_text)?;
    Ok(if filter_to_present_seqs {
        append_count
    } else {
        patched_groups
    })
}

/// Returns true when a standalone `v_model` group has any non-default edit worth recompiling.
/// Avoids overwriting untouched stock watch/PDA models (or third-party skins) in the output VPK.
pub fn is_standalone_vmodel_modified(settings: &GroupSettings) -> bool {
    !is_zero_transform(settings)
        || settings.hidden
        || is_flag_on(settings, "Static_draw(y/n)")
        || is_flag_on(settings, "Static_idle(y/n)")
}

/// Patches a standalone legacy `v_model` QC & animation SMDs (Spy watches / Disguise Kit).
/// Preserves `$texturegroup`, `$cdmaterials`, `$attachment` (`controlpanel0_ll` / `controlpanel0_ur`),
/// and sound events while applying `$append` origin/angles, hiding, and static overrides.
pub fn patch_standalone_vmodel_qc_and_smds(
    class_id: &str,
    tag: &str,
    vmodel_stem: &str,
    settings: &GroupSettings,
    qc_dir: &Path,
    warnings: &mut Vec<String>,
) -> Result<usize, String> {
    let qc_path = qc_dir.join(format!("{vmodel_stem}.qc"));
    let smd_dir = qc_dir.join(format!("{vmodel_stem}_anims"));
    let mut qc_text = read_text_lossy(&qc_path)?;
    qc_text = replace_snap(&qc_text);
    let declared = collect_declared_sequences(&qc_text);

    let mut appends: Vec<String> = Vec::new();
    let hidden = settings.hidden;
    let pos_rot = origin_angles_clause_for_group(class_id, tag, settings);
    let hide_clause = "origin 0 -9999 9999 fadein 0.0 fadeout 0.0 snap";
    let has_draw = declared.contains("draw");
    let has_idle = declared.contains("idle");
    let has_holster = declared.contains("holster");

    if has_draw {
        appends.push("$append draw snap fadein 0.0 fadeout 0.1".to_string());
    }

    if hidden {
        if has_draw {
            if is_keep_visible_active(settings, "Keep_draw_visible(y/n)") {
                appends.push(format!("$append draw {pos_rot}"));
            } else {
                appends.push(format!("$append draw {hide_clause}"));
            }
        }
        if has_idle {
            if is_keep_visible_active(settings, "Keep_idle_visible(y/n)") {
                appends.push(format!("$append idle {pos_rot}"));
            } else {
                appends.push(format!("$append idle {hide_clause}"));
            }
        }
        if has_holster {
            appends.push(format!("$append holster {hide_clause}"));
        }
    } else if !is_zero_transform(settings) {
        for seq in ["draw", "idle", "holster"] {
            if declared.contains(seq) {
                appends.push(format!("$append {seq} {pos_rot}"));
            }
        }
    }

    // Freeze draw/idle SMDs to idle frame 0 only when requested and visible.
    let allow_draw = !hidden || is_keep_visible_active(settings, "Keep_draw_visible(y/n)");
    let allow_idle = !hidden || is_keep_visible_active(settings, "Keep_idle_visible(y/n)");
    let want_static_draw = allow_draw && is_flag_on(settings, "Static_draw(y/n)") && has_draw;
    let want_static_idle = allow_idle && is_flag_on(settings, "Static_idle(y/n)") && has_idle;
    if want_static_draw || want_static_idle {
        let idle_smd = smd_dir.join("idle.smd");
        if idle_smd.is_file() {
            match read_text_lossy(&idle_smd) {
                Ok(idle_txt) => {
                    if want_static_draw {
                        let draw_smd = smd_dir.join("draw.smd");
                        if draw_smd.is_file() {
                            freeze_smd_list(
                                &idle_txt,
                                &smd_dir,
                                &["draw.smd".to_string()],
                                warnings,
                            )?;
                            appends.push("$append draw snap fadein 0.0 fadeout 0.2".to_string());
                        } else {
                            warnings.push(format!(
                                "draw.smd not found for standalone static override: {vmodel_stem}"
                            ));
                        }
                    }
                    if want_static_idle {
                        freeze_smd_list(
                            &idle_txt,
                            &smd_dir,
                            &["idle.smd".to_string()],
                            warnings,
                        )?;
                        appends.push("$append idle fadein 0.2 fadeout 0.2".to_string());
                    }
                }
                Err(e) => warnings.push(format!(
                    "Failed reading idle.smd for standalone static override ({vmodel_stem}): {e}"
                )),
            }
        } else {
            warnings.push(format!(
                "idle.smd not found for standalone static override: {vmodel_stem}"
            ));
        }
    }

    let append_count = appends.len();
    if !appends.is_empty() {
        qc_text.push('\n');
        qc_text.push_str("// --- TF2 Viewmodel Studio (standalone v_model) ---\n");
        for line in appends {
            qc_text.push_str(&line);
            qc_text.push('\n');
        }
    }

    write_text_crlf(&qc_path, &qc_text)?;
    Ok(append_count)
}

fn freeze_smd_list(
    idle_txt: &str,
    smd_dir: &Path,
    smds: &[String],
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    for smd_name in smds {
        let p = smd_dir.join(smd_name);
        if !p.is_file() {
            warnings.push(format!("SMD not found for static override: {smd_name}"));
            continue;
        }
        let target_txt = read_text_lossy(&p)?;
        let frozen = freeze_smd_to_frame0(idle_txt, &target_txt)?;
        write_text_crlf(&p, &frozen)?;
    }
    Ok(())
}

pub const CFG_BLOCK_START_MARKER: &str = "// >>> TF2 Viewmodel Studio >>>";
pub const CFG_BLOCK_END_MARKER: &str = "// <<< TF2 Viewmodel Studio <<<";
pub const PRELOAD_EXEC_LINE: &str = "exec horsies_viewmodel_editor/preloading.cfg";

/// Returns true when the text contains a valid closed TF2 Viewmodel Studio marker block.
pub fn has_marked_cfg_block(content: &str) -> bool {
    let mut in_block = false;
    for line in content.lines() {
        let t = line.trim();
        if t == CFG_BLOCK_START_MARKER {
            in_block = true;
        } else if t == CFG_BLOCK_END_MARKER && in_block {
            return true;
        }
    }
    false
}

/// Returns true when marker comments are malformed (unclosed start or stray end marker).
pub fn has_malformed_cfg_markers(content: &str) -> bool {
    let mut in_block = false;
    for line in content.lines() {
        let t = line.trim();
        if t == CFG_BLOCK_START_MARKER {
            if in_block {
                return true;
            }
            in_block = true;
        } else if t == CFG_BLOCK_END_MARKER {
            if !in_block {
                return true;
            }
            in_block = false;
        }
    }
    in_block
}

fn split_cfg_statements(line: &str) -> Vec<&str> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut in_quotes = false;
    let mut escaped = false;
    let mut start = 0;
    for i in 0..bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            continue;
        }
        if in_quotes && b == b'\\' {
            escaped = true;
            continue;
        }
        if b == b'"' {
            in_quotes = !in_quotes;
        } else if !in_quotes && b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            out.push(&line[start..i]);
            return out;
        } else if !in_quotes && b == b';' {
            out.push(&line[start..i]);
            start = i + 1;
        }
    }
    if start < line.len() {
        out.push(&line[start..]);
    }
    out
}

fn tokenize_cfg_statement(stmt: &str) -> Vec<String> {
    let chars: Vec<char> = stmt.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        if chars[i] == '"' {
            i += 1;
            let mut buf = String::new();
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    let next = chars[i + 1];
                    if next == '"' {
                        buf.push('"');
                        i += 2;
                        continue;
                    }
                    // Preserve single backslashes in Source paths (e.g. `exec "dir\file.cfg"`).
                    if next == '\\' {
                        buf.push('\\');
                        i += 2;
                        continue;
                    }
                }
                buf.push(chars[i]);
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            tokens.push(buf);
        } else {
            let mut buf = String::new();
            while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '"' {
                buf.push(chars[i]);
                i += 1;
            }
            tokens.push(buf);
        }
    }
    tokens
}

/// Returns true when a top-level uncommented `exec horsies_viewmodel_editor/preloading[.cfg]`
/// command is present (ignoring `bind`, `alias`, `echo`, and comments).
pub fn has_preload_exec_line(content: &str) -> bool {
    for line in content.lines() {
        for stmt in split_cfg_statements(line) {
            let tokens = tokenize_cfg_statement(stmt);
            if tokens.len() < 2 {
                continue;
            }
            if !tokens[0].eq_ignore_ascii_case("exec") {
                continue;
            }
            let target = tokens[1]
                .trim()
                .replace('\\', "/")
                .to_ascii_lowercase();
            let norm = target.trim_start_matches('/');
            if norm == "horsies_viewmodel_editor/preloading.cfg"
                || norm == "horsies_viewmodel_editor/preloading"
            {
                return true;
            }
        }
    }
    false
}

/// Strips only properly closed TF2 Viewmodel Studio marker blocks while preserving all user lines.
/// If a start marker has no matching end marker, its trailing lines are preserved intact.
pub fn strip_marked_cfg_block(base_content: &str) -> String {
    let mut kept = Vec::new();
    let mut pending: Option<Vec<String>> = None;
    for line in base_content.lines() {
        let t = line.trim();
        if t == CFG_BLOCK_START_MARKER && pending.is_none() {
            pending = Some(vec![line.to_string()]);
            continue;
        }
        if let Some(ref mut buf) = pending {
            if t == CFG_BLOCK_END_MARKER {
                // Valid closed block — drop it.
                pending = None;
            } else {
                buf.push(line.to_string());
            }
            continue;
        }
        kept.push(line.to_string());
    }
    if let Some(unclosed) = pending {
        // Never truncate user lines on an unclosed marker.
        kept.extend(unclosed);
    }
    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }
    if kept.is_empty() {
        String::new()
    } else {
        kept.join("\r\n") + "\r\n"
    }
}

/// Checked variant of `patch_marked_cfg_block` that refuses to modify files with broken markers.
pub fn try_patch_marked_cfg_block(
    base_content: &str,
    enable_preload: bool,
    disable_tracers: bool,
    hide_errors: bool,
) -> Result<String, String> {
    if has_malformed_cfg_markers(base_content) {
        return Err(
            "Config file contains an unclosed or mismatched TF2 Viewmodel Studio marker block. Fix or remove the marker comment before updating."
                .to_string(),
        );
    }
    Ok(patch_marked_cfg_block(
        base_content,
        enable_preload,
        disable_tracers,
        hide_errors,
    ))
}

/// Idempotently patches a Source `.cfg` / `cfg/valve.rc` file using marker comments
/// so repeated updates never duplicate lines and removing options cleans up cleanly.
pub fn patch_marked_cfg_block(
    base_content: &str,
    enable_preload: bool,
    disable_tracers: bool,
    hide_errors: bool,
) -> String {
    let mut kept: Vec<String> = strip_marked_cfg_block(base_content)
        .lines()
        .map(str::to_string)
        .collect();

    let mut block = Vec::new();
    if enable_preload {
        block.push(PRELOAD_EXEC_LINE.to_string());
    }
    if disable_tracers {
        block.push("r_drawtracers_firstperson 0".to_string());
    }
    if hide_errors {
        block.push("con_filter_enable 1; con_filter_text_out \"particle\"".to_string());
    }

    if !block.is_empty() {
        if !kept.is_empty() {
            kept.push(String::new());
        }
        kept.push(CFG_BLOCK_START_MARKER.to_string());
        kept.extend(block);
        kept.push(CFG_BLOCK_END_MARKER.to_string());
    }

    if kept.is_empty() {
        String::new()
    } else {
        kept.join("\r\n") + "\r\n"
    }
}

/// Idempotently patches `cfg/valve.rc` using marker comments so repeated builds never duplicate lines.
pub fn patch_valve_rc(
    base_content: &str,
    enable_preload: bool,
    disable_tracers: bool,
    hide_errors: bool,
) -> String {
    patch_marked_cfg_block(base_content, enable_preload, disable_tracers, hide_errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_replace_snap_and_fades() {
        let qc = "$sequence \"sg_draw\" {\n\t\"sg_draw.smd\"\n\tsnap\n\tfadein 0.2\n\tfadeout 0.2\n}";
        let out = replace_snap(qc);
        assert!(!out.contains("\nsnap"));
        assert!(!out.contains("fadein 0.2"));
        assert!(out.contains("fadein 0.0\nfadeout 0.1\n}"));
    }

    #[test]
    fn test_remove_blend_of_sequences_all_slots() {
        let qc = "$sequence \"a\" {\n  blendlayer \"seq_one\" 0 1 2 3\n  addlayer \"seq_five\"\n  addlayer \"keep_me\"\n}";
        let out = remove_blend_of_sequences(qc, &["seq_one", "seq_two", "seq_three", "seq_four", "seq_five"]);
        assert!(!out.contains("seq_one"));
        assert!(!out.contains("seq_five"));
        assert!(out.contains("keep_me"));
    }

    #[test]
    fn test_remove_shells_and_scoped_ed_draw_particles() {
        let qc = "$sequence \"sg_fire\" {\n\t{ event 6002 1 \"\" }\n}\n$sequence \"other\" {\n\t{ event 6002 1 \"\" }\n}";
        let out = remove_shell_events(qc, &["sg_fire".to_string()]);
        assert!(out.contains("////{ event 6002 1 \"\" }"));
        assert_eq!(out.matches("////{ event 6002").count(), 1);

        let scout_qc = "$sequence \"ed_draw\" {\n\t{ event AE_CL_CREATE_PARTICLE_EFFECT 1 }\n}\n$sequence \"cola_draw\" {\n\t{ event AE_CL_CREATE_PARTICLE_EFFECT 2 }\n}";
        let scout_out = strip_sequence_particle_effects(scout_qc, "ed_draw");
        assert!(!scout_out.contains("PARTICLE_EFFECT 1"));
        assert!(scout_out.contains("PARTICLE_EFFECT 2"));
    }

    #[test]
    fn test_freeze_smd_to_frame0() {
        let idle = "version 1\nnodes\n0 \"root\" -1\nend\nskeleton\ntime 0\n0 1.0 2.0 3.0 0 0 0\ntime 1\n0 9.0 9.0 9.0 0 0 0\nend\n";
        let target = "version 1\nnodes\n0 \"root\" -1\nend\nskeleton\ntime 0\n0 0 0 0 0 0 0\ntime 1\n0 5 5 5 0 0 0\ntime 2\n0 6 6 6 0 0 0\nend\n";
        let out = freeze_smd_to_frame0(idle, target).expect("freeze smd");
        assert_eq!(out.matches("0 1.0 2.0 3.0 0 0 0").count(), 3);
        assert!(out.contains("time 2"));
    }

    #[test]
    fn test_fix_custom_qc_rejects_includemodel() {
        let qc = "$modelname \"weapons/c_models/c_scout_animations.mdl\"\n$includemodel \"foo.mdl\"";
        let err = fix_custom_qc_and_smd(qc, "c_scout_animations", "bad.vpk", Path::new(".")).unwrap_err();
        assert!(err.contains("$includemodel"));
    }

    #[test]
    fn test_fix_custom_qc_ignores_commented_includemodel() {
        let qc = "$modelname \"weapons/c_models/c_scout_animations.mdl\"\n// $includemodel \"bar.mdl\"\n/* $includemodel \"baz.mdl\" */\n";
        let res = fix_custom_qc_and_smd(qc, "c_scout_animations", "pack.vpk", Path::new("."));
        assert!(res.is_ok(), "commented $includemodel must not fail: {res:?}");
    }

    #[test]
    fn test_fix_custom_qc_renames_weightlist_and_modelname() {
        let qc = "$modelname \"custom/path.mdl\"\n$weightlist \"weights_r_handposes\" {\n}";
        let out = fix_custom_qc_and_smd(qc, "c_soldier_animations", "anim.vpk", Path::new(".")).unwrap();
        assert!(out.contains("$modelname \"weapons/c_models/c_soldier_animations.mdl\""));
        assert!(out.contains("weights_r_handposes_BUGGED"));
    }

    #[test]
    fn test_fix_custom_qc_preserves_referenced_weights_r_handposes() {
        let qc = "$modelname \"../custom/ZZZ/pose_params.mdl\"\n\
                  $weightlist \"weights_r_handposes\" {\n\t\"bip_hand_R\" 1\n}\n\
                  $animation \"a_pose\" {\n\tweightlist \"weights_r_handposes\"\n}\n";
        let out = fix_custom_qc_with_target(
            qc,
            "pose_params",
            "weapons/c_models/Animations/Scout/pose_params.mdl",
            "KylulAnimsAIO.vpk",
            Path::new("."),
            false,
        )
        .unwrap();
        assert!(out.contains("$modelname \"weapons/c_models/Animations/Scout/pose_params.mdl\""));
        assert!(out.contains("$weightlist \"weights_r_handposes\" {"));
        assert!(!out.contains("weights_r_handposes_BUGGED"));
    }

    #[test]
    fn test_patch_sub_mdl_filters_appends_to_declared_sequences() {
        let dir = std::env::temp_dir().join("tf2vm_sub_mdl_filter_test");
        let anims = dir.join("scatter_gun_anims");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&anims).unwrap();
        fs::write(anims.join("sg_idle.smd"), "version 1\nnodes\nend\nskeleton\ntime 0\nend\n").unwrap();
        fs::write(
            dir.join("scatter_gun.qc"),
            "$modelname \"weapons/c_models/Animations/Scout/scatter_gun.mdl\"\n\
             $sequence \"sg_idle\" {\n\t\"scatter_gun_anims\\sg_idle.smd\"\n}\n\
             $declaresequence \"b_idle\"\n",
        )
        .unwrap();

        let cr = crate::horsie::compiler_rules::class_rules("scout").unwrap();
        let mut settings = std::collections::HashMap::new();
        let mut extra = std::collections::BTreeMap::new();
        extra.insert("•Remove_left_arm(y/n)".to_string(), "y".to_string());
        settings.insert(
            "scatterguns".to_string(),
            GroupSettings {
                x_position: 2.0,
                y_position: -1.0,
                z_position: 3.0,
                x_rotation: 0.0,
                y_rotation: 0.0,
                z_rotation: 0.0,
                hidden: false,
                extra,
            },
        );
        let mut warnings = Vec::new();
        let count = patch_sub_mdl_qc_and_smds(cr, &settings, &dir, "scatter_gun", &mut warnings).unwrap();
        assert!(count > 0);
        let out = fs::read_to_string(dir.join("scatter_gun.qc")).unwrap();
        assert!(out.contains("$append sg_idle origin 2 -1 3"));
        assert!(out.contains("scatter_gun_anims\\sg_idle.smd"));
        assert!(!out.contains("$append b_idle"));
        assert!(!out.contains("$append ss_draw"));
        assert!(out.contains("$weightlist \"remove_left_arm\""));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_valve_rc_patch_idempotent() {
        let base = "r_decal_cullsize 1\r\n";
        let once = patch_valve_rc(base, true, true, false);
        let twice = patch_valve_rc(&once, true, false, true);
        assert_eq!(twice.matches("TF2 Viewmodel Studio >>>").count(), 1);
        assert!(!twice.contains("r_drawtracers_firstperson 0"));
        assert!(twice.contains("con_filter_text_out \"particle\""));
    }

    #[test]
    fn test_marked_cfg_block_detect_and_strip() {
        let base = "alias foo bar\r\n// exec horsies_viewmodel_editor/preloading.cfg\r\n";
        assert!(!has_marked_cfg_block(base));
        assert!(!has_preload_exec_line(base));

        let patched = patch_marked_cfg_block(base, true, true, false);
        assert!(has_marked_cfg_block(&patched));
        assert!(has_preload_exec_line(&patched));
        assert!(patched.contains("alias foo bar"));

        let cleaned = strip_marked_cfg_block(&patched);
        assert!(!has_marked_cfg_block(&cleaned));
        assert!(!has_preload_exec_line(&cleaned));
        assert!(cleaned.contains("alias foo bar"));

        let empty_cleaned = patch_marked_cfg_block(&patch_marked_cfg_block("", true, false, false), false, false, false);
        assert!(empty_cleaned.is_empty());
    }

    #[test]
    fn test_unclosed_marker_preserves_trailing_lines() {
        let broken = format!(
            "alias keep_top 1\r\n{CFG_BLOCK_START_MARKER}\r\nexec horsies_viewmodel_editor/preloading.cfg\r\nalias keep_bottom 2\r\n"
        );
        assert!(!has_marked_cfg_block(&broken));
        assert!(has_malformed_cfg_markers(&broken));
        let stripped = strip_marked_cfg_block(&broken);
        assert!(stripped.contains("alias keep_top 1"));
        assert!(stripped.contains("alias keep_bottom 2"));
        assert!(try_patch_marked_cfg_block(&broken, true, false, false).is_err());
    }

    #[test]
    fn test_huntsman_flip_viewmodel_compensation() {
        let s = GroupSettings {
            x_position: 6.5,
            y_position: -1.5,
            z_position: 2.0,
            x_rotation: 10.0,
            y_rotation: 15.0,
            z_rotation: -8.0,
            hidden: false,
            extra: std::collections::BTreeMap::new(),
        };
        assert_eq!(
            origin_angles_clause_for_group("sniper", "huntsman", &s),
            "origin -6.5 -1.5 2 angles 10 -15 8"
        );
        assert_eq!(
            origin_angles_clause_for_group("sniper", "huntsmaninspect", &s),
            "origin -6.5 -1.5 2 angles 10 -15 8"
        );
        assert_eq!(
            origin_angles_clause_for_group("sniper", "sniperrifles", &s),
            "origin 6.5 -1.5 2 angles 10 15 -8"
        );
    }

    #[test]
    fn test_has_preload_exec_line_tokenization() {
        assert!(has_preload_exec_line("exec \"horsies_viewmodel_editor/preloading.cfg\""));
        assert!(has_preload_exec_line("EXEC  horsies_viewmodel_editor\\preloading.cfg"));
        assert!(has_preload_exec_line("alias a 1; exec horsies_viewmodel_editor/preloading"));
        assert!(!has_preload_exec_line("alias p \"exec horsies_viewmodel_editor/preloading.cfg\""));
        assert!(!has_preload_exec_line("echo exec horsies_viewmodel_editor/preloading.cfg"));
        assert!(!has_preload_exec_line("bind f9 \"exec horsies_viewmodel_editor/preloading.cfg\""));
    }

    #[test]
    fn test_is_standalone_vmodel_modified_checks_effective_flags() {
        let mut s = GroupSettings::default();
        assert!(!is_standalone_vmodel_modified(&s));

        s.extra.insert("Keep_draw_visible(y/n)".into(), "y".into());
        s.extra.insert("Keep_idle_visible(y/n)".into(), "y".into());
        assert!(!is_standalone_vmodel_modified(&s));

        s.extra.insert("Static_idle(y/n)".into(), "y".into());
        assert!(is_standalone_vmodel_modified(&s));

        let mut moved = GroupSettings::default();
        moved.x_position = 0.5;
        assert!(is_standalone_vmodel_modified(&moved));

        let mut hidden = GroupSettings::default();
        hidden.hidden = true;
        assert!(is_standalone_vmodel_modified(&hidden));
    }

    #[test]
    fn test_patch_standalone_vmodel_preserves_attachments_and_handles_missing_holster() {
        let dir = std::env::temp_dir().join(format!(
            "tf2vm_standalone_qc_test_{}",
            std::process::id()
        ));
        let anims = dir.join("v_pda_spy_anims");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&anims).expect("create anims dir");

        let qc = r#"$modelname "weapons\v_models\v_pda_spy.mdl"
$attachment "controlpanel0_ll" "bottom_left" 0 0 0 rotate 0 0 0
$sequence "draw" {
	"v_pda_spy_anims\draw.smd"
	fadein 0.2
}
$sequence "idle" {
	"v_pda_spy_anims\idle.smd"
	fadein 0.2
}
"#;
        let idle_smd = "version 1\nnodes\n0 \"root\" -1\nend\nskeleton\ntime 0\n0 1.0 2.0 3.0 0.0 0.0 0.0\ntime 1\n0 9.0 9.0 9.0 0.0 0.0 0.0\nend\n";
        let draw_smd = "version 1\nnodes\n0 \"root\" -1\nend\nskeleton\ntime 0\n0 0.0 0.0 0.0 0.0 0.0 0.0\ntime 1\n0 5.0 5.0 5.0 0.0 0.0 0.0\nend\n";
        fs::write(dir.join("v_pda_spy.qc"), qc).unwrap();
        fs::write(anims.join("idle.smd"), idle_smd).unwrap();
        fs::write(anims.join("draw.smd"), draw_smd).unwrap();

        let mut settings = GroupSettings {
            x_position: 2.0,
            hidden: true,
            ..Default::default()
        };
        settings.extra.insert("Keep_draw_visible(y/n)".into(), "y".into());
        settings.extra.insert("Static_draw(y/n)".into(), "y".into());
        settings.extra.insert("Static_idle(y/n)".into(), "y".into());

        let mut warnings = Vec::new();
        let count = patch_standalone_vmodel_qc_and_smds(
            "spy",
            "disguisekit",
            "v_pda_spy",
            &settings,
            &dir,
            &mut warnings,
        )
        .expect("patch standalone qc");
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(count, 4);

        let patched_qc = fs::read_to_string(dir.join("v_pda_spy.qc")).unwrap();
        assert!(patched_qc.contains("$attachment \"controlpanel0_ll\""));
        assert!(patched_qc.contains("$append draw origin 2 0 0 angles 0 0 0"));
        assert!(patched_qc.contains("$append idle origin 0 -9999 9999 fadein 0.0 fadeout 0.0 snap"));
        assert!(!patched_qc.contains("$append holster"));
        assert!(patched_qc.contains("$append draw snap fadein 0.0 fadeout 0.2"));
        assert!(!patched_qc.contains("$append idle fadein 0.2 fadeout 0.2"));

        let patched_draw = fs::read_to_string(anims.join("draw.smd")).unwrap();
        assert!(patched_draw.contains("0 1.0 2.0 3.0 0.0 0.0 0.0"));

        // Verify missing draw.smd warns without emitting a dangling static draw $append
        let _ = fs::remove_file(anims.join("draw.smd"));
        fs::write(dir.join("v_pda_spy.qc"), qc).unwrap();
        let mut missing_draw_warnings = Vec::new();
        let missing_draw_count = patch_standalone_vmodel_qc_and_smds(
            "spy",
            "disguisekit",
            "v_pda_spy",
            &settings,
            &dir,
            &mut missing_draw_warnings,
        )
        .expect("patch with missing draw");
        assert!(
            missing_draw_warnings
                .iter()
                .any(|w| w.contains("draw.smd not found")),
            "expected missing draw.smd warning, got {missing_draw_warnings:?}"
        );
        assert_eq!(missing_draw_count, 3);
        let missing_draw_qc = fs::read_to_string(dir.join("v_pda_spy.qc")).unwrap();
        assert!(!missing_draw_qc.contains("$append draw snap fadein 0.0 fadeout 0.2"));

        // Verify missing idle.smd emits warning when static override is requested
        let _ = fs::remove_file(anims.join("idle.smd"));
        fs::write(dir.join("v_pda_spy.qc"), qc).unwrap();
        let mut missing_warnings = Vec::new();
        patch_standalone_vmodel_qc_and_smds(
            "spy",
            "disguisekit",
            "v_pda_spy",
            &settings,
            &dir,
            &mut missing_warnings,
        )
        .expect("patch with missing idle");
        assert!(
            missing_warnings.iter().any(|w| w.contains("idle.smd not found")),
            "expected missing idle.smd warning, got {missing_warnings:?}"
        );

        // Verify collect_declared_sequences rejects directives sharing the $sequence prefix
        let decl = collect_declared_sequences(
            "$sequence \"draw\" {\n}\n$sequence_custom \"fake\" {\n}\n$sequences \"other\" {\n}\n",
        );
        assert!(decl.contains("draw"));
        assert!(!decl.contains("fake"));
        assert!(!decl.contains("other"));

        let _ = fs::remove_dir_all(&dir);
    }
}
