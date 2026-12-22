//! The stats a note can ask for, and the rules that find them in free text.

use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Want {
    pub id: &'static str,
    pub label: &'static str,
    /// The catalog stats that satisfy it.
    #[serde(skip)]
    #[ts(skip)]
    pub stats: &'static [&'static str],
}

const fn w(id: &'static str, label: &'static str, stats: &'static [&'static str]) -> Want {
    Want { id, label, stats }
}

pub const WANTS: &[Want] = &[
    w(
        "weaponDamage",
        "무기 물리 DPS",
        &["physical_pct", "physical_flat", "attack_speed"],
    ),
    w("physicalPct", "물리 피해 증가", &["physical_pct"]),
    w(
        "physicalFlat",
        "물리 피해 추가",
        &["physical_flat", "attack_physical_flat"],
    ),
    w(
        "elementalFlat",
        "원소 피해 추가",
        &[
            "fire_flat",
            "cold_flat",
            "lightning_flat",
            "attack_fire_flat",
            "attack_cold_flat",
            "attack_lightning_flat",
        ],
    ),
    w("attackSpeed", "공격 속도", &["attack_speed"]),
    w("castSpeed", "시전 속도", &["cast_speed"]),
    w("meleeLevel", "근접 스킬 레벨", &["melee_level"]),
    w("projectileLevel", "투사체 스킬 레벨", &["projectile_level"]),
    w(
        "spellLevel",
        "주문 스킬 레벨",
        &[
            "spell_level",
            "fire_spell_level",
            "cold_spell_level",
            "lightning_spell_level",
            "chaos_spell_level",
            "physical_spell_level",
        ],
    ),
    w("minionLevel", "소환수 스킬 레벨", &["minion_level"]),
    w("spellDamage", "주문 피해", &["spell_pct"]),
    w("accuracy", "정확도", &["accuracy", "accuracy_pct"]),
    w(
        "criticalChance",
        "치명타 확률",
        &[
            "critical_chance_pct",
            "critical_chance_flat",
            "attack_critical_chance",
            "spell_critical_chance",
        ],
    ),
    w(
        "criticalDamage",
        "치명타 피해",
        &[
            "critical_damage",
            "attack_critical_damage",
            "spell_critical_damage",
        ],
    ),
    w("life", "생명력", &["life"]),
    w("mana", "마나", &["mana", "mana_regeneration"]),
    w(
        "energyShield",
        "에너지 보호막",
        &["energy_shield", "energy_shield_pct"],
    ),
    w("armour", "방어도", &["armour", "armour_pct"]),
    w("evasion", "회피", &["evasion", "evasion_pct"]),
    w(
        "elementalResistance",
        "원소 저항",
        &["fire_resistance", "cold_resistance", "lightning_resistance"],
    ),
    w("chaosResistance", "카오스 저항", &["chaos_resistance"]),
    w("movementSpeed", "이동 속도", &["movement_speed"]),
    w("spirit", "정신력", &["spirit"]),
    w("strength", "힘", &["strength"]),
    w("dexterity", "민첩", &["dexterity"]),
    w("intelligence", "지능", &["intelligence"]),
];

pub fn want(id: &str) -> Option<&'static Want> {
    WANTS.iter().find(|w| w.id == id)
}

/// Longer wordings stand before the shorter ones they contain.
static WORDINGS: LazyLock<Vec<(Regex, &'static [&'static str])>> = LazyLock::new(|| {
    let list: &[(&str, &'static [&'static str])] = &[
        ("물리 ?DPS|무기 ?DPS", &["weaponDamage"]),
        ("물리 피해(?: %)? 증가", &["physicalPct"]),
        ("물리 피해 추가", &["physicalFlat"]),
        (
            "원소 피해 추가|(?:화염|냉기|번개) 피해 추가",
            &["elementalFlat"],
        ),
        ("공격 ?속도", &["attackSpeed"]),
        ("시전 ?속도", &["castSpeed"]),
        ("근접 스킬 레벨", &["meleeLevel"]),
        ("투사체 스킬 레벨", &["projectileLevel"]),
        ("주문 스킬 레벨", &["spellLevel"]),
        ("소환수 스킬 레벨", &["minionLevel"]),
        ("주문 피해", &["spellDamage"]),
        ("정확도", &["accuracy"]),
        ("치명타(?: 명중)? ?확률", &["criticalChance"]),
        ("치명타 피해", &["criticalDamage"]),
        ("생명력", &["life"]),
        ("마나", &["mana"]),
        ("에너지 보호막", &["energyShield"]),
        ("방어도", &["armour"]),
        ("회피", &["evasion"]),
        (
            "원소 ?(?:및|/|와|,) ?카오스 저항|모든 저항",
            &["elementalResistance", "chaosResistance"],
        ),
        ("카오스 저항", &["chaosResistance"]),
        ("저항", &["elementalResistance"]),
        ("이동 ?속도", &["movementSpeed"]),
        ("정신력", &["spirit"]),
        ("모든 능력치", &["strength", "dexterity", "intelligence"]),
        // A single syllable, so only as a word in a list: not "힘 기반" (the
        // kind of armour) or "힘68" (a requirement).
        (r"(?:^|[\s,/(])힘(?:[,/)]|$| ?(?:및|과)|$)", &["strength"]),
        ("민첩", &["dexterity"]),
        ("지능", &["intelligence"]),
    ];
    list.iter()
        .map(|(p, ids)| (Regex::new(p).expect("valid pattern"), *ids))
        .collect()
});

/// Words that turn a sentence into advice against something.
static AGAINST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("금지|페널티|필요 없|제외").expect("valid pattern"));

/// The wanted stats in the order the note names them.
///
/// Notes list the wants in one sentence and add conditions in others, so the
/// first sentence that names two or more is taken. Without one, everything
/// that is named counts. The player sees the result and can change it.
pub fn read_note(note: &str) -> Vec<String> {
    let mut all: Vec<&str> = Vec::new();
    for sentence in sentences(note) {
        if AGAINST.is_match(sentence) {
            continue;
        }
        let found = named(sentence);
        if found.len() >= 2 {
            all = found;
            break;
        }
        for id in found {
            if !all.contains(&id) {
                all.push(id);
            }
        }
    }
    all.into_iter().map(str::to_owned).collect()
}

/// Splits at full stops, but not inside a number such as `1.10`.
fn sentences(note: &str) -> impl Iterator<Item = &str> {
    let bytes = note.as_bytes();
    let mut start = 0;
    let mut parts = Vec::new();
    for (i, c) in note.char_indices() {
        let digit = |at: Option<usize>| {
            at.and_then(|at| bytes.get(at))
                .is_some_and(u8::is_ascii_digit)
        };
        let ends = match c {
            '.' => !(digit(i.checked_sub(1)) && digit(Some(i + 1))),
            ';' | ':' | '\n' => true,
            _ => false,
        };
        if ends {
            parts.push(&note[start..i]);
            start = i + 1;
        }
    }
    parts.push(&note[start..]);
    parts.into_iter()
}

fn named(sentence: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    let mut rest = sentence;
    loop {
        // The leftmost wording, and the earlier listed one on a tie.
        let next = WORDINGS
            .iter()
            .filter_map(|(p, ids)| p.find(rest).map(|m| (m.start(), m.end(), *ids)))
            .min_by_key(|(start, ..)| *start);
        let Some((_, end, ids)) = next else {
            return out;
        };
        for id in ids {
            if !out.contains(id) {
                out.push(*id);
            }
        }
        // A list mark may also open the next wording.
        let last = rest[..end].chars().next_back().map_or(0, char::len_utf8);
        let keep = if rest[..end].ends_with([',', '/']) {
            last
        } else {
            0
        };
        rest = &rest[end - keep..];
    }
}
