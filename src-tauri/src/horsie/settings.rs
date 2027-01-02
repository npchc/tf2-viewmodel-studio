use crate::horsie::catalog::build_horsie_catalog;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GroupSettings {
    pub x_position: f32,
    pub y_position: f32,
    pub z_position: f32,
    pub x_rotation: f32,
    pub y_rotation: f32,
    pub z_rotation: f32,
    pub hidden: bool,
    /// Additional Horsie keys (e.g. `Remove_left_arm(y/n)` -> `"y"` / `"n"`)
    pub extra: BTreeMap<String, String>,
}

impl Default for GroupSettings {
    fn default() -> Self {
        Self {
            x_position: 0.0,
            y_position: 0.0,
            z_position: 0.0,
            x_rotation: 0.0,
            y_rotation: 0.0,
            z_rotation: 0.0,
            hidden: false,
            extra: BTreeMap::new(),
        }
    }
}

/// Parses a Horsie's Viewmodel Editor `settings_<class>.txt` file into per-group settings.
pub fn parse_horsie_settings(text: &str) -> HashMap<String, GroupSettings> {
    let mut result = HashMap::new();
    let mut active_tag: Option<String> = None;
    let mut current = GroupSettings::default();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if let Some(tag) = line.strip_prefix("&::") {
            let tag = tag.trim().to_string();
            if let Some(prev) = active_tag.as_ref() {
                if prev == &tag {
                    result.insert(tag, current);
                    active_tag = None;
                    current = GroupSettings::default();
                    continue;
                }
            }
            active_tag = Some(tag);
            current = GroupSettings::default();
            continue;
        }

        if active_tag.is_none() {
            continue;
        }

        if let Some((raw_k, raw_v)) = line.split_once('=') {
            let key = raw_k.trim().trim_start_matches('•').trim();
            let val = raw_v.trim();

            match key {
                "X_position" => current.x_position = val.parse().unwrap_or(0.0),
                "Y_position" => current.y_position = val.parse().unwrap_or(0.0),
                "Z_position" => current.z_position = val.parse().unwrap_or(0.0),
                "X_rotation" => current.x_rotation = val.parse().unwrap_or(0.0),
                "Y_rotation" => current.y_rotation = val.parse().unwrap_or(0.0),
                "Z_rotation" => current.z_rotation = val.parse().unwrap_or(0.0),
                "Hidden(y/n)" => current.hidden = val.eq_ignore_ascii_case("y"),
                other => {
                    current.extra.insert(other.to_string(), val.to_string());
                }
            }
        }
    }

    result
}

/// Serializes settings into a 100% Horsie-compatible `settings_<class>.txt`.
/// If `original_template` is provided, updates values in-place preserving formatting & comments.
pub fn serialize_horsie_settings(
    class_id: &str,
    groups: &HashMap<String, GroupSettings>,
    original_template: Option<&str>,
) -> String {
    if let Some(template) = original_template {
        return patch_template_in_place(template, groups);
    }

    let catalog = build_horsie_catalog();
    let cls = catalog.iter().find(|c| c.id.eq_ignore_ascii_case(class_id));
    let class_title = cls.map(|c| c.name.as_str()).unwrap_or(class_id);

    let mut out = String::new();
    out.push_str("Make sure not to break the tags.\r\n\r\n\r\n");
    out.push_str(&format!("{class_title} settings:\r\n\r\n"));

    if let Some(cls_def) = cls {
        for g_def in &cls_def.groups {
            // Standalone legacy v_models (e.g. Spy watches / Disguise Kit) are Studio-only
            // and intentionally omitted from settings_<class>.txt to keep Horsie's .bat 100% intact.
            if !g_def.standalone_v_models.is_empty() {
                continue;
            }
            let s = groups.get(&g_def.tag).cloned().unwrap_or_default();
            out.push_str("=========================================================================================================================================================\r\n");
            out.push_str(&format!("&::{}\r\n\r\n", g_def.tag));
            out.push_str(&format!("\t••{}:\r\n", g_def.label));
            out.push_str("\t\t•Position:\r\n");
            out.push_str(&format!("\t\t\tX_position={}\r\n", fmt_num(s.x_position)));
            out.push_str(&format!("\t\t\tY_position={}\r\n", fmt_num(s.y_position)));
            out.push_str(&format!("\t\t\tZ_position={}\r\n", fmt_num(s.z_position)));
            out.push_str("\t\t•Rotation:\r\n");
            out.push_str(&format!("\t\t\tX_rotation={}\r\n", fmt_num(s.x_rotation)));
            out.push_str(&format!("\t\t\tY_rotation={}\r\n", fmt_num(s.y_rotation)));
            out.push_str(&format!("\t\t\tZ_rotation={}\r\n", fmt_num(s.z_rotation)));
            out.push_str(&format!(
                "\t\t•Hidden(y/n)={}\r\n",
                if s.hidden { "y" } else { "n" }
            ));

            for key in &g_def.extra_keys {
                let default_val = default_extra_value(key);
                let val = s
                    .extra
                    .get(key)
                    .map(|v| v.as_str())
                    .unwrap_or(default_val);
                let is_indented = key.starts_with("Keep_")
                    || key.starts_with("Instant_")
                    || key.starts_with("Replace_backstab")
                    || key.starts_with("Choose_normal_attack");
                if is_indented {
                    out.push_str(&format!("\t\t\t{key}={val}\r\n"));
                } else {
                    out.push_str(&format!("\t\t•{key}={val}\r\n"));
                }
            }
            out.push_str(&format!("\r\n&::{}\r\n", g_def.tag));
        }
    }

    out
}

fn patch_template_in_place(template: &str, groups: &HashMap<String, GroupSettings>) -> String {
    let mut lines_out = Vec::new();
    let mut active_tag: Option<String> = None;

    for raw_line in template.lines() {
        let trimmed = raw_line.trim();
        if let Some(tag) = trimmed.strip_prefix("&::") {
            let tag = tag.trim().to_string();
            if active_tag.as_deref() == Some(tag.as_str()) {
                active_tag = None;
            } else {
                active_tag = Some(tag);
            }
            lines_out.push(raw_line.to_string());
            continue;
        }

        if let Some(tag) = active_tag.as_deref() {
            if let Some(s) = groups.get(tag) {
                if let Some((lhs, _)) = raw_line.split_once('=') {
                    let key = lhs.trim().trim_start_matches('•').trim();
                    let replacement = match key {
                        "X_position" => Some(fmt_num(s.x_position)),
                        "Y_position" => Some(fmt_num(s.y_position)),
                        "Z_position" => Some(fmt_num(s.z_position)),
                        "X_rotation" => Some(fmt_num(s.x_rotation)),
                        "Y_rotation" => Some(fmt_num(s.y_rotation)),
                        "Z_rotation" => Some(fmt_num(s.z_rotation)),
                        "Hidden(y/n)" => Some(if s.hidden { "y" } else { "n" }.to_string()),
                        other => s.extra.get(other).cloned(),
                    };
                    if let Some(new_val) = replacement {
                        lines_out.push(format!("{lhs}={new_val}"));
                        continue;
                    }
                }
            }
        }
        lines_out.push(raw_line.to_string());
    }

    lines_out.join("\r\n")
}

pub fn default_extra_value(key: &str) -> &'static str {
    if key == "Keep_tracers_visible(y/n)"
        || key == "Keep_beam_visible(y/n)"
        || key == "Keep_flames_visible(y/n)"
    {
        "y"
    } else if key.starts_with("Choose_normal_attack") {
        "poke"
    } else {
        "n"
    }
}

pub fn is_group_modified(s: &GroupSettings) -> bool {
    if s.x_position.abs() > 0.001
        || s.y_position.abs() > 0.001
        || s.z_position.abs() > 0.001
        || s.x_rotation.abs() > 0.001
        || s.y_rotation.abs() > 0.001
        || s.z_rotation.abs() > 0.001
        || s.hidden
    {
        return true;
    }
    s.extra.iter().any(|(k, v)| v != default_extra_value(k))
}

fn fmt_num(v: f32) -> String {
    let rounded = (v * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < 1e-4 {
        format!("{}", rounded.round() as i32)
    } else {
        let s = format!("{rounded:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_horsie_roundtrip_parser_and_patcher() {
        let sample = r#"Make sure not to break the tags.

&::scatterguns
	••Scatterguns:
		•Position:
			X_position=-5.5
			Y_position=3
			Z_position=-2
		•Rotation:
			X_rotation=10
			Y_rotation=-4.25
			Z_rotation=0
		•Hidden(y/n)=n
			Keep_draw_visible(y/n)=y
		•Remove_left_arm(y/n)=y
&::scatterguns"#;

        let mut parsed = parse_horsie_settings(sample);
        let sg = parsed.get_mut("scatterguns").expect("scatterguns block");
        assert_eq!(sg.x_position, -5.5);
        assert_eq!(sg.y_position, 3.0);
        assert_eq!(sg.z_position, -2.0);
        assert_eq!(sg.x_rotation, 10.0);
        assert_eq!(sg.y_rotation, -4.25);
        assert!(!sg.hidden);
        assert_eq!(
            sg.extra.get("Remove_left_arm(y/n)").map(|s| s.as_str()),
            Some("y")
        );

        sg.x_position = -12.0;
        sg.hidden = true;
        let patched = serialize_horsie_settings("scout", &parsed, Some(sample));
        let reparsed = parse_horsie_settings(&patched);
        let sg2 = reparsed.get("scatterguns").unwrap();
        assert_eq!(sg2.x_position, -12.0);
        assert!(sg2.hidden);
        assert_eq!(sg2.y_rotation, -4.25);
    }

    #[test]
    fn test_serialize_omits_standalone_vmodel_groups() {
        let mut spy_groups = HashMap::new();
        spy_groups.insert(
            "inviswatch".to_string(),
            GroupSettings {
                x_position: 3.0,
                ..Default::default()
            },
        );
        spy_groups.insert("cloakanddagger".to_string(), GroupSettings::default());
        spy_groups.insert("deadringer".to_string(), GroupSettings::default());
        spy_groups.insert("disguisekit".to_string(), GroupSettings::default());
        let txt = serialize_horsie_settings("spy", &spy_groups, None);
        assert!(txt.contains("&::revolvers"));
        assert!(!txt.contains("&::inviswatch"));
        assert!(!txt.contains("&::cloakanddagger"));
        assert!(!txt.contains("&::deadringer"));
        assert!(!txt.contains("&::disguisekit"));
    }
}
