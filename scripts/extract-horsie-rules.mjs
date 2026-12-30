import fs from "node:fs";
import path from "node:path";

const ROOT = path.resolve(import.meta.dirname, "..");
const BATCH_DIR = path.join(ROOT, "tools", "horsies-viewmodel-editor", "_dev", "batch");
const OUT_FILE = path.join(ROOT, "src-tauri", "src", "horsie", "compiler_rules.json");

const CLASSES = [
  { id: "scout", bat: "apply_for_scout.bat", mdlStem: "c_scout_animations" },
  { id: "soldier", bat: "apply_for_soldier.bat", mdlStem: "c_soldier_animations" },
  { id: "pyro", bat: "apply_for_pyro.bat", mdlStem: "c_pyro_animations" },
  { id: "demoman", bat: "apply_for_demoman.bat", mdlStem: "c_demo_animations" },
  { id: "heavy", bat: "apply_for_heavy.bat", mdlStem: "c_heavy_animations" },
  { id: "engineer", bat: "apply_for_engineer.bat", mdlStem: "c_engineer_animations" },
  { id: "medic", bat: "apply_for_medic.bat", mdlStem: "c_medic_animations" },
  { id: "sniper", bat: "apply_for_sniper.bat", mdlStem: "c_sniper_animations" },
  { id: "spy", bat: "apply_for_spy.bat", mdlStem: "c_spy_animations" },
];

function cleanVal(v) {
  const trimmed = v.trim().replace(/^"(.*)"$/, "$1").trim();
  if (!trimmed || trimmed.toLowerCase() === "none") return null;
  return trimmed;
}

function parseSetLine(line) {
  const trimmed = line.trim();
  if (!/^set\s+/i.test(trimmed)) return null;
  let body = trimmed.slice(4).trim();
  if (body.startsWith('"')) {
    const endQuote = body.lastIndexOf('"');
    if (endQuote > 0) body = body.slice(1, endQuote);
  }
  const eq = body.indexOf("=");
  if (eq === -1) return null;
  const key = body.slice(0, eq).trim().toLowerCase();
  const val = body.slice(eq + 1);
  return { key, val };
}

function parseClassBat(filePath) {
  const raw = fs.readFileSync(filePath, "latin1");
  const lines = raw.split(/\r?\n/);
  const groups = [];
  let current = null;

  const flush = () => {
    if (!current || !current.tag) return;
    groups.push({
      tag: current.tag,
      drawSeq: current.vars.get("draw_sequence") || null,
      drawSmd: current.vars.get("draw_smd") || null,
      idleSeq: current.vars.get("idle_sequence") || null,
      idleSmd: current.vars.get("idle_smd") || null,
      attackSeqs: collectIndexed(current.vars, "attack_sequence_", 10),
      attackSmds: collectIndexed(current.vars, "attack_smd_", 10),
      secondaryAttackSeqs: collectIndexed(current.vars, "secondary_attack_sequence_", 6),
      secondaryAttackSmds: collectIndexed(current.vars, "secondary_attack_smd_", 6),
      reloadSeqs: collectIndexed(current.vars, "reload_sequence_", 10),
      reloadSmds: collectIndexed(current.vars, "reload_smd_", 10),
      otherSeqs: collectIndexed(current.vars, "other_sequence_", 10),
      positionSeqs: collectIndexed(current.vars, "sequence_", 12),
      backstabAttackSeq: current.vars.get("backstab_attack_sequence") || null,
      backstabAttackSmd: current.vars.get("backstab_attack_smd") || null,
      backstabStunSeq: current.vars.get("backstab_stun_sequence") || null,
      backstabStunSmd: current.vars.get("backstab_stun_smd") || null,
      backstabDetectSeqUp: current.vars.get("backstab_detect_sequence_up") || null,
      backstabDetectSmdUp: current.vars.get("backstab_detect_smd_up") || null,
      backstabDetectSeqDown: current.vars.get("backstab_detect_sequence_down") || null,
      backstabDetectSmdDown: current.vars.get("backstab_detect_smd_down") || null,
      backstabDetectSeqIdle: current.vars.get("backstab_detect_sequence_idle") || null,
      backstabDetectSmdIdle: current.vars.get("backstab_detect_smd_idle") || null,
      pokeStabSmd: current.vars.get("poke_stab_smd") || null,
      horizontalStabSmd: current.vars.get("horizontal_stab_smd") || null,
      diagonalStabSmd: current.vars.get("diagonal_stab_smd") || null,
    });
    current = null;
  };

  for (const line of lines) {
    const t = line.trim();
    if (/^setlocal$/i.test(t)) {
      flush();
      current = { tag: null, vars: new Map() };
      continue;
    }
    if (/^endlocal$/i.test(t)) {
      flush();
      continue;
    }
    if (!current) continue;
    const kv = parseSetLine(t);
    if (!kv) continue;
    if (kv.key === "settings_label") {
      const label = cleanVal(kv.val);
      if (label) {
        current.tag = label.replace(/^&::/, "").trim();
      }
      continue;
    }
    const val = cleanVal(kv.val);
    if (val !== null) {
      current.vars.set(kv.key, val);
    } else {
      current.vars.delete(kv.key);
    }
  }
  flush();
  return groups;
}

function collectIndexed(vars, prefix, max) {
  const out = [];
  for (let i = 1; i <= max; i++) {
    const v = vars.get(`${prefix}${i}`);
    if (v) out.push(v);
  }
  return out;
}

function parseWeightlists() {
  const filePath = path.join(BATCH_DIR, "remove_left_arm.bat");
  const lines = fs.readFileSync(filePath, "latin1").split(/\r?\n/);
  const byClass = {};
  let activeClass = null;
  let activeList = null;

  for (const raw of lines) {
    const line = raw.trim();
    const clsMatch = line.match(/^:add_layers_and_weights_(\w+)/i);
    if (clsMatch) {
      const rawName = clsMatch[1].toLowerCase();
      activeClass = rawName === "demo" ? "demoman" : rawName;
      byClass[activeClass] = {};
      activeList = null;
      continue;
    }
    if (!activeClass) continue;

    const wlStart = line.match(/\$weightlist\s+"([^"]+)"\s*\{/i);
    if (wlStart) {
      activeList = wlStart[1];
      byClass[activeClass][activeList] = [];
      continue;
    }

    if (activeList) {
      if (line.includes("echo.}")) {
        activeList = null;
        continue;
      }
      const boneMatch = line.match(/"([^"]+)"\s+([0-9.]+)/);
      if (boneMatch) {
        byClass[activeClass][activeList].push([boneMatch[1], Number(boneMatch[2])]);
      }
    }
  }

  // Generate true right-arm weightlist for Sniper Huntsman bug fix
  // Only real Sniper bones (no nonexistent vm_weapon_bone_R* / weapon_bone_R),
  // keeping weapon_bone* at weight 0 so the bow itself remains visible.
  if (byClass.sniper && byClass.sniper.remove_left_arm) {
    const RIGHT_ARM_BONES = new Set([
      "bip_collar_R",
      "bip_upperArm_R",
      "bip_lowerArm_R",
      "bip_hand_R",
      "effect_hand_R",
      "bip_thumb_0_R", "bip_thumb_1_R", "bip_thumb_2_R",
      "bip_index_0_R", "bip_index_1_R", "bip_index_2_R",
      "bip_middle_0_R", "bip_middle_1_R", "bip_middle_2_R",
      "bip_ring_0_R", "bip_ring_1_R", "bip_ring_2_R",
      "bip_pinky_0_R", "bip_pinky_1_R", "bip_pinky_2_R",
    ]);
    byClass.sniper.remove_right_arm = byClass.sniper.remove_left_arm.map(([bone]) => [
      bone,
      RIGHT_ARM_BONES.has(bone) ? 1 : 0,
    ]);
  }

  return byClass;
}

function main() {
  const weightlists = parseWeightlists();
  const classes = CLASSES.map((cls) => {
    const groups = parseClassBat(path.join(BATCH_DIR, cls.bat));
    return {
      id: cls.id,
      mdlStem: cls.mdlStem,
      groups,
      weightlists: weightlists[cls.id] || {},
    };
  });

  const payload = {
    version: 1,
    source: "tools/horsies-viewmodel-editor/_dev/batch",
    classes,
  };

  fs.writeFileSync(OUT_FILE, JSON.stringify(payload, null, 2) + "\n", "utf8");

  let totalGroups = 0;
  for (const c of classes) {
    totalGroups += c.groups.length;
    console.log(
      `${c.id.padEnd(9)} mdl=${c.mdlStem.padEnd(21)} groups=${String(c.groups.length).padStart(2)} weightlists=[${Object.keys(c.weightlists).join(", ")}]`
    );
  }
  console.log(`Wrote ${totalGroups} total weapon groups to ${path.relative(ROOT, OUT_FILE)}`);
}

main();
