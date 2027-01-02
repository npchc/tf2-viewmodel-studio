use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompilerRulesRoot {
    pub version: u32,
    pub source: String,
    pub classes: Vec<ClassCompilerRules>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassCompilerRules {
    pub id: String,
    pub mdl_stem: String,
    pub groups: Vec<GroupCompilerRules>,
    pub weightlists: BTreeMap<String, Vec<(String, f32)>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupCompilerRules {
    pub tag: String,
    pub draw_seq: Option<String>,
    pub draw_smd: Option<String>,
    pub idle_seq: Option<String>,
    pub idle_smd: Option<String>,
    pub attack_seqs: Vec<String>,
    pub attack_smds: Vec<String>,
    pub secondary_attack_seqs: Vec<String>,
    pub secondary_attack_smds: Vec<String>,
    pub reload_seqs: Vec<String>,
    pub reload_smds: Vec<String>,
    pub other_seqs: Vec<String>,
    pub position_seqs: Vec<String>,
    pub backstab_attack_seq: Option<String>,
    pub backstab_attack_smd: Option<String>,
    pub backstab_stun_seq: Option<String>,
    pub backstab_stun_smd: Option<String>,
    pub backstab_detect_seq_up: Option<String>,
    pub backstab_detect_smd_up: Option<String>,
    pub backstab_detect_seq_down: Option<String>,
    pub backstab_detect_smd_down: Option<String>,
    pub backstab_detect_seq_idle: Option<String>,
    pub backstab_detect_smd_idle: Option<String>,
    pub poke_stab_smd: Option<String>,
    pub horizontal_stab_smd: Option<String>,
    pub diagonal_stab_smd: Option<String>,
}

static RULES: OnceLock<CompilerRulesRoot> = OnceLock::new();

pub fn load_compiler_rules() -> &'static CompilerRulesRoot {
    RULES.get_or_init(|| {
        const RAW: &str = include_str!("compiler_rules.json");
        serde_json::from_str(RAW).expect("valid embedded compiler_rules.json")
    })
}

pub fn class_rules(class_id: &str) -> Option<&'static ClassCompilerRules> {
    load_compiler_rules().classes.iter().find(|c| c.id == class_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::horsie::catalog::build_horsie_catalog;
    use std::collections::HashSet;

    #[test]
    fn test_compiler_rules_cover_catalog_and_demoman_stem() {
        let rules = load_compiler_rules();
        assert_eq!(rules.classes.len(), 9);
        let demo = class_rules("demoman").expect("demoman rules");
        assert_eq!(demo.mdl_stem, "c_demo_animations");

        let sniper = class_rules("sniper").expect("sniper rules");
        let right_arm = sniper
            .weightlists
            .get("remove_right_arm")
            .expect("sniper remove_right_arm weightlist");
        assert!(right_arm.iter().any(|(b, w)| b == "bip_upperArm_R" && *w > 0.0));
        assert!(!right_arm.iter().any(|(b, w)| b == "bip_upperArm_L" && *w > 0.0));

        let catalog = build_horsie_catalog();
        for cls in catalog {
            let cr = class_rules(&cls.id).unwrap_or_else(|| panic!("missing rules for {}", cls.id));
            let tags: HashSet<&str> = cr.groups.iter().map(|g| g.tag.as_str()).collect();
            for grp in &cls.groups {
                if !grp.standalone_v_models.is_empty() {
                    continue;
                }
                assert!(
                    tags.contains(grp.tag.as_str()),
                    "catalog tag {}::{} missing from compiler_rules.json",
                    cls.id,
                    grp.tag
                );
            }
        }
    }
}
