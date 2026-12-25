//! How well a jewel suits the build, and which worn one it should replace.
//!
//! A jewel does the same in every socket, so its lines are judged on their
//! own first and only then compared with the worn ones. Lines that count once
//! for each passive in a radius are named but never added up: the app does
//! not know how many passives that are.

use crate::*;
use data_catalog::jewels::Use;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum JewelUse {
    Helps,
    Little,
    /// Does something only for a build that meets `when`.
    Conditional,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JewelLine {
    pub text: String,
    pub verdict: JewelUse,
    /// 0.03 is three percent more skill damage from this line alone.
    pub damage: Option<f64>,
    pub when: Option<String>,
    /// Counts for each passive in the radius.
    pub per_passive: bool,
    /// In good modifiers. Only for ordering.
    pub worth: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JewelFit {
    /// The most useful first.
    pub lines: Vec<JewelLine>,
    /// Everything that can be added up, in good modifiers.
    pub worth: f64,
    /// Whether anything is known about the build.
    pub known_build: bool,
}

/// More skill damage that is worth one good modifier. The best damage rolls
/// of a jewel add about this much.
const GOOD_DAMAGE: f64 = 0.03;
/// From here on a line is said to help.
const HELPS: f64 = 0.25;

/// What the judgement of a line depends on.
pub(crate) struct Judge<'a> {
    build: Option<&'a BuildType>,
    guide: Option<&'a Guide>,
    /// What the player holds, and the build file's words about it.
    hands: Vec<ItemClass>,
    hand_notes: String,
    catalog: &'a Catalog,
}

impl<'a> Judge<'a> {
    pub fn new(
        build: Option<&'a BuildType>,
        equipment: &Equipment,
        guide: Option<&'a Guide>,
        catalog: &'a Catalog,
    ) -> Self {
        let hands = [EquipSlot::MainHand, EquipSlot::OffHand];
        Self {
            build: guide.and_then(|g| g.overall.as_ref()).or(build),
            guide,
            hands: hands
                .iter()
                .filter_map(|s| equipment.get(s))
                .map(|i| i.class)
                .collect(),
            hand_notes: guide.map_or_else(String::new, |g| g.hand_notes.clone()),
            catalog,
        }
    }

    fn meets(&self, using: &Use) -> bool {
        if !using.is_checked() {
            // Such a condition is only worth its `like` stats, if it has any.
            return using.when.is_none() || !using.like.is_empty() || using.base > 0.0;
        }
        let held = using.weapon.iter().any(|w| {
            self.hands.contains(w)
                // Without a registered weapon the build file's note decides.
                || self.hands.is_empty() && note_word(*w).is_some_and(|n| self.hand_notes.contains(n))
        });
        let skills = self.guide.map_or(&[][..], |g| g.skills.as_slice());
        held || (using.skill.iter()).any(|word| skills.iter().any(|s| s.contains(word.as_str())))
    }

    /// `measured` lets calculated damage take the place of the weight.
    fn line(&self, line: &ModLine, measured: bool) -> JewelLine {
        let mut out = JewelLine {
            text: line.text.clone(),
            verdict: JewelUse::Unknown,
            damage: None,
            when: None,
            per_passive: line.per_passive.is_some(),
            worth: 0.0,
        };
        let Some(stat) = &line.stat else { return out };
        out.verdict = JewelUse::Little;
        let Some(using) = self.catalog.on_jewel(stat) else {
            return out;
        };
        out.when = using.when.clone();
        if !self.meets(using) {
            out.verdict = JewelUse::Conditional;
            return out;
        }
        if using.is_checked() {
            out.when = None;
        }
        let rolled = line.values.first().map_or(using.scale, |v| v.value);
        let share = if out.per_passive {
            // Rolls of these are far smaller, and the best one is not known.
            1.0
        } else {
            rolled / using.scale
        };
        out.worth = share * using.weight(stat, self.build, &self.catalog.rules);
        if measured && using.damage && !out.per_passive {
            let known = self.guide.and_then(|g| g.line_damage.get(&line.text));
            if let Some(gain) = known {
                out.damage = Some(*gain);
                out.worth = gain / GOOD_DAMAGE;
            }
        }
        if out.worth >= HELPS {
            out.verdict = JewelUse::Helps;
        }
        out
    }

    fn lines(&self, item: &Item, measured: bool) -> Vec<(JewelLine, bool)> {
        let lines = item.mods.iter().flat_map(|m| &m.lines);
        lines
            .map(|l| {
                let using = l.stat.as_ref().and_then(|s| self.catalog.on_jewel(s));
                (self.line(l, measured), using.is_some_and(|u| u.damage))
            })
            .collect()
    }

    pub fn fit(&self, item: &Item) -> JewelFit {
        let mut lines: Vec<JewelLine> = self.lines(item, true).into_iter().map(|l| l.0).collect();
        lines.sort_by(|a, b| b.worth.total_cmp(&a.worth));
        JewelFit {
            worth: added_up(lines.iter()),
            lines,
            known_build: self.build.is_some(),
        }
    }

    /// Without what calculated damage already contains, if there is any.
    fn worth(&self, item: &Item, calculated: bool) -> f64 {
        let lines = self.lines(item, false);
        let counted = lines.iter().filter(|(_, damage)| !(calculated && *damage));
        added_up(counted.map(|(l, _)| l))
    }

    pub fn compare(
        &self,
        new: &Item,
        slot: EquipSlot,
        profile: Option<&Profile>,
        equipment: &Equipment,
    ) -> SlotComparison {
        let nothing = SlotGuidance::default();
        let guided = self
            .guide
            .and_then(|g| g.slots.get(&slot))
            .unwrap_or(&nothing);
        let worn = equipment.get(&slot);
        let mut out = SlotComparison {
            slot,
            slot_label: slot.label_ko().to_owned(),
            replaces: worn.iter().map(|i| i.title().to_owned()).collect(),
            outlook: Outlook::Unknown,
            score: 0.0,
            deltas: Vec::new(),
            weapon_dps: None,
            skill_damage: guided.damage.clone(),
            wants: Vec::new(),
            recommended: false,
            below_target: Vec::new(),
            reasons: Vec::new(),
            warnings: Vec::new(),
            missing: Vec::new(),
        };
        if self.build.is_none() {
            out.missing.push(
                match profile {
                    Some(_) => "빌드 유형",
                    None => "캐릭터",
                }
                .to_owned(),
            );
        }
        let Some(worn) = worn else {
            out.missing.push("착용 중인 주얼".to_owned());
            out.warnings.extend(guided.problem.clone());
            return out;
        };
        if same_text(&worn.raw) == same_text(&new.raw) {
            out.outlook = Outlook::Same;
            return out;
        }

        let changes: Vec<f64> = guided
            .damage
            .iter()
            .filter_map(SkillDamage::change)
            .collect();
        let calculated = !changes.is_empty();
        out.score = self.worth(new, calculated) - self.worth(worn, calculated);
        if calculated {
            out.score += changes.iter().sum::<f64>() / changes.len() as f64 / GOOD_DAMAGE;
        }
        out.deltas = self.deltas(worn, new);

        let change = |id: &str| {
            let found = out.deltas.iter().find(|d| d.stat == id);
            found.map_or(0.0, StatDelta::change)
        };
        let (mut warnings, mut missing) = (Vec::new(), Vec::new());
        let mut targeted = Targeted::default();
        if let Some(p) = profile {
            targeted = check_targets(p, &change, &mut warnings, &mut missing);
            check_other_gear(p, &[worn], equipment, &change, &mut warnings);
        }
        if let Some(problem) = &guided.problem {
            warnings.push(format!("{problem} 이번에는 옵션만 비교했습니다."));
        }
        let unique = [new, worn].iter().any(|i| i.rarity == Rarity::Unique);
        if unique {
            warnings.push("고유 주얼의 특수 효과는 비교에 포함되지 않았습니다.".to_owned());
        }
        let radius = [new, worn].iter().any(|i| {
            let mut lines = i.mods.iter().flat_map(|m| &m.lines);
            lines.any(|l| l.per_passive.is_some())
        });
        if radius {
            missing.push("반경 안에 있는 패시브 수".to_owned());
        }
        out.warnings.append(&mut warnings);
        out.missing.append(&mut missing);
        out.below_target = targeted.below;
        out.outlook = if unique || radius || !new.identified || self.build.is_none() {
            Outlook::Unknown
        } else if out.score >= NOTICEABLE && targeted.missed {
            Outlook::Mixed
        } else if out.score >= NOTICEABLE {
            Outlook::Better
        } else if out.score <= -NOTICEABLE {
            Outlook::Worse
        } else {
            Outlook::Similar
        };
        out
    }

    /// The most useful stats first.
    fn deltas(&self, worn: &Item, new: &Item) -> Vec<StatDelta> {
        let (before, after) = (self.catalog.totals(worn), self.catalog.totals(new));
        let stats = self.catalog.stats().iter();
        let mut deltas: Vec<StatDelta> = stats
            .filter_map(|def| {
                let b = before.get(&def.id).copied().unwrap_or(0.0);
                let a = after.get(&def.id).copied().unwrap_or(0.0);
                (a != b).then(|| StatDelta {
                    stat: def.id.clone(),
                    label: def.label.clone(),
                    percent: def.percent,
                    before: b,
                    after: a,
                    matters: false,
                })
            })
            .collect();
        let impact = |d: &StatDelta| {
            let using = self.catalog.on_jewel(&d.stat);
            using.filter(|u| self.meets(u)).map_or(0.0, |u| {
                (d.change() / u.scale * u.weight(&d.stat, self.build, &self.catalog.rules)).abs()
            })
        };
        for d in &mut deltas {
            d.matters = impact(d) > 0.0;
        }
        deltas.sort_by(|a, b| impact(b).total_cmp(&impact(a)));
        deltas
    }
}

fn added_up<'a>(lines: impl Iterator<Item = &'a JewelLine>) -> f64 {
    lines.filter(|l| !l.per_passive).map(|l| l.worth).sum()
}

/// How a build file's note names the weapon. Single syllables such as "검"
/// would be found in other words.
fn note_word(class: ItemClass) -> Option<&'static str> {
    Some(match class {
        ItemClass::OneHandMace | ItemClass::TwoHandMace => "철퇴",
        ItemClass::OneHandSword => "한손 검",
        ItemClass::TwoHandSword => "양손 검",
        ItemClass::Crossbow => "석궁",
        ItemClass::Quarterstaff => "육척봉",
        ItemClass::Dagger => "단검",
        ItemClass::Shield => "방패",
        ItemClass::Buckler => "버클러",
        ItemClass::Focus => "집중구",
        ItemClass::Quiver => "화살통",
        ItemClass::Talisman => "부적",
        ItemClass::Trap => "덫",
        _ => return None,
    })
}
