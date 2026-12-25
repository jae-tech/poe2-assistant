//! How dangerous each choice is for this character, and which one is least so.

use crate::run::OFFERS;
use crate::{Modifier, Run, Trial};
use domain::{EquipSlot, Equipment, ItemClass, Profile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

/// What about a character changes how much a choice hurts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trait {
    Melee,
    Projectile,
    Mace,
    Physical,
    NonPhysical,
    EnergyShield,
    Armour,
    Evasion,
    ShortResistance,
    LowChaos,
    HighChaos,
}

impl Trait {
    fn label(self) -> &'static str {
        match self {
            Self::Melee => "근접 공격",
            Self::Projectile => "투사체",
            Self::Mace => "철퇴",
            Self::Physical => "물리 피해 위주",
            Self::NonPhysical => "원소·카오스 피해 위주",
            Self::EnergyShield => "에너지 보호막 위주",
            Self::Armour => "방어도 위주",
            Self::Evasion => "회피 위주",
            Self::ShortResistance => "원소 저항 부족",
            Self::LowChaos => "카오스 저항 낮음",
            Self::HighChaos => "카오스 저항 높음",
        }
    }
}

const RESISTANCE_LIMIT: i32 = 75;

/// What the app knows about the character. Unknown things have no trait.
#[derive(Debug, Default)]
pub struct Build {
    traits: BTreeSet<Trait>,
    /// Fire, cold and lightning, by name.
    elements: Vec<(&'static str, i32)>,
    /// What the player could still enter.
    pub missing: Vec<&'static str>,
}

impl Build {
    pub fn of(profile: Option<&Profile>, equipment: &Equipment) -> Self {
        let mut build = Self::default();
        let mut traits = BTreeSet::new();
        match equipment.get(&EquipSlot::MainHand) {
            Some(weapon) => {
                use ItemClass::*;
                match weapon.class {
                    Bow | Crossbow => traits.insert(Trait::Projectile),
                    OneHandMace | TwoHandMace => {
                        traits.insert(Trait::Mace);
                        traits.insert(Trait::Melee)
                    }
                    OneHandSword | TwoHandSword | OneHandAxe | TwoHandAxe | Quarterstaff
                    | Flail | Dagger | Claw => traits.insert(Trait::Melee),
                    // Spears are thrown too, and the rest is for spells.
                    _ => false,
                };
                let p = &weapon.properties;
                if weapon.class.is_attack_weapon()
                    && let Some(all) = p.weapon_dps()
                {
                    let physical = p.physical_dps().unwrap_or(0.0) / all;
                    if physical >= 0.7 {
                        traits.insert(Trait::Physical);
                    } else if physical <= 0.3 {
                        traits.insert(Trait::NonPhysical);
                    }
                }
            }
            None => build.missing.push("주무기"),
        }
        let sum = |of: fn(&domain::Properties) -> Option<f64>| -> f64 {
            equipment.values().filter_map(|i| of(&i.properties)).sum()
        };
        let shield = sum(|p| p.energy_shield);
        let (armour, evasion) = (sum(|p| p.armour), sum(|p| p.evasion));
        if shield > armour.max(evasion) {
            traits.insert(Trait::EnergyShield);
        }
        // Armour with a mix of both relies on both.
        let relied_on = |part: f64| part > 0.4 * (armour + evasion + shield);
        if relied_on(armour) {
            traits.insert(Trait::Armour);
        }
        if relied_on(evasion) {
            traits.insert(Trait::Evasion);
        }
        let stats = profile.map(|p| &p.stats);
        for (name, value) in [
            ("화염", stats.and_then(|s| s.fire_resistance)),
            ("냉기", stats.and_then(|s| s.cold_resistance)),
            ("번개", stats.and_then(|s| s.lightning_resistance)),
        ] {
            build.elements.extend(value.map(|v| (name, v)));
        }
        if build.elements.len() < 3 {
            build.missing.push("원소 저항");
        }
        if build.elements.iter().any(|e| e.1 < RESISTANCE_LIMIT) {
            traits.insert(Trait::ShortResistance);
        }
        match stats.and_then(|s| s.chaos_resistance) {
            Some(r) if r >= 50 => drop(traits.insert(Trait::HighChaos)),
            Some(r) if r <= 0 => drop(traits.insert(Trait::LowChaos)),
            Some(_) => {}
            None => build.missing.push("카오스 저항"),
        }
        build.traits = traits;
        build
    }

    pub(crate) fn has(&self, what: Trait) -> bool {
        self.traits.contains(&what)
    }

    /// What was taken into account for the Trial of Chaos.
    pub fn labels(&self) -> Vec<&'static str> {
        let unused = [Trait::Armour, Trait::Evasion];
        let used = self.traits.iter().filter(|t| !unused.contains(t));
        used.map(|t| t.label()).collect()
    }

    /// And for the Trial of the Sekhemas.
    pub fn sekhema_labels(&self) -> Vec<&'static str> {
        use Trait::*;
        let used = [Melee, Armour, Evasion, EnergyShield];
        let has = used.into_iter().filter(|t| self.has(*t));
        has.map(Trait::label).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Risk {
    Low,
    Medium,
    High,
    Extreme,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Offer {
    pub id: String,
    pub step: usize,
    pub label: String,
    /// The game's words, to compare with the screen.
    pub text: String,
    pub sure: bool,
    /// `None` for a wager, which is not compared.
    pub risk: Option<Risk>,
    pub reasons: Vec<String>,
    pub best: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Verdict {
    pub headline: String,
    /// In the order they were read.
    pub offers: Vec<Offer>,
}

/// Taking a further step replaces the one before, but not all of its harm was
/// felt yet.
const ALREADY: f64 = 0.6;
/// Two choices closer than this are called equal.
const CLOSE: f64 = 0.7;

const LOSS: [(i32, i32); 5] = [(15, 0), (25, 0), (35, 5), (45, 10), (55, 15)];

/// Lost resistances are the one thing that can be calculated: how much more
/// of an element's damage gets through, for the element that suffers most.
fn resistance_loss(build: &Build, had: Option<usize>, step: usize) -> Option<(f64, String)> {
    let left = |r: i32, step: Option<usize>| {
        let (loss, limit) = step.map_or((0, 0), |s| LOSS[s - 1]);
        (r - loss).min(RESISTANCE_LIMIT - limit)
    };
    let (name, before, after, times) = build
        .elements
        .iter()
        .map(|(name, r)| {
            let (before, after) = (left(*r, had), left(*r, Some(step)));
            let times = f64::from(100 - after) / f64::from(100 - before);
            (*name, before, after, times)
        })
        .max_by(|a, b| a.3.total_cmp(&b.3))?;
    let danger = (1.5 + (times - 1.0) * 8.0).min(10.0);
    let why = if after == before {
        "저항에 여유가 있어 받는 원소 피해가 늘지 않습니다.".to_owned()
    } else {
        format!(
            "{name} 저항이 {before}%에서 {after}%로 낮아져 받는 {name} 피해가 {times:.1}배가 됩니다."
        )
    };
    Some((danger, why))
}

fn danger(m: &Modifier, step: usize, run: &Run, build: &Build) -> (f64, Vec<String>) {
    let had = run.step_of(&m.id);
    let known = (m.id == "reduced_resistances")
        .then(|| resistance_loss(build, had, step))
        .flatten();
    let (mut danger, mut reasons) = known.map_or_else(
        || {
            let before = had.map_or(0.0, |s| m.step(s).danger * ALREADY);
            (m.step(step).danger - before, vec![m.tip.clone()])
        },
        |(danger, why)| (danger, vec![why]),
    );
    for a in m.adjust.iter().filter(|a| build.has(a.when)) {
        danger *= a.times;
        reasons.push(a.why.clone());
    }
    for p in &Trial::embedded().pairs {
        let other = match &p.both {
            [a, b] if *a == m.id => b,
            [a, b] if *b == m.id => a,
            _ => continue,
        };
        if had.is_none()
            && run.step_of(other).is_some()
            && let Some(other) = Trial::embedded().find(other)
        {
            danger += p.more;
            reasons.push(format!("이미 고른 {}: {}", other.name, p.why));
        }
    }
    (danger, reasons)
}

fn risk(danger: f64) -> Risk {
    match danger {
        d if d < 2.5 => Risk::Low,
        d if d < 4.5 => Risk::Medium,
        d if d < 6.5 => Risk::High,
        _ => Risk::Extreme,
    }
}

pub fn weigh(run: &Run, build: &Build) -> Verdict {
    let mut dangers = Vec::new();
    let mut offers = Vec::new();
    for o in &run.offered {
        let Some(m) = Trial::embedded().find(&o.id) else {
            continue;
        };
        let (danger, reasons) = danger(m, o.step, run, build);
        dangers.push((!m.wager).then_some(danger));
        offers.push(Offer {
            id: o.id.clone(),
            step: o.step,
            label: m.label(o.step),
            text: m.step(o.step).text.clone(),
            sure: o.sure,
            risk: (!m.wager).then(|| risk(danger)),
            reasons,
            best: false,
        });
    }
    let mut order: Vec<(usize, f64)> = (0..)
        .zip(&dangers)
        .filter_map(|(i, d)| Some((i, (*d)?)))
        .collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    let headline = if offers.is_empty() {
        "읽은 선택지가 없습니다.".to_owned()
    } else if offers.iter().any(|o| !o.sure) {
        "확인이 필요한 선택지가 있습니다.".to_owned()
    } else if offers.len() < OFFERS {
        format!("선택지 {OFFERS}개 중 {}개를 읽었습니다.", offers.len())
    } else {
        match order[..] {
            [] => "내기는 비교하지 않습니다.".to_owned(),
            [(first, a), (second, b), ..] if b - a < CLOSE => {
                offers[first].best = true;
                offers[second].best = true;
                format!(
                    "추천: {} 또는 {}",
                    offers[first].label, offers[second].label
                )
            }
            [(first, _), ..] => {
                offers[first].best = true;
                format!("추천: {}", offers[first].label)
            }
        }
    };
    Verdict { headline, offers }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Choice, Offered};
    use domain::CharacterStats;

    const MACE: &str = "Item Class: Two Hand Maces\nRarity: Rare\nDoom Roar\nGiant Maul\n--------\nPhysical Damage: 100-150\nCritical Hit Chance: 5.00%\nAttacks per Second: 1.05\n--------\nItem Level: 60\n--------\n20% increased Physical Damage";

    fn profile(elements: i32, chaos: i32) -> Profile {
        Profile {
            stats: CharacterStats {
                fire_resistance: Some(elements),
                cold_resistance: Some(elements),
                lightning_resistance: Some(elements),
                chaos_resistance: Some(chaos),
                ..Default::default()
            },
            ..Profile::named("나")
        }
    }

    fn mace(elements: i32, chaos: i32) -> Build {
        let weapon = item_parser::parse(MACE).unwrap();
        let worn = Equipment::from([(EquipSlot::MainHand, weapon)]);
        Build::of(Some(&profile(elements, chaos)), &worn)
    }

    fn run(taken: &[(&str, usize)], offered: &[(&str, usize)]) -> Run {
        let taken = taken.iter().map(|(id, step)| Choice {
            id: (*id).into(),
            step: *step,
        });
        let offered = offered.iter().map(|(id, step)| Offered {
            id: (*id).into(),
            step: *step,
            sure: true,
        });
        Run {
            taken: taken.collect(),
            offered: offered.collect(),
        }
    }

    fn best(run: &Run, build: &Build) -> Vec<String> {
        let offers = weigh(run, build).offers;
        offers
            .into_iter()
            .filter(|o| o.best)
            .map(|o| o.id)
            .collect()
    }

    #[test]
    fn a_physical_mace_does_not_mind_resistant_monsters() {
        let offers = run(
            &[],
            &[
                ("reduced_recovery", 1),
                ("resistant_monsters", 3),
                ("volatile_fiends", 1),
            ],
        );
        let build = mace(75, 0);
        assert!(build.labels().contains(&"물리 피해 위주"));
        assert_eq!(best(&offers, &build), ["resistant_monsters"]);
        let v = weigh(&offers, &build);
        assert_eq!(v.headline, "추천: 저항하는 몬스터 III");
        assert!(v.offers[1].reasons.iter().any(|r| r.contains("물리 피해")));
    }

    #[test]
    fn lost_resistance_hurts_less_with_some_to_spare() {
        let one = run(&[], &[("reduced_resistances", 1)]);
        let risk = |r| weigh(&one, &mace(r, 0)).offers[0].risk.unwrap();
        assert_eq!(risk(90), Risk::Low);
        assert!(risk(75) >= Risk::High);
        let why = &weigh(&one, &mace(75, 0)).offers[0].reasons[0];
        assert!(
            why.contains("75%에서 60%") && why.contains("1.6배"),
            "{why}"
        );
        // A lower limit is felt even with much to spare.
        let four = run(&[("reduced_resistances", 3)], &[("reduced_resistances", 4)]);
        let why = &weigh(&four, &mace(200, 0)).offers[0].reasons[0];
        assert!(why.contains("70%에서 65%"), "{why}");
    }

    #[test]
    fn what_was_chosen_before_counts() {
        let offered = [
            ("prismatic_monsters", 1),
            ("deadly_monsters", 1),
            ("monster_speed", 1),
        ];
        let build = mace(75, 0);
        assert_eq!(best(&run(&[], &offered), &build), ["prismatic_monsters"]);
        let later = run(&[("reduced_resistances", 1)], &offered);
        let v = weigh(&later, &build);
        assert!(v.offers[0].reasons.iter().any(|r| r.contains("저항 감소")));
        assert!(v.offers[1].best);
    }

    #[test]
    fn nothing_is_recommended_before_all_is_read_and_sure() {
        let build = Build::default();
        let mut offers = run(&[], &[("drought", 1), ("blood_mist", 1)]);
        assert!(best(&offers, &build).is_empty());
        offers = run(
            &[],
            &[("drought", 1), ("blood_mist", 1), ("temple_traps", 1)],
        );
        offers.offered[2].sure = false;
        assert!(best(&offers, &build).is_empty());
        offers.offered[2].sure = true;
        assert!(!best(&offers, &build).is_empty());
    }

    #[test]
    fn a_wager_is_shown_but_not_compared() {
        let build = Build::default();
        let offers = run(
            &[],
            &[("wager_ruin", 1), ("blood_mist", 1), ("temple_traps", 1)],
        );
        let v = weigh(&offers, &build);
        assert!(v.offers[0].risk.is_none() && !v.offers[0].best);
        assert_eq!(best(&offers, &build), ["temple_traps"]);
    }

    #[test]
    fn unknown_numbers_are_named_and_never_guessed() {
        let build = Build::of(Some(&Profile::named("나")), &Equipment::new());
        assert!(build.labels().is_empty());
        assert_eq!(build.missing, ["주무기", "원소 저항", "카오스 저항"]);
    }
}
