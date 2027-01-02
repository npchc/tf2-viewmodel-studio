use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupSequenceRoles {
    pub idle: String,
    pub draw: Option<String>,
    pub attack: Option<String>,
    pub secondary_attack: Option<String>,
    pub reload: Option<String>,
    pub backstab: Option<String>,
    pub backstab_ready: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupSequenceRoleOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_attack: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reload: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backstab: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backstab_ready: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponPreviewVariant {
    pub label: String,
    pub weapon_mdl: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles_override: Option<GroupSequenceRoleOverrides>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponGroupDef {
    pub tag: String,
    pub label: String,
    pub slot: String,
    pub weapon_mdl: Option<String>,
    pub default_sequence: String,
    pub roles: GroupSequenceRoles,
    pub variants: Vec<WeaponPreviewVariant>,
    pub extra_keys: Vec<String>,
    /// Standalone legacy `v_models/*.mdl` paths compiled directly by the Studio pipeline
    /// (empty for standard `c_<class>_animations.mdl` groups compatible with Horsie's .bat).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub standalone_v_models: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassCatalog {
    pub id: String,
    pub name: String,
    pub settings_filename: String,
    pub arms_mdl: String,
    pub groups: Vec<WeaponGroupDef>,
}

fn std_primary_keys(shells: bool, tracers: bool, secondary: bool) -> Vec<String> {
    let mut k = vec![
        "Keep_draw_visible(y/n)".into(),
        "Keep_attack_visible(y/n)".into(),
    ];
    if secondary {
        k.push("Keep_secondary_attack_visible(y/n)".into());
    }
    k.push("Keep_reload_visible(y/n)".into());
    k.push("Keep_idle_visible(y/n)".into());
    if tracers {
        k.push("Keep_tracers_visible(y/n)".into());
    }
    k.push("Static_draw(y/n)".into());
    k.push("Static_reload(y/n)".into());
    k.push("Static_attack(y/n)".into());
    if secondary {
        k.push("Static_secondary_attack(y/n)".into());
    }
    k.push("More_static_idle(y/n)".into());
    if shells {
        k.push("Remove_shells(y/n)".into());
    }
    k.push("Remove_left_arm(y/n)".into());
    k
}

fn std_melee_keys(secondary: bool) -> Vec<String> {
    let mut k = vec![
        "Keep_draw_visible(y/n)".into(),
        "Keep_attack_visible(y/n)".into(),
    ];
    if secondary {
        k.push("Keep_secondary_attack_visible(y/n)".into());
    }
    k.push("Keep_idle_visible(y/n)".into());
    k.push("Static_draw(y/n)".into());
    k.push("Static_attack(y/n)".into());
    if secondary {
        k.push("Static_secondary_attack(y/n)".into());
    }
    k.push("More_static_idle(y/n)".into());
    k.push("Remove_left_arm(y/n)".into());
    k
}

fn std_no_reload_keys(tracers: bool, shells: bool) -> Vec<String> {
    let mut k = vec![
        "Keep_draw_visible(y/n)".into(),
        "Keep_attack_visible(y/n)".into(),
        "Keep_idle_visible(y/n)".into(),
    ];
    if tracers {
        k.push("Keep_tracers_visible(y/n)".into());
    }
    k.push("Static_draw(y/n)".into());
    k.push("Static_attack(y/n)".into());
    k.push("More_static_idle(y/n)".into());
    if shells {
        k.push("Remove_shells(y/n)".into());
    }
    k.push("Remove_left_arm(y/n)".into());
    k
}

fn std_passive_keys() -> Vec<String> {
    vec![
        "Keep_draw_visible(y/n)".into(),
        "Keep_idle_visible(y/n)".into(),
        "Static_draw(y/n)".into(),
        "More_static_idle(y/n)".into(),
        "Remove_left_arm(y/n)".into(),
    ]
}

fn inspect_keys() -> Vec<String> {
    vec!["Remove_left_arm(y/n)".into()]
}

fn standalone_vmodel_keys() -> Vec<String> {
    vec![
        "Keep_draw_visible(y/n)".into(),
        "Keep_idle_visible(y/n)".into(),
        "Static_draw(y/n)".into(),
        "Static_idle(y/n)".into(),
    ]
}

fn spy_knife_keys() -> Vec<String> {
    vec![
        "Keep_draw_visible(y/n)".into(),
        "Keep_attack_visible(y/n)".into(),
        "Keep_idle_visible(y/n)".into(),
        "Keep_backstab_detection_visible(y/n)".into(),
        "Keep_backstab_visible(y/n)".into(),
        "Instant_backstab_detection(y/n)".into(),
        "Replace_backstab_with_normal_attack(y/n)".into(),
        "Choose_normal_attack(poke/horizontal_swipe/diagonal_swipe)".into(),
        "Static_draw(y/n)".into(),
        "Static_attack(y/n)".into(),
        "More_static_idle(y/n)".into(),
        "Static_backstab_detection(y/n)".into(),
        "Static_backstab(y/n)".into(),
        "Remove_left_arm(y/n)".into(),
    ]
}

fn roles(
    idle: &str,
    draw: Option<&str>,
    attack: Option<&str>,
    secondary_attack: Option<&str>,
    reload: Option<&str>,
) -> GroupSequenceRoles {
    GroupSequenceRoles {
        idle: idle.into(),
        draw: draw.map(Into::into),
        attack: attack.map(Into::into),
        secondary_attack: secondary_attack.map(Into::into),
        reload: reload.map(Into::into),
        backstab: None,
        backstab_ready: None,
    }
}

fn knife_roles(
    idle: &str,
    draw: &str,
    attack: &str,
    backstab: &str,
    backstab_ready: &str,
) -> GroupSequenceRoles {
    GroupSequenceRoles {
        idle: idle.into(),
        draw: Some(draw.into()),
        attack: Some(attack.into()),
        secondary_attack: None,
        reload: None,
        backstab: Some(backstab.into()),
        backstab_ready: Some(backstab_ready.into()),
    }
}

fn grp(
    tag: &str,
    label: &str,
    slot: &str,
    weapon_mdl: Option<&str>,
    seq_roles: GroupSequenceRoles,
    extra_keys: Vec<String>,
) -> WeaponGroupDef {
    let default_sequence = seq_roles.idle.clone();
    WeaponGroupDef {
        tag: tag.into(),
        label: label.into(),
        slot: slot.into(),
        weapon_mdl: weapon_mdl.map(|s| s.into()),
        default_sequence,
        roles: seq_roles,
        variants: Vec::new(),
        extra_keys,
        standalone_v_models: Vec::new(),
    }
}

fn standalone_grp(
    tag: &str,
    label: &str,
    weapon_mdl: &str,
    standalone_v_models: Vec<&str>,
    variants: Vec<WeaponPreviewVariant>,
) -> WeaponGroupDef {
    WeaponGroupDef {
        tag: tag.into(),
        label: label.into(),
        slot: "PDA".into(),
        weapon_mdl: Some(weapon_mdl.into()),
        default_sequence: "idle".into(),
        roles: roles("idle", Some("draw"), None, None, None),
        variants,
        extra_keys: standalone_vmodel_keys(),
        standalone_v_models: standalone_v_models.into_iter().map(Into::into).collect(),
    }
}

fn var(label: &str, weapon_mdl: &str) -> WeaponPreviewVariant {
    WeaponPreviewVariant {
        label: label.into(),
        weapon_mdl: weapon_mdl.into(),
        roles_override: None,
    }
}

fn var_reload(label: &str, weapon_mdl: &str, reload_seq: &str) -> WeaponPreviewVariant {
    WeaponPreviewVariant {
        label: label.into(),
        weapon_mdl: weapon_mdl.into(),
        roles_override: Some(GroupSequenceRoleOverrides {
            reload: Some(reload_seq.into()),
            ..Default::default()
        }),
    }
}

fn with_variants(mut group: WeaponGroupDef, variants: Vec<WeaponPreviewVariant>) -> WeaponGroupDef {
    group.variants = variants;
    group
}

fn all_class_melee_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Frying Pan", "models/weapons/c_models/c_frying_pan/c_frying_pan.mdl"),
        var("Ham Shank", "models/weapons/c_models/c_ham/c_ham.mdl"),
        var("Conscientious Objector", "models/weapons/c_models/c_picket/c_picket.mdl"),
        var("Necro Smasher", "models/weapons/c_models/c_carnival_mallet/c_carnival_mallet.mdl"),
        var("Saxxy", "models/weapons/c_models/c_saxxy/c_saxxy.mdl"),
        var("Prinny Machete", "models/workshop_partner/weapons/c_models/c_prinny_knife/c_prinny_knife.mdl"),
    ]
}

fn scout_scattergun_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Scattergun", "models/weapons/c_models/c_scattergun.mdl"),
        var("Baby Face's Blaster", "models/workshop/weapons/c_models/c_pep_scattergun/c_pep_scattergun.mdl"),
        var("Back Scatter", "models/workshop/weapons/c_models/c_scatterdrum/c_scatterdrum.mdl"),
    ]
}

fn scout_doublebarrel_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Force-A-Nature", "models/weapons/c_models/c_double_barrel.mdl"),
        var("Soda Popper", "models/weapons/c_models/c_soda_popper/c_soda_popper.mdl"),
    ]
}

fn scout_pistol_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Pistol", "models/weapons/c_models/c_pistol/c_pistol.mdl"),
        var("Winger", "models/workshop/weapons/c_models/c_winger_pistol/c_winger_pistol.mdl"),
        var("Pretty Boy's Pocket Pistol", "models/weapons/c_models/c_pep_pistol/c_pep_pistol.mdl"),
        var("C.A.P.P.E.R", "models/workshop/weapons/c_models/c_invasion_pistol/c_invasion_pistol.mdl"),
        var("Lugermorph", "models/weapons/c_models/c_ttg_max_gun/c_ttg_max_gun.mdl"),
    ]
}

fn scout_melee_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Bat", "models/weapons/c_models/c_bat.mdl"),
        var("Holy Mackerel", "models/workshop/weapons/c_models/c_holymackerel/c_holymackerel.mdl"),
        var("Boston Basher", "models/weapons/c_models/c_boston_basher/c_boston_basher.mdl"),
        var("Candy Cane", "models/weapons/c_models/c_candy_cane/c_candy_cane.mdl"),
        var("Atomizer", "models/weapons/c_models/c_bonk_bat/c_bonk_bat.mdl"),
        var("Sun-on-a-Stick", "models/workshop/weapons/c_models/c_rift_fire_mace/c_rift_fire_mace.mdl"),
        var("Three-Rune Blade", "models/weapons/c_models/c_scout_sword/c_scout_sword.mdl"),
        var("Fan O'War", "models/weapons/c_models/c_shogun_warfan/c_shogun_warfan.mdl"),
        var("Unarmed Combat", "models/weapons/c_models/c_unarmed_combat/c_unarmed_combat.mdl"),
        var("Batsaber", "models/workshop/weapons/c_models/c_invasion_bat/c_invasion_bat.mdl"),
    ]
}

fn soldier_rl_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Rocket Launcher", "models/weapons/c_models/c_rocketlauncher/c_rocketlauncher.mdl"),
        var("Black Box", "models/weapons/c_models/c_blackbox/c_blackbox.mdl"),
        var("Direct Hit", "models/weapons/c_models/c_directhit/c_directhit.mdl"),
        var("Liberty Launcher", "models/weapons/c_models/c_liberty_launcher/c_liberty_launcher.mdl"),
        var("Beggar's Bazooka", "models/weapons/c_models/c_dumpster_device/c_dumpster_device.mdl"),
        var("Air Strike", "models/workshop/weapons/c_models/c_atom_launcher/c_atom_launcher.mdl"),
        var_reload("Cow Mangler 5000", "models/weapons/c_models/c_drg_cowmangler/c_drg_cowmangler.mdl", "mangler_reload_start"),
        var("Rocket Jumper", "models/weapons/c_models/c_rocketjumper/c_rocketjumper.mdl"),
    ]
}

fn shared_shotgun_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Shotgun", "models/weapons/c_models/c_shotgun/c_shotgun.mdl"),
        var("Reserve Shooter", "models/weapons/c_models/c_reserve_shooter/c_reserve_shooter.mdl"),
        var("Panic Attack", "models/workshop/weapons/c_models/c_trenchgun/c_trenchgun.mdl"),
    ]
}

fn soldier_melee_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Shovel", "models/weapons/c_models/c_shovel/c_shovel.mdl"),
        var("Escape Plan", "models/weapons/c_models/c_pickaxe/c_pickaxe.mdl"),
        var("Equalizer", "models/weapons/c_models/c_pickaxe/c_pickaxe_s2.mdl"),
        var("Market Gardener", "models/weapons/c_models/c_market_gardener/c_market_gardener.mdl"),
        var("Disciplinary Action", "models/weapons/c_models/c_riding_crop/c_riding_crop.mdl"),
        var("Half-Zatoichi", "models/weapons/c_models/c_shogun_katana/c_shogun_katana_soldier.mdl"),
        var("Pain Train", "models/weapons/c_models/c_paintrain/c_paintrain.mdl"),
    ]
}

fn pyro_flamethrower_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Flame Thrower", "models/weapons/c_models/c_flamethrower/c_flamethrower.mdl"),
        var("Backburner", "models/weapons/c_models/c_flamethrower/c_backburner.mdl"),
        var("Degreaser", "models/weapons/c_models/c_degreaser/c_degreaser.mdl"),
        var("Phlogistinator", "models/weapons/c_models/c_drg_phlogistinator/c_drg_phlogistinator.mdl"),
        var("Rainblower", "models/weapons/c_models/c_rainblower/c_rainblower.mdl"),
        var("Dragon's Fury", "models/weapons/c_models/c_flameball/c_flameball.mdl"),
    ]
}

fn pyro_flaregun_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Flare Gun", "models/weapons/c_models/c_flaregun_pyro/c_flaregun_pyro.mdl"),
        var("Detonator", "models/weapons/c_models/c_detonator/c_detonator.mdl"),
        var("Scorch Shot", "models/weapons/c_models/c_scorch_shot/c_scorch_shot.mdl"),
    ]
}

fn pyro_melee_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Fire Axe", "models/weapons/c_models/c_fireaxe_pyro/c_fireaxe_pyro.mdl"),
        var("Axtinguisher", "models/weapons/c_models/c_axtinguisher/c_axtinguisher_pyro.mdl"),
        var("Homewrecker", "models/weapons/c_models/c_sledgehammer/c_sledgehammer.mdl"),
        var("Powerjack", "models/weapons/c_models/c_powerjack/c_powerjack.mdl"),
        var("Back Scratcher", "models/weapons/c_models/c_back_scratcher/c_back_scratcher.mdl"),
        var("Sharpened Volcano Fragment", "models/weapons/c_models/c_rift_fire_axe/c_rift_fire_axe.mdl"),
        var("Third Degree", "models/weapons/c_models/c_drg_thirddegree/c_drg_thirddegree.mdl"),
        var("Neon Annihilator", "models/weapons/c_models/c_sd_neonsign/c_sd_neonsign.mdl"),
        var("Postal Pummeler", "models/weapons/c_models/c_mailbox/c_mailbox.mdl"),
        var("Lollichop", "models/weapons/c_models/c_lollichop/c_lollichop.mdl"),
        var("Maul", "models/weapons/c_models/c_rfa_hammer/c_rfa_hammer.mdl"),
    ]
}

fn demo_gl_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Grenade Launcher", "models/weapons/c_models/c_grenadelauncher/c_grenadelauncher.mdl"),
        var_reload("Loch-n-Load", "models/weapons/c_models/c_lochnload/c_lochnload.mdl", "loch_reload_start"),
        var("Iron Bomber", "models/workshop/weapons/c_models/c_quadball/c_quadball.mdl"),
        var("Loose Cannon", "models/weapons/c_models/c_demo_cannon/c_demo_cannon.mdl"),
    ]
}

fn demo_sb_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Stickybomb Launcher", "models/weapons/c_models/c_stickybomb_launcher/c_stickybomb_launcher.mdl"),
        var("Scottish Resistance", "models/weapons/c_models/c_scottish_resistance/c_scottish_resistance.mdl"),
        var("Sticky Jumper", "models/weapons/c_models/c_sticky_jumper/c_sticky_jumper.mdl"),
        var("Quickiebomb Launcher", "models/workshop/weapons/c_models/c_kingmaker_sticky/c_kingmaker_sticky.mdl"),
    ]
}

fn demo_melee_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Bottle", "models/weapons/c_models/c_bottle/c_bottle.mdl"),
        var("Scottish Handshake", "models/weapons/c_models/c_scotland_shard/c_scotland_shard.mdl"),
        var("Pain Train", "models/weapons/c_models/c_paintrain/c_paintrain.mdl"),
        var("Ullapool Caber", "models/weapons/c_models/c_caber/c_caber.mdl"),
    ]
}

fn demo_sword_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Eyelander", "models/weapons/c_models/c_claymore/c_claymore.mdl"),
        var("Scotsman's Skullcutter", "models/weapons/c_models/c_battleaxe/c_battleaxe.mdl"),
        var("Claidheamh Mor", "models/weapons/c_models/c_claidheamohmor/c_claidheamohmor.mdl"),
        var("Persian Persuader", "models/weapons/c_models/c_demo_sultan_sword/c_demo_sultan_sword.mdl"),
        var("Half-Zatoichi", "models/weapons/c_models/c_shogun_katana/c_shogun_katana.mdl"),
        var("Horseless Headless Horsemann's Headtaker", "models/weapons/c_models/c_headtaker/c_headtaker.mdl"),
        var("Nessie's Nine Iron", "models/weapons/c_models/c_golfclub/c_golfclub.mdl"),
    ]
}

fn heavy_minigun_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Minigun", "models/weapons/c_models/c_minigun/c_minigun.mdl"),
        var("Natascha", "models/weapons/c_models/c_minigun/c_minigun_natascha.mdl"),
        var("Brass Beast", "models/weapons/c_models/c_gatling_gun/c_gatling_gun.mdl"),
        var("Tomislav", "models/weapons/c_models/c_tomislav/c_tomislav.mdl"),
        var("Huo-Long Heater", "models/weapons/c_models/c_canton/c_canton.mdl"),
        var("Iron Curtain", "models/weapons/c_models/c_iron_curtain/c_iron_curtain.mdl"),
    ]
}

fn heavy_shotgun_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Shotgun", "models/weapons/c_models/c_shotgun/c_shotgun.mdl"),
        var("Family Business", "models/weapons/c_models/c_russian_riot/c_russian_riot.mdl"),
        var("Panic Attack", "models/workshop/weapons/c_models/c_trenchgun/c_trenchgun.mdl"),
    ]
}

fn heavy_food_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Sandvich", "models/weapons/c_models/c_sandwich/c_sandwich.mdl"),
        var("Dalokohs Bar", "models/weapons/c_models/c_chocolate/c_chocolate.mdl"),
        var("Buffalo Steak Sandvich", "models/weapons/c_models/c_buffalo_steak/c_buffalo_steak.mdl"),
        var("Second Banana", "models/weapons/c_models/c_banana/c_banana.mdl"),
        var("Robo-Sandvich", "models/weapons/c_models/c_sandwich/c_robo_sandwich.mdl"),
        var("Fishcake", "models/weapons/c_models/c_fishcake/c_fishcake.mdl"),
    ]
}

fn heavy_glove_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Boxing Gloves (KGB/GRU)", "models/weapons/c_models/c_boxing_gloves/c_boxing_gloves.mdl"),
        var("Fists of Steel", "models/weapons/c_models/c_fists_of_steel/c_fists_of_steel.mdl"),
        var("Warrior's Spirit", "models/weapons/c_models/c_bear_claw/c_bear_claw.mdl"),
        var("Eviction Notice", "models/weapons/c_models/c_eviction_notice/c_eviction_notice.mdl"),
        var("Holiday Punch", "models/weapons/c_models/c_xms_gloves/c_xms_gloves.mdl"),
    ]
}

fn engineer_shotgun_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Shotgun", "models/weapons/c_models/c_shotgun/c_shotgun.mdl"),
        var("Frontier Justice", "models/weapons/c_models/c_frontierjustice/c_frontierjustice.mdl"),
        var("Widowmaker", "models/weapons/c_models/c_dex_shotgun/c_dex_shotgun.mdl"),
        var("Rescue Ranger", "models/weapons/c_models/c_tele_shotgun/c_tele_shotgun.mdl"),
        var("Panic Attack", "models/workshop/weapons/c_models/c_trenchgun/c_trenchgun.mdl"),
    ]
}

fn engineer_pistol_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Pistol", "models/weapons/c_models/c_pistol/c_pistol.mdl"),
        var("Short Circuit", "models/weapons/c_models/c_dex_arm/c_dex_arm.mdl"),
        var("C.A.P.P.E.R", "models/workshop/weapons/c_models/c_invasion_pistol/c_invasion_pistol.mdl"),
        var("Lugermorph", "models/weapons/c_models/c_ttg_max_gun/c_ttg_max_gun.mdl"),
    ]
}

fn engineer_wrench_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Wrench", "models/weapons/c_models/c_wrench/c_wrench.mdl"),
        var("Jag", "models/weapons/c_models/c_jag/c_jag.mdl"),
        var("Eureka Effect", "models/weapons/c_models/c_drg_wrenchmotron/c_drg_wrenchmotron.mdl"),
    ]
}

fn medic_primary_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Syringe Gun", "models/weapons/c_models/c_syringegun/c_syringegun.mdl"),
        var("Blutsauger", "models/weapons/c_models/c_leechgun/c_leechgun.mdl"),
        var("Overdose", "models/weapons/c_models/c_proto_syringegun/c_proto_syringegun.mdl"),
        var("Crusader's Crossbow", "models/weapons/c_models/c_crusaders_crossbow/c_crusaders_crossbow.mdl"),
    ]
}

fn medic_medigun_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Medi Gun", "models/weapons/c_models/c_medigun/c_medigun.mdl"),
        var("Quick-Fix", "models/weapons/c_models/c_proto_medigun/c_proto_medigun.mdl"),
        var("Vaccinator", "models/weapons/c_models/c_medigun_defense/c_medigun_defense.mdl"),
    ]
}

fn medic_melee_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Bonesaw", "models/weapons/c_models/c_bonesaw/c_bonesaw.mdl"),
        var("Ubersaw", "models/weapons/c_models/c_ubersaw/c_ubersaw.mdl"),
        var("Vita-Saw", "models/weapons/c_models/c_uberneedle/c_uberneedle.mdl"),
        var("Amputator", "models/weapons/c_models/c_amputator/c_amputator.mdl"),
    ]
}

fn sniper_rifle_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Sniper Rifle", "models/weapons/c_models/c_sniperrifle/c_sniperrifle.mdl"),
        var("Sydney Sleeper", "models/workshop/weapons/c_models/c_sydney_sleeper/c_sydney_sleeper.mdl"),
        var("Bazaar Bargain", "models/weapons/c_models/c_bazaar_sniper/c_bazaar_sniper.mdl"),
        var("Machina", "models/weapons/c_models/c_dex_sniperrifle/c_dex_sniperrifle.mdl"),
        var("Hitman's Heatmaker", "models/weapons/c_models/c_pro_rifle/c_pro_rifle.mdl"),
        var("Classic", "models/weapons/c_models/c_tfc_sniperrifle/c_tfc_sniperrifle.mdl"),
        var("AWPer Hand", "models/weapons/c_models/c_csgo_awp/c_csgo_awp.mdl"),
        var("Shooting Star", "models/workshop/weapons/c_models/c_invasion_sniperrifle/c_invasion_sniperrifle.mdl"),
    ]
}

fn sniper_smg_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("SMG", "models/weapons/c_models/c_smg/c_smg.mdl"),
        var("Cleaner's Carbine", "models/weapons/c_models/c_pro_smg/c_pro_smg.mdl"),
    ]
}

fn sniper_melee_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Kukri", "models/weapons/c_models/c_machete/c_machete.mdl"),
        var("Tribalman's Shiv", "models/workshop/weapons/c_models/c_wood_machete/c_wood_machete.mdl"),
        var("Bushwacka", "models/weapons/c_models/c_croc_knife/c_croc_knife.mdl"),
        var("Shahanshah", "models/weapons/c_models/c_scimitar/c_scimitar.mdl"),
    ]
}

fn spy_revolver_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Revolver", "models/weapons/c_models/c_revolver/c_revolver.mdl"),
        var("Ambassador", "models/weapons/c_models/c_ambassador/c_ambassador.mdl"),
        var("L'Etranger", "models/weapons/c_models/c_letranger/c_letranger.mdl"),
        var("Enforcer", "models/weapons/c_models/c_snub_nose/c_snub_nose.mdl"),
        var("Diamondback", "models/weapons/c_models/c_dex_revolver/c_dex_revolver.mdl"),
        var("Big Kill", "models/weapons/c_models/c_ttg_sam_gun/c_ttg_sam_gun.mdl"),
    ]
}

fn spy_butterfly_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Knife", "models/weapons/c_models/c_knife/c_knife.mdl"),
        var("Spy-cicle", "models/workshop/weapons/c_models/c_xms_cold_shoulder/c_xms_cold_shoulder.mdl"),
        var("Black Rose", "models/weapons/c_models/c_ava_roseknife/c_ava_roseknife.mdl"),
    ]
}

fn spy_alt_knife_variants() -> Vec<WeaponPreviewVariant> {
    vec![
        var("Conniver's Kunai", "models/weapons/c_models/c_shogun_kunai/c_shogun_kunai.mdl"),
        var("Your Eternal Reward", "models/weapons/c_models/c_eternal_reward/c_eternal_reward.mdl"),
        var("Big Earner", "models/weapons/c_models/c_switchblade/c_switchblade.mdl"),
        var("Wanga Prick", "models/workshop/weapons/c_models/c_voodoo_pin/c_voodoo_pin.mdl"),
    ]
}

pub fn build_horsie_catalog() -> Vec<ClassCatalog> {
    vec![
        ClassCatalog {
            id: "scout".into(),
            name: "Scout".into(),
            settings_filename: "settings_scout.txt".into(),
            arms_mdl: "models/weapons/c_models/c_scout_arms.mdl".into(),
            groups: vec![
                with_variants(grp("scatterguns", "Scatterguns", "Primary", Some("models/weapons/c_models/c_scattergun.mdl"), roles("sg_idle", Some("sg_draw"), Some("sg_fire"), None, Some("sg_reload_start")), std_primary_keys(true, true, false)), scout_scattergun_variants()),
                with_variants(grp("doublebarrels", "Double Barrels (Soda Popper & FaN)", "Primary", Some("models/weapons/c_models/c_double_barrel.mdl"), roles("db_idle", Some("db_draw"), Some("db_fire"), None, Some("db_reload")), std_primary_keys(false, true, false)), scout_doublebarrel_variants()),
                grp("shortstop", "Shortstop", "Primary", Some("models/weapons/c_models/c_shortstop/c_shortstop.mdl"), roles("ss_idle", Some("ss_draw"), Some("ss_fire"), Some("ss_alt_fire"), Some("ss_reload")), std_primary_keys(false, true, true)),
                with_variants(grp("pistols", "Pistols", "Secondary", Some("models/weapons/c_models/c_pistol/c_pistol.mdl"), roles("p_idle", Some("p_draw"), Some("p_fire"), None, Some("p_reload")), std_primary_keys(true, true, false)), scout_pistol_variants()),
                grp("cleaver", "Flying Guillotine (Cleaver)", "Secondary", Some("models/workshop_partner/weapons/c_models/c_sd_cleaver/c_sd_cleaver.mdl"), roles("cleave_idle", Some("cleave_draw"), Some("cleave_throw"), None, None), std_melee_keys(false)),
                with_variants(grp("drinks", "Drinks and Mad Milk", "Secondary", Some("models/weapons/c_models/c_energy_drink/c_energy_drink.mdl"), roles("ed_idle", Some("ed_draw"), Some("ed_throw"), None, None), std_melee_keys(false)), vec![
                    var("Bonk! Atomic Punch", "models/weapons/c_models/c_energy_drink/c_energy_drink.mdl"),
                    var("Mad Milk", "models/weapons/c_models/c_madmilk/c_madmilk.mdl"),
                ]),
                grp("breadjar", "Mutated Milk", "Secondary", Some("models/weapons/c_models/c_breadmonster/c_breadmonster.mdl"), roles("bm_idle", Some("bm_draw"), Some("bm_fire"), None, None), std_melee_keys(false)),
                with_variants(grp("melee", "Melee Weapons (Bat)", "Melee", Some("models/weapons/c_models/c_bat.mdl"), roles("b_idle", Some("b_draw"), Some("b_swing_a"), None, None), std_melee_keys(false)), scout_melee_variants()),
                with_variants(grp("sandman", "Sandman & Wrap Assassin", "Melee", Some("models/weapons/c_models/c_wooden_bat/c_wooden_bat.mdl"), roles("wb_idle", Some("wb_draw"), Some("wb_swing_a"), Some("wb_fire"), None), std_melee_keys(true)), vec![
                    var("Sandman", "models/weapons/c_models/c_wooden_bat/c_wooden_bat.mdl"),
                    var("Wrap Assassin", "models/weapons/c_models/c_xms_giftwrap/c_xms_giftwrap.mdl"),
                ]),
                with_variants(grp("allclassmelee", "All-Class Melee", "Melee", Some("models/weapons/c_models/c_frying_pan/c_frying_pan.mdl"), roles("melee_allclass_idle", Some("melee_allclass_draw"), Some("melee_allclass_swing"), None, None), std_melee_keys(false)), all_class_melee_variants()),
                with_variants(grp("primaryinspect", "Scatterguns Inspect", "Inspect", Some("models/weapons/c_models/c_scattergun.mdl"), roles("primary_inspect_idle", Some("primary_inspect_start"), Some("primary_inspect_end"), None, None), inspect_keys()), scout_scattergun_variants()),
                with_variants(grp("secondaryinspect", "Pistol Inspect", "Inspect", Some("models/weapons/c_models/c_pistol/c_pistol.mdl"), roles("secondary_inspect_idle", Some("secondary_inspect_start"), Some("secondary_inspect_end"), None, None), inspect_keys()), scout_pistol_variants()),
                with_variants(grp("meleeinspect", "Melee Inspect", "Inspect", Some("models/weapons/c_models/c_bat.mdl"), roles("melee_inspect_idle", Some("melee_inspect_start"), Some("melee_inspect_end"), None, None), inspect_keys()), scout_melee_variants()),
            ],
        },
        ClassCatalog {
            id: "soldier".into(),
            name: "Soldier".into(),
            settings_filename: "settings_soldier.txt".into(),
            arms_mdl: "models/weapons/c_models/c_soldier_arms.mdl".into(),
            groups: vec![
                with_variants(grp("rocketlaunchers", "Rocket Launchers", "Primary", Some("models/weapons/c_models/c_rocketlauncher/c_rocketlauncher.mdl"), roles("dh_idle", Some("dh_draw"), Some("dh_fire"), Some("mangler_fire_super"), Some("dh_reload_start")), std_primary_keys(false, false, true)), soldier_rl_variants()),
                grp("original", "The Original", "Primary", Some("models/weapons/c_models/c_bet_rocketlauncher/c_bet_rocketlauncher.mdl"), roles("bet_idle", Some("bet_draw"), Some("bet_fire"), None, Some("bet_reload_start")), {
                    let mut k = std_primary_keys(false, false, false);
                    k.push("Replace_reload_sound_with_stock(y/n)".into());
                    k
                }),
                with_variants(grp("shotguns", "Shotguns", "Secondary", Some("models/weapons/c_models/c_shotgun/c_shotgun.mdl"), roles("idle", Some("draw"), Some("fire"), None, Some("reload_start")), std_primary_keys(true, true, false)), shared_shotgun_variants()),
                grp("bison", "Righteous Bison", "Secondary", Some("models/weapons/c_models/c_drg_righteousbison/c_drg_righteousbison.mdl"), roles("bison_idle", Some("bison_draw"), Some("bison_fire"), None, Some("bison_reload_start")), std_primary_keys(false, false, false)),
                with_variants(grp("buffbannerbb", "Buff Banner & Battalion's Backup", "Secondary", Some("models/weapons/c_models/c_bugle/c_bugle.mdl"), roles("bb_idle", Some("bb_draw"), Some("bb_fire_red"), None, None), std_melee_keys(false)), vec![
                    var("Buff Banner", "models/weapons/c_models/c_bugle/c_bugle.mdl"),
                    var("Battalion's Backup", "models/weapons/c_models/c_battalion_bugle/c_battalion_bugle.mdl"),
                ]),
                grp("concheror", "Concheror", "Secondary", Some("models/weapons/c_models/c_shogun_warhorn/c_shogun_warhorn.mdl"), roles("wh_idle", Some("wh_draw"), Some("wh_fire_red"), None, None), std_melee_keys(false)),
                with_variants(grp("melee", "Melee (Shovel)", "Melee", Some("models/weapons/c_models/c_shovel/c_shovel.mdl"), roles("s_idle", Some("s_draw"), Some("s_swing_a"), None, None), std_melee_keys(false)), soldier_melee_variants()),
                with_variants(grp("allclassmelee", "All-Class Melee", "Melee", Some("models/weapons/c_models/c_frying_pan/c_frying_pan.mdl"), roles("melee_allclass_idle", Some("melee_allclass_draw"), Some("melee_allclass_swing"), None, None), std_melee_keys(false)), all_class_melee_variants()),
                with_variants(grp("primaryinspect", "Rocket Launchers Inspect", "Inspect", Some("models/weapons/c_models/c_rocketlauncher/c_rocketlauncher.mdl"), roles("primary_inspect_idle", Some("primary_inspect_start"), Some("primary_inspect_end"), None, None), inspect_keys()), soldier_rl_variants()),
                with_variants(grp("secondaryinspect", "Shotgun Inspect", "Inspect", Some("models/weapons/c_models/c_shotgun/c_shotgun.mdl"), roles("secondary_inspect_idle", Some("secondary_inspect_start"), Some("secondary_inspect_end"), None, None), inspect_keys()), shared_shotgun_variants()),
                with_variants(grp("meleeinspect", "Melee Inspect", "Inspect", Some("models/weapons/c_models/c_shovel/c_shovel.mdl"), roles("melee_inspect_idle", Some("melee_inspect_start"), Some("melee_inspect_end"), None, None), inspect_keys()), soldier_melee_variants()),
            ],
        },
        ClassCatalog {
            id: "pyro".into(),
            name: "Pyro".into(),
            settings_filename: "settings_pyro.txt".into(),
            arms_mdl: "models/weapons/c_models/c_pyro_arms.mdl".into(),
            groups: vec![
                with_variants(grp("flamethrowers", "Flame Throwers", "Primary", Some("models/weapons/c_models/c_flamethrower/c_flamethrower.mdl"), roles("ft_idle", Some("ft_draw"), Some("ft_fire"), Some("ft_alt_fire"), None), vec![
                    "Keep_draw_visible(y/n)".into(),
                    "Keep_attack_visible(y/n)".into(),
                    "Keep_secondary_attack_visible(y/n)".into(),
                    "Keep_idle_visible(y/n)".into(),
                    "Keep_flames_visible(y/n)".into(),
                    "Static_draw(y/n)".into(),
                    "Static_attack(y/n)".into(),
                    "Static_secondary_attack(y/n)".into(),
                    "More_static_idle(y/n)".into(),
                    "Remove_left_arm(y/n)".into(),
                ]), pyro_flamethrower_variants()),
                with_variants(grp("shotguns", "Shotguns", "Secondary", Some("models/weapons/c_models/c_shotgun/c_shotgun.mdl"), roles("idle", Some("draw"), Some("fire"), None, Some("reload_start")), std_primary_keys(true, true, false)), shared_shotgun_variants()),
                with_variants(grp("flareguns", "Flare Guns", "Secondary", Some("models/weapons/c_models/c_flaregun_pyro/c_flaregun_pyro.mdl"), roles("fg_idle", Some("fg_draw"), Some("fg_fire"), None, None), std_melee_keys(false)), pyro_flaregun_variants()),
                grp("manmelter", "Manmelter", "Secondary", Some("models/weapons/c_models/c_drg_manmelter/c_drg_manmelter.mdl"), roles("mm_idle", Some("mm_draw"), Some("mm_fire"), None, None), std_melee_keys(false)),
                grp("thermalthruster", "Thermal Thruster", "Secondary", Some("models/weapons/c_models/c_rocketpack/c_rocketpack.mdl"), roles("rocketpack_idle", Some("rocketpack_draw"), Some("rocketpack_idle2"), None, None), std_melee_keys(false)),
                grp("gaspasser", "Gas Passer", "Secondary", Some("models/weapons/c_models/c_gascan/c_gascan.mdl"), roles("gascan_idle", Some("gascan_draw"), Some("gascan_fire"), None, None), std_melee_keys(false)),
                with_variants(grp("fireaxe", "Melee (Fire Axe)", "Melee", Some("models/weapons/c_models/c_fireaxe_pyro/c_fireaxe_pyro.mdl"), roles("fa_idle", Some("fa_draw"), Some("fa_swing_a"), None, None), std_melee_keys(false)), pyro_melee_variants()),
                grp("hothand", "Hot Hand", "Melee", Some("models/weapons/c_models/c_slapping_glove/c_slapping_glove.mdl"), roles("slap_idle", Some("slap_draw"), Some("slap"), None, None), std_melee_keys(false)),
                with_variants(grp("meleeallclass", "All-Class Melee", "Melee", Some("models/weapons/c_models/c_frying_pan/c_frying_pan.mdl"), roles("melee_allclass_idle", Some("melee_allclass_draw"), Some("melee_allclass_swing"), None, None), std_melee_keys(false)), all_class_melee_variants()),
                with_variants(grp("flamethrowersinspect", "Flame Throwers Inspect", "Inspect", Some("models/weapons/c_models/c_flamethrower/c_flamethrower.mdl"), roles("primary_inspect_idle", Some("primary_inspect_start"), Some("primary_inspect_end"), None, None), inspect_keys()), pyro_flamethrower_variants()),
                with_variants(grp("flaregunsinspect", "Flare Guns Inspect", "Inspect", Some("models/weapons/c_models/c_flaregun_pyro/c_flaregun_pyro.mdl"), roles("item1_inspect_idle", Some("item1_inspect_start"), Some("item1_inspect_end"), None, None), inspect_keys()), pyro_flaregun_variants()),
                with_variants(grp("meleeinspect", "Melee Inspect", "Inspect", Some("models/weapons/c_models/c_fireaxe_pyro/c_fireaxe_pyro.mdl"), roles("melee_inspect_idle", Some("melee_inspect_start"), Some("melee_inspect_end"), None, None), inspect_keys()), pyro_melee_variants()),
            ],
        },
        ClassCatalog {
            id: "demoman".into(),
            name: "Demoman".into(),
            settings_filename: "settings_demoman.txt".into(),
            arms_mdl: "models/weapons/c_models/c_demo_arms.mdl".into(),
            groups: vec![
                with_variants(grp("grenadelaunchers", "Grenade Launchers", "Primary", Some("models/weapons/c_models/c_grenadelauncher/c_grenadelauncher.mdl"), roles("g_idle", Some("g_draw"), Some("g_fire"), None, Some("g_reload_start")), std_primary_keys(false, false, false)), demo_gl_variants()),
                with_variants(grp("stickybomblaunchers", "Stickybomb Launchers", "Secondary", Some("models/weapons/c_models/c_stickybomb_launcher/c_stickybomb_launcher.mdl"), roles("sb_idle", Some("sb_draw"), Some("sb_fire"), None, Some("sb_reload_start")), std_primary_keys(false, false, false)), demo_sb_variants()),
                with_variants(grp("melee", "Melee (Bottle)", "Melee", Some("models/weapons/c_models/c_bottle/c_bottle.mdl"), roles("b_idle", Some("b_draw"), Some("b_swing_a"), None, None), std_melee_keys(false)), demo_melee_variants()),
                with_variants(grp("swords", "Swords (Eyelander)", "Melee", Some("models/weapons/c_models/c_claymore/c_claymore.mdl"), roles("cm_idle", Some("cm_draw"), Some("cm_swing_a"), None, None), std_melee_keys(false)), demo_sword_variants()),
                with_variants(grp("allclassmelee", "All-Class Melee", "Melee", Some("models/weapons/c_models/c_frying_pan/c_frying_pan.mdl"), roles("melee_allclass_idle", Some("melee_allclass_draw"), Some("melee_allclass_swing_a"), None, None), std_melee_keys(false)), all_class_melee_variants()),
                with_variants(grp("glaunchersinspects", "Grenade Launcher Inspect", "Inspect", Some("models/weapons/c_models/c_grenadelauncher/c_grenadelauncher.mdl"), roles("primary_inspect_idle", Some("primary_inspect_start"), Some("primary_inspect_end"), None, None), inspect_keys()), demo_gl_variants()),
                with_variants(grp("sblaunchersinspects", "Stickybomb Launcher Inspect", "Inspect", Some("models/weapons/c_models/c_stickybomb_launcher/c_stickybomb_launcher.mdl"), roles("secondary_inspect_idle", Some("secondary_inspect_start"), Some("secondary_inspect_end"), None, None), inspect_keys()), demo_sb_variants()),
                with_variants(grp("meleeinspect", "Melee Inspect", "Inspect", Some("models/weapons/c_models/c_bottle/c_bottle.mdl"), roles("melee_inspect_idle", Some("melee_inspect_start"), Some("melee_inspect_end"), None, None), inspect_keys()), demo_melee_variants()),
            ],
        },
        ClassCatalog {
            id: "heavy".into(),
            name: "Heavy".into(),
            settings_filename: "settings_heavy.txt".into(),
            arms_mdl: "models/weapons/c_models/c_heavy_arms.mdl".into(),
            groups: vec![
                with_variants(grp("miniguns", "Miniguns", "Primary", Some("models/weapons/c_models/c_minigun/c_minigun.mdl"), roles("m_idle", Some("m_draw"), Some("m_fire"), None, None), std_no_reload_keys(true, false)), heavy_minigun_variants()),
                with_variants(grp("shotguns", "Shotguns", "Secondary", Some("models/weapons/c_models/c_shotgun/c_shotgun.mdl"), roles("idle", Some("draw"), Some("fire"), None, Some("reload_start")), std_primary_keys(true, true, false)), heavy_shotgun_variants()),
                with_variants(grp("sandwich", "Sandvich & Food", "Secondary", Some("models/weapons/c_models/c_sandwich/c_sandwich.mdl"), roles("sw_idle", Some("sw_draw"), None, None, None), std_passive_keys()), heavy_food_variants()),
                grp("melee", "Fists", "Melee", None, roles("f_idle", Some("f_draw"), Some("f_swing_left"), None, None), std_melee_keys(false)),
                with_variants(grp("boxinggloves", "Boxing Gloves (KGB/GRU)", "Melee", Some("models/weapons/c_models/c_boxing_gloves/c_boxing_gloves.mdl"), roles("bg_idle", Some("bg_draw"), Some("bg_swing_left"), None, None), std_melee_keys(false)), heavy_glove_variants()),
                grp("breadbite", "Bread Bite", "Melee", Some("models/weapons/c_models/c_breadmonster_gloves/c_breadmonster_gloves.mdl"), roles("breadglove_idle_A", Some("breadglove_draw_A"), Some("breadglove_swing_left"), None, None), std_melee_keys(false)),
                with_variants(grp("allclassmelee", "All-Class Melee", "Melee", Some("models/weapons/c_models/c_frying_pan/c_frying_pan.mdl"), roles("melee_allclass_idle", Some("melee_allclass_draw"), Some("melee_allclass_swing"), None, None), std_melee_keys(false)), all_class_melee_variants()),
                with_variants(grp("minigunsinspects", "Miniguns Inspect", "Inspect", Some("models/weapons/c_models/c_minigun/c_minigun.mdl"), roles("primary_inspect_idle", Some("primary_inspect_start"), Some("primary_inspect_end"), None, None), inspect_keys()), heavy_minigun_variants()),
                with_variants(grp("shotgunsinspects", "Shotguns Inspect", "Inspect", Some("models/weapons/c_models/c_shotgun/c_shotgun.mdl"), roles("secondary_inspect_idle", Some("secondary_inspect_start"), Some("secondary_inspect_end"), None, None), inspect_keys()), heavy_shotgun_variants()),
            ],
        },
        ClassCatalog {
            id: "engineer".into(),
            name: "Engineer".into(),
            settings_filename: "settings_engineer.txt".into(),
            arms_mdl: "models/weapons/c_models/c_engineer_arms.mdl".into(),
            groups: vec![
                with_variants(grp("shotguns", "Shotguns", "Primary", Some("models/weapons/c_models/c_shotgun/c_shotgun.mdl"), roles("fj_idle", Some("fj_draw"), Some("fj_fire"), None, Some("fj_reload_start")), std_primary_keys(true, true, false)), engineer_shotgun_variants()),
                grp("pomson", "Pomson 6000", "Primary", Some("models/weapons/c_models/c_drg_pomson/c_drg_pomson.mdl"), roles("pomson_idle", Some("pomson_draw"), Some("pomson_fire"), None, Some("pomson_reload_start")), std_primary_keys(false, false, false)),
                with_variants(grp("pistols", "Pistols & Short Circuit", "Secondary", Some("models/weapons/c_models/c_pistol/c_pistol.mdl"), roles("pstl_idle", Some("pstl_draw"), Some("pstl_fire"), None, Some("pstl_reload")), std_primary_keys(true, true, false)), engineer_pistol_variants()),
                with_variants(grp("wrangler", "Wrangler", "Secondary", Some("models/weapons/c_models/c_wrangler.mdl"), roles("wgl_idle", Some("wgl_draw"), Some("wgl_reload_start"), None, None), std_melee_keys(false)), vec![
                    var("Wrangler", "models/weapons/c_models/c_wrangler.mdl"),
                    var("Giger Counter", "models/workshop/weapons/c_models/c_invasion_wrangler/c_invasion_wrangler.mdl"),
                ]),
                with_variants(grp("wrenches", "Wrenches", "Melee", Some("models/weapons/c_models/c_wrench/c_wrench.mdl"), roles("pdq_idle_tap", Some("pdq_draw"), Some("pdq_swing_a"), None, None), std_melee_keys(false)), engineer_wrench_variants()),
                grp("southernhospitality", "Southern Hospitality", "Melee", Some("models/weapons/c_models/c_spikewrench/c_spikewrench.mdl"), roles("spk_idle_tap", Some("spk_draw"), Some("spk_swing_a"), None, None), std_melee_keys(false)),
                grp("gunslinger", "Gunslinger", "Melee", Some("models/weapons/c_models/c_engineer_gunslinger.mdl"), roles("gun_idle", Some("gun_draw"), Some("gun_swing_a"), None, None), std_melee_keys(false)),
                with_variants(grp("allclassmelee", "All-Class Melee", "Melee", Some("models/weapons/c_models/c_frying_pan/c_frying_pan.mdl"), roles("melee_allclass_idle", Some("melee_allclass_draw"), Some("melee_allclass_swing"), None, None), std_melee_keys(false)), all_class_melee_variants()),
                grp("buildpda", "Build PDA", "PDA", Some("models/weapons/c_models/c_builder/c_builder.mdl"), roles("bld_idle", Some("bld_draw"), None, None, None), std_passive_keys()),
                grp("destroypda", "Destroy PDA", "PDA", Some("models/weapons/c_models/c_pda_engineer/c_pda_engineer.mdl"), roles("pda_idle", Some("pda_draw"), None, None, None), std_passive_keys()),
                grp("toolbox", "Toolbox", "PDA", Some("models/weapons/c_models/c_toolbox/c_toolbox.mdl"), roles("box_idle", Some("box_draw"), None, None, None), std_passive_keys()),
                with_variants(grp("shotgunsinspects", "Shotguns Inspect", "Inspect", Some("models/weapons/c_models/c_shotgun/c_shotgun.mdl"), roles("primary_inspect_idle", Some("primary_inspect_start"), Some("primary_inspect_end"), None, None), inspect_keys()), engineer_shotgun_variants()),
                with_variants(grp("wrenchinspects", "Wrench Inspect", "Inspect", Some("models/weapons/c_models/c_wrench/c_wrench.mdl"), roles("melee_inspect_idle", Some("melee_inspect_start"), Some("melee_inspect_end"), None, None), inspect_keys()), engineer_wrench_variants()),
            ],
        },
        ClassCatalog {
            id: "medic".into(),
            name: "Medic".into(),
            settings_filename: "settings_medic.txt".into(),
            arms_mdl: "models/weapons/c_models/c_medic_arms.mdl".into(),
            groups: vec![
                with_variants(grp("syringecrossbow", "Syringe Guns & Crossbow", "Primary", Some("models/weapons/c_models/c_syringegun/c_syringegun.mdl"), roles("sg_idle", Some("sg_draw"), Some("sg_fire"), None, Some("sg_reload")), std_primary_keys(false, false, false)), medic_primary_variants()),
                with_variants(grp("mediguns", "Mediguns", "Secondary", Some("models/weapons/c_models/c_medigun/c_medigun.mdl"), roles("idle", Some("draw"), Some("fire_on"), None, None), vec![
                    "Keep_draw_visible(y/n)".into(),
                    "Keep_attack_visible(y/n)".into(),
                    "Keep_idle_visible(y/n)".into(),
                    "Keep_beam_visible(y/n)".into(),
                    "Static_draw(y/n)".into(),
                    "Static_attack(y/n)".into(),
                    "More_static_idle(y/n)".into(),
                ]), medic_medigun_variants()),
                with_variants(grp("melee", "Melee (Bonesaw / Ubersaw)", "Melee", Some("models/weapons/c_models/c_bonesaw/c_bonesaw.mdl"), roles("bs_idle", Some("bs_draw"), Some("bs_swing_a"), None, None), std_melee_keys(false)), medic_melee_variants()),
                with_variants(grp("allclassmelee", "All-Class Melee & Solemn Vow", "Melee", Some("models/weapons/c_models/c_frying_pan/c_frying_pan.mdl"), roles("melee_allclass_idle", Some("melee_allclass_draw"), Some("melee_allclass_swing"), None, None), std_melee_keys(false)), {
                    let mut v = vec![var("Solemn Vow", "models/weapons/c_models/c_hippocrates_bust/c_hippocrates_bust.mdl")];
                    v.extend(all_class_melee_variants());
                    v
                }),
                with_variants(grp("syringecrossbowinspect", "Syringe / Crossbow Inspect", "Inspect", Some("models/weapons/c_models/c_syringegun/c_syringegun.mdl"), roles("primary_inspect_idle", Some("primary_inspect_start"), Some("primary_inspect_end"), None, None), inspect_keys()), medic_primary_variants()),
                with_variants(grp("medigunsinspects", "Mediguns Inspect", "Inspect", Some("models/weapons/c_models/c_medigun/c_medigun.mdl"), roles("secondary_inspect_idle", Some("secondary_inspect_start"), Some("secondary_inspect_end"), None, None), inspect_keys()), medic_medigun_variants()),
                with_variants(grp("meleeinspects", "Melee Inspect", "Inspect", Some("models/weapons/c_models/c_bonesaw/c_bonesaw.mdl"), roles("melee_inspect_idle", Some("melee_inspect_start"), Some("melee_inspect_end"), None, None), inspect_keys()), medic_melee_variants()),
            ],
        },
        ClassCatalog {
            id: "sniper".into(),
            name: "Sniper".into(),
            settings_filename: "settings_sniper.txt".into(),
            arms_mdl: "models/weapons/c_models/c_sniper_arms.mdl".into(),
            groups: vec![
                with_variants(grp("sniperrifles", "Sniper Rifles", "Primary", Some("models/weapons/c_models/c_sniperrifle/c_sniperrifle.mdl"), roles("idle", Some("draw"), Some("fire"), None, None), std_no_reload_keys(false, true)), sniper_rifle_variants()),
                with_variants(grp("huntsman", "Huntsman", "Primary", Some("models/weapons/c_models/c_bow/c_bow.mdl"), roles("bw_idle", Some("bw_draw"), Some("bw_charge"), None, None), vec![
                    "Keep_draw_visible(y/n)".into(),
                    "Keep_attack_visible(y/n)".into(),
                    "Keep_idle_visible(y/n)".into(),
                    "Static_draw(y/n)".into(),
                    "Static_attack(y/n)".into(),
                    "More_static_idle(y/n)".into(),
                    "Remove_right_arm(y/n)".into(),
                ]), vec![
                    var("Huntsman", "models/weapons/c_models/c_bow/c_bow.mdl"),
                    var("Fortified Compound", "models/workshop_partner/weapons/c_models/c_bow_thief/c_bow_thief.mdl"),
                ]),
                with_variants(grp("smgs", "SMGs", "Secondary", Some("models/weapons/c_models/c_smg/c_smg.mdl"), roles("smg_idle", Some("smg_draw"), Some("smg_fire"), None, Some("smg_reload")), std_primary_keys(true, true, false)), sniper_smg_variants()),
                grp("jarate", "Jarate", "Secondary", Some("models/weapons/c_models/urinejar.mdl"), roles("pj_idle", Some("pj_draw"), Some("pj_fire"), None, None), std_melee_keys(false)),
                grp("breadjar", "Self-Aware Beauty Mark", "Secondary", Some("models/weapons/c_models/c_breadmonster/c_breadmonster.mdl"), roles("bm_idle", Some("bm_draw"), Some("bm_fire"), None, None), std_melee_keys(false)),
                with_variants(grp("melee", "Melee (Kukri)", "Melee", Some("models/weapons/c_models/c_machete/c_machete.mdl"), roles("m_idle", Some("m_draw"), Some("m_swing_a"), None, None), std_melee_keys(false)), sniper_melee_variants()),
                with_variants(grp("allclassmelee", "All-Class Melee", "Melee", Some("models/weapons/c_models/c_frying_pan/c_frying_pan.mdl"), roles("melee_allclass_idle", Some("melee_allclass_draw"), Some("melee_allclass_swing_a"), None, None), std_melee_keys(false)), all_class_melee_variants()),
                with_variants(grp("primaryinspect", "Sniper Rifles Inspect", "Inspect", Some("models/weapons/c_models/c_sniperrifle/c_sniperrifle.mdl"), roles("primary_inspect_idle", Some("primary_inspect_start"), Some("primary_inspect_end"), None, None), inspect_keys()), sniper_rifle_variants()),
                with_variants(grp("smgsinspects", "SMGs Inspect", "Inspect", Some("models/weapons/c_models/c_smg/c_smg.mdl"), roles("secondary_inspect_idle", Some("secondary_inspect_start"), Some("secondary_inspect_end"), None, None), inspect_keys()), sniper_smg_variants()),
                with_variants(grp("meleeinspect", "Melee Inspect", "Inspect", Some("models/weapons/c_models/c_machete/c_machete.mdl"), roles("melee_inspect_idle", Some("melee_inspect_start"), Some("melee_inspect_end"), None, None), inspect_keys()), sniper_melee_variants()),
            ],
        },
        ClassCatalog {
            id: "spy".into(),
            name: "Spy".into(),
            settings_filename: "settings_spy.txt".into(),
            arms_mdl: "models/weapons/c_models/c_spy_arms.mdl".into(),
            groups: vec![
                with_variants(grp("revolvers", "Revolvers", "Primary", Some("models/weapons/c_models/c_revolver/c_revolver.mdl"), roles("idle", Some("draw"), Some("fire"), None, Some("reload")), std_primary_keys(false, true, false)), spy_revolver_variants()),
                grp("sapper", "Sapper", "Secondary", Some("models/weapons/c_models/c_sapper/c_sapper.mdl"), roles("c_sapper_idle", Some("c_sapper_draw"), None, None, None), std_passive_keys()),
                grp("redtaperecorder", "Red-Tape Recorder", "Secondary", Some("models/workshop_partner/weapons/c_models/c_sd_sapper/c_sd_sapper.mdl"), roles("c_sd_sapper_idle", Some("c_sd_sapper_draw"), None, None, None), std_passive_keys()),
                grp("snackattack", "Snack Attack", "Secondary", Some("models/weapons/c_models/c_breadmonster_sapper/c_breadmonster_sapper.mdl"), roles("c_sapper_idle", Some("c_sapper_draw"), None, None, None), std_passive_keys()),
                with_variants(grp("butterfly", "Butterfly Knife", "Melee", Some("models/weapons/c_models/c_knife/c_knife.mdl"), knife_roles("knife_idle", "knife_draw", "knife_stab_a", "knife_backstab", "knife_backstab_idle"), spy_knife_keys()), spy_butterfly_variants()),
                with_variants(grp("kunaiyerbigearner", "Kunai, YER & Big Earner", "Melee", Some("models/weapons/c_models/c_shogun_kunai/c_shogun_kunai.mdl"), knife_roles("eternal_idle", "eternal_draw", "eternal_stab_a", "eternal_backstab", "eternal_backstab_idle"), spy_knife_keys()), spy_alt_knife_variants()),
                grp("sharpdresser", "Sharp Dresser", "Melee", Some("models/weapons/c_models/c_knife/c_knife.mdl"), knife_roles("acr_idle", "acr_draw", "acr_stab_a", "acr_backstab", "acr_backstab_idle"), spy_knife_keys()),
                with_variants(grp("allclassmelee", "All-Class Melee", "Melee", Some("models/weapons/c_models/c_frying_pan/c_frying_pan.mdl"), roles("melee_allclass_idle", Some("melee_allclass_draw"), Some("melee_allclass_swing"), None, None), std_melee_keys(false)), all_class_melee_variants()),
                standalone_grp(
                    "inviswatch",
                    "Invis Watch",
                    "models/weapons/v_models/v_watch_spy.mdl",
                    vec![
                        "models/weapons/v_models/v_watch_spy.mdl",
                        "models/weapons/v_models/v_ttg_watch_spy.mdl",
                        "models/workshop_partner/weapons/v_models/v_hm_watch/v_hm_watch.mdl",
                    ],
                    vec![
                        var("Invis Watch", "models/weapons/v_models/v_watch_spy.mdl"),
                        var("Enthusiast's Timepiece", "models/weapons/v_models/v_ttg_watch_spy.mdl"),
                        var("The Quackenbirdt", "models/workshop_partner/weapons/v_models/v_hm_watch/v_hm_watch.mdl"),
                    ],
                ),
                standalone_grp(
                    "cloakanddagger",
                    "Cloak and Dagger",
                    "models/weapons/v_models/v_watch_leather_spy.mdl",
                    vec!["models/weapons/v_models/v_watch_leather_spy.mdl"],
                    Vec::new(),
                ),
                standalone_grp(
                    "deadringer",
                    "Dead Ringer",
                    "models/weapons/v_models/v_watch_pocket_spy.mdl",
                    vec!["models/weapons/v_models/v_watch_pocket_spy.mdl"],
                    Vec::new(),
                ),
                standalone_grp(
                    "disguisekit",
                    "Disguise Kit",
                    "models/weapons/v_models/v_pda_spy.mdl",
                    vec!["models/weapons/v_models/v_pda_spy.mdl"],
                    Vec::new(),
                ),
                with_variants(grp("revolversinspects", "Revolvers Inspect", "Inspect", Some("models/weapons/c_models/c_revolver/c_revolver.mdl"), roles("secondary_inspect_idle", Some("secondary_inspect_start"), Some("secondary_inspect_end"), None, None), inspect_keys()), spy_revolver_variants()),
                with_variants(grp("knivesinspects", "Butterfly Knife Inspect", "Inspect", Some("models/weapons/c_models/c_knife/c_knife.mdl"), roles("melee_inspect_idle", Some("melee_inspect_start"), Some("melee_inspect_end"), None, None), inspect_keys()), spy_butterfly_variants()),
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::load_viewmodel;
    use crate::steam::detect_tf2_install;
    use crate::vpk_fs::Tf2Filesystem;
    use std::path::Path;

    #[test]
    fn test_all_9_classes_catalog_assets_exist_in_real_tf2() {
        let Some(info) = detect_tf2_install() else {
            return;
        };
        let vfs = Tf2Filesystem::mount(Path::new(&info.tf2_root), false).expect("mount VPKs");
        let catalog = build_horsie_catalog();
        let mut missing_weapons = Vec::new();
        let mut seq_mismatches = Vec::new();

        for cls in &catalog {
            assert!(
                vfs.exists(&cls.arms_mdl),
                "Missing arms MDL for {}: {}",
                cls.id,
                cls.arms_mdl
            );
            let base = load_viewmodel(&vfs, &cls.arms_mdl, None, None, 0, 0, false)
                .unwrap_or_else(|e| panic!("Failed loading arms {}: {e}", cls.arms_mdl));
            let seq_names: Vec<String> = base
                .sequences
                .iter()
                .map(|s| s.name.to_ascii_lowercase())
                .collect();

            for g in &cls.groups {
                if let Some(wp) = &g.weapon_mdl {
                    if !vfs.exists(wp) {
                        missing_weapons.push(format!("{}/{}: {}", cls.id, g.tag, wp));
                    }
                }
                let local_seq_sets: Vec<(String, Vec<String>)> = if !g.standalone_v_models.is_empty() {
                    let mut sets = Vec::new();
                    for vm in &g.standalone_v_models {
                        if !vfs.exists(vm) {
                            missing_weapons.push(format!("{}/{} [standalone]: {}", cls.id, g.tag, vm));
                            continue;
                        }
                        let standalone_base =
                            load_viewmodel(&vfs, vm, None, None, 0, 0, false)
                                .unwrap_or_else(|e| panic!("Failed loading standalone {vm}: {e}"));
                        sets.push((
                            vm.clone(),
                            standalone_base
                                .sequences
                                .iter()
                                .map(|s| s.name.to_ascii_lowercase())
                                .collect(),
                        ));
                    }
                    sets
                } else {
                    vec![(cls.arms_mdl.clone(), seq_names.clone())]
                };
                let role_checks = [
                    ("idle", Some(g.roles.idle.as_str())),
                    ("draw", g.roles.draw.as_deref()),
                    ("attack", g.roles.attack.as_deref()),
                    ("secondaryAttack", g.roles.secondary_attack.as_deref()),
                    ("reload", g.roles.reload.as_deref()),
                    ("backstab", g.roles.backstab.as_deref()),
                    ("backstabReady", g.roles.backstab_ready.as_deref()),
                ];
                let is_standalone = !g.standalone_v_models.is_empty();
                for (rname, seq_opt) in role_checks {
                    if let Some(seq) = seq_opt {
                        let req = seq.to_ascii_lowercase();
                        for (src_mdl, local_seq_names) in &local_seq_sets {
                            let matched = if is_standalone {
                                local_seq_names.iter().any(|s| s == &req)
                            } else {
                                local_seq_names.iter().any(|s| s == &req || s.contains(&req))
                            };
                            if !matched {
                                seq_mismatches.push(format!(
                                    "{}/{} [{}: {}]: wanted '{}'",
                                    cls.id, g.tag, src_mdl, rname, seq
                                ));
                            }
                        }
                    }
                }
                for v in &g.variants {
                    if !vfs.exists(&v.weapon_mdl) {
                        missing_weapons.push(format!(
                            "{}/{} [variant {}]: {}",
                            cls.id, g.tag, v.label, v.weapon_mdl
                        ));
                    }
                    if let Some(ov) = &v.roles_override {
                        let ov_checks = [
                            ("idle", ov.idle.as_deref()),
                            ("draw", ov.draw.as_deref()),
                            ("attack", ov.attack.as_deref()),
                            ("secondaryAttack", ov.secondary_attack.as_deref()),
                            ("reload", ov.reload.as_deref()),
                            ("backstab", ov.backstab.as_deref()),
                            ("backstabReady", ov.backstab_ready.as_deref()),
                        ];
                        for (rname, seq_opt) in ov_checks {
                            if let Some(seq) = seq_opt {
                                let req = seq.to_ascii_lowercase();
                                if !seq_names.iter().any(|s| s == &req || s.contains(&req)) {
                                    seq_mismatches.push(format!(
                                        "{}/{} [variant {} {}]: wanted '{}'",
                                        cls.id, g.tag, v.label, rname, seq
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }

        assert!(missing_weapons.is_empty(), "Missing weapon MDLs: {:?}", missing_weapons);
        assert!(seq_mismatches.is_empty(), "Sequence mismatches: {:?}", seq_mismatches);
    }
}
