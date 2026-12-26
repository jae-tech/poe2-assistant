//! What the campaign gives for good, and which trial the next ascendancy
//! points come from.
//!
//! The app cannot see either in the game, so the player ticks what they have.
//! The facts are in `data/campaign.json`; docs/adr/0009-campaign.md says how
//! they were checked.

use domain::{Item, Resistances};
use game_log::{ENDGAME, Happening};
use roadmap::{Step, StepKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ts_rs::TS;

mod bosses;
mod endgame;

pub use bosses::{Attack, Boss, BossGuide, Phase};
pub use endgame::{Combo, Endgame, EndgameStep, StoneRule};

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Reward {
    pub id: String,
    pub act: u32,
    /// The area's level.
    pub level: u32,
    pub area: String,
    pub how: String,
    pub reward: String,
    /// One of these, where the game lets the player choose.
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// How the game's log words it, any one of these.
    #[serde(skip_serializing)]
    #[ts(skip)]
    pub log: Vec<String>,
}

/// One way to earn an ascent.
#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Route {
    pub trial: String,
    /// The item that opens it.
    pub ticket: String,
    /// The "number of trials" that item has to show.
    pub count: u32,
    #[serde(rename = "where")]
    pub source: String,
    pub goal: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Ascent {
    /// Ascendancy points in total once it is done.
    pub points: u32,
    /// The area level its first route starts at.
    pub level: u32,
    pub routes: Vec<Route>,
}

#[derive(Debug, Deserialize)]
pub struct Campaign {
    /// The game version the facts are for.
    pub patch: String,
    pub checked: String,
    pub rewards: Vec<Reward>,
    pub ascents: Vec<Ascent>,
}

impl Campaign {
    pub fn embedded() -> &'static Self {
        static DATA: LazyLock<Campaign> = LazyLock::new(|| {
            serde_json::from_str(include_str!("../data/campaign.json"))
                .expect("campaign.json is checked by the tests")
        });
        &DATA
    }

    /// What comes after so many points. `None` when there is nothing left.
    pub fn next_ascent(&self, points: u32) -> Option<&Ascent> {
        self.ascents.iter().find(|a| a.points > points)
    }
}

/// What the player says to have already.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Progress {
    /// Ids of rewards.
    pub rewards: BTreeSet<String>,
    /// Ascendancy points earned, if the player said so.
    pub points: Option<u32>,
    /// The last step of the endgame that is done, with all before it.
    pub endgame: Option<String>,
    /// What the game's log has told so far. It is taken over only once, so
    /// the player can correct it.
    pub from_log: Found,
}

/// What a character has according to the game's log.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Found {
    pub rewards: BTreeSet<String>,
    pub points: u32,
    /// The log's words for rewards that let the player choose.
    pub chosen: BTreeMap<String, String>,
    /// The highest act the character has been to. 0 if the log had none.
    pub act: u32,
}

/// A reward is claimed before so much else has happened.
const LOOK_BACK: usize = 40;

/// Finds the campaign's rewards in what the log tells about a character.
pub fn found(history: &[Happening]) -> Found {
    let data = Campaign::embedded();
    let mut found = Found::default();
    let mut nodes = BTreeSet::new();
    for (at, happening) in history.iter().enumerate() {
        match happening {
            Happening::Reward(text) => {
                let same: Vec<_> = data
                    .rewards
                    .iter()
                    .filter(|r| r.log.contains(text) && !found.rewards.contains(&r.id))
                    .collect();
                // Several rewards read the same. It is the one from the area
                // visited last: a book can be read, and a quest handed in,
                // only after having been there. The area's level helps where
                // its name differs from ours.
                let visits = || {
                    let before = history[..at].iter().rev();
                    before
                        .filter(|h| !matches!(h, Happening::Passive { .. } | Happening::Level(_)))
                        .take(LOOK_BACK)
                };
                let one = match same[..] {
                    [only] if is_unique(text) => Some(only),
                    _ => visits()
                        .find_map(|h| same.iter().find(|r| *h == Happening::Area(r.area.clone())))
                        .or_else(|| {
                            visits().find_map(|h| {
                                let made = |r: &&&Reward| {
                                    let (act, level) = (r.act, r.level);
                                    *h == Happening::Made { act, level }
                                };
                                same.iter().find(made)
                            })
                        })
                        .copied(),
                };
                let Some(one) = one else { continue };
                found.rewards.insert(one.id.clone());
                if !one.choices.is_empty() {
                    found.chosen.insert(one.id.clone(), text.clone());
                }
            }
            Happening::Made { act, .. } => found.act = found.act.max(*act),
            Happening::Passive { id, taken } if id.starts_with("Ascendancy") => {
                if *taken {
                    nodes.insert(id);
                } else {
                    nodes.remove(id);
                }
                // Points come in pairs, and one may still be unspent.
                let earned = (nodes.len() as u32).next_multiple_of(2).min(8);
                found.points = found.points.max(earned);
            }
            _ => {}
        }
    }
    found
}

/// Whether only one reward reads like this.
fn is_unique(text: &str) -> bool {
    let all = Campaign::embedded().rewards.iter();
    all.filter(|r| r.log.iter().any(|l| l == text)).count() == 1
}

impl Progress {
    /// Takes over what the log tells and did not tell before. True if there
    /// was any.
    pub fn learn(&mut self, found: &Found) -> bool {
        let known = &mut self.from_log;
        let new: Vec<_> = found.rewards.difference(&known.rewards).cloned().collect();
        let more = found.points > known.points;
        if more {
            known.points = found.points;
            self.points = Some(self.points.unwrap_or(0).max(found.points));
        }
        let facts = (known.act, known.chosen.clone());
        known.act = known.act.max(found.act);
        known.chosen.extend(found.chosen.clone());
        let more = more || facts != (known.act, known.chosen.clone());
        known.rewards.extend(new.iter().cloned());
        self.rewards.extend(new.iter().cloned());
        more || !new.is_empty()
    }

    /// Drops what this version does not know.
    pub fn checked(mut self) -> Self {
        let data = Campaign::embedded();
        self.rewards
            .retain(|id| data.rewards.iter().any(|r| r.id == *id));
        self.points = self
            .points
            .filter(|p| *p == 0 || data.ascents.iter().any(|a| a.points == *p));
        self.endgame = self
            .endgame
            .filter(|id| Endgame::embedded().steps.iter().any(|s| s.id == *id));
        self
    }
}

/// Passive points from quests at this level: the ones the character has, and
/// the ones that are not ticked although their area lies behind.
pub fn passive_points(level: u32, progress: &Progress) -> (u32, u32) {
    let (mut got, mut left) = (0, 0);
    for r in &Campaign::embedded().rewards {
        let points = r.reward.strip_prefix("무기 세트 패시브 스킬 포인트 +");
        let points = points.and_then(|n| n.parse().ok()).unwrap_or(0);
        if progress.rewards.contains(&r.id) {
            got += points;
        } else if r.level < level {
            left += points;
        }
    }
    (got, left)
}

/// The levels at which the acts start, by the level of their areas.
const ACTS: [u32; ENDGAME as usize] = [1, 16, 33, 46, 54, 61, 65];
/// Every act behind the character takes this from the elemental resistances.
const ACT_PENALTY: i32 = -10;

/// What the campaign does to a character's resistances.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FromCampaign {
    /// [`ENDGAME`] after the last one.
    pub act: u32,
    /// The log named the act. Otherwise it is a guess from the level.
    pub act_known: bool,
    /// For elemental resistances. Chaos has none.
    pub penalty: i32,
    pub rewards: Resistances,
    /// Rewards behind the character that are not ticked, and ticked ones of
    /// which the choice is not known. None of them is counted.
    pub left_out: Vec<String>,
}

/// "냉기 저항 +10%" as numbers.
fn resistance(text: &str) -> Option<Resistances> {
    let (element, value) = text.split_once(" 저항 +")?;
    let value = value.strip_suffix('%')?.parse().ok()?;
    let mut out = Resistances::default();
    match element {
        "화염" => out.fire = value,
        "냉기" => out.cold = value,
        "번개" => out.lightning = value,
        "카오스" => out.chaos = value,
        _ => return None,
    }
    Some(out)
}

pub fn resistances(level: u32, progress: &Progress) -> FromCampaign {
    let data = Campaign::embedded();
    let ticked = |r: &&Reward| progress.rewards.contains(&r.id);
    let act_known = progress.from_log.act > 0;
    let act = match act_known {
        true => progress.from_log.act,
        false => ACTS.iter().filter(|from| **from <= level).count() as u32,
    };
    // A ticked reward proves that the character was there.
    let been = data.rewards.iter().filter(ticked).map(|r| r.act).max();
    let act = act.max(been.unwrap_or(1));
    let mut out = FromCampaign {
        act,
        act_known,
        penalty: ACT_PENALTY * (act as i32 - 1),
        ..FromCampaign::default()
    };
    for r in &data.rewards {
        let Some(offered) = r.log.iter().find(|text| resistance(text).is_some()) else {
            continue;
        };
        let taken = match progress.from_log.chosen.get(&r.id) {
            _ if !ticked(&r) => None,
            Some(chosen) => Some(chosen),
            None if r.choices.is_empty() => Some(offered),
            None => None,
        };
        match taken {
            Some(text) => {
                let gained = resistance(text).unwrap_or_default();
                out.rewards.fire += gained.fire;
                out.rewards.cold += gained.cold;
                out.rewards.lightning += gained.lightning;
                out.rewards.chaos += gained.chaos;
            }
            None if ticked(&r) || r.level < level => out.left_out.push(offered.clone()),
            None => {}
        }
    }
    out
}

const NAMED: usize = 3;

/// What to bring up on the home page at this level.
pub fn steps(level: u32, progress: &Progress) -> Vec<Step> {
    let data = Campaign::embedded();
    // An area of the character's own level may still lie ahead.
    let left: Vec<_> = data
        .rewards
        .iter()
        .filter(|r| r.level < level && !progress.rewards.contains(&r.id))
        .collect();
    // Everything looks missed until the player has been through the list once.
    let unasked = progress.rewards.is_empty();
    let mut steps = Vec::new();
    if unasked && !left.is_empty() {
        let mut details = vec![format!(
            "{level}레벨까지 받을 수 있는 보상이 {}개 있습니다. 표시해 두면 남은 것만 알려 드립니다.",
            left.len()
        )];
        if progress.points.is_none() {
            details.push("전직 포인트도 선택하면 다음 시련을 안내합니다.".to_owned());
        }
        steps.push(Step {
            kind: StepKind::Rewards,
            text: "받은 퀘스트 보상 표시하기".to_owned(),
            details,
            urgency: 0.75,
        });
    } else if !left.is_empty() {
        let mut details: Vec<_> = left
            .iter()
            .take(NAMED)
            .map(|r| format!("{}막 {}: {}", r.act, r.area, gain(r)))
            .collect();
        if left.len() > NAMED {
            details.push(format!("그 밖에 {}개", left.len() - NAMED));
        }
        steps.push(Step {
            kind: StepKind::Rewards,
            text: format!("아직 받지 않은 퀘스트 보상 {}개", left.len()),
            details,
            urgency: 1.0,
        });
    }
    if let Some(points) = progress.points
        && let Some(next) = data.next_ascent(points)
        && next.level <= level
    {
        let routes = next.routes.iter();
        steps.push(Step {
            kind: StepKind::Trial,
            text: format!("전직 포인트 {}점까지 올리기", next.points),
            details: routes
                .map(|r| format!("{}: {} (시련 수 {})", r.trial, r.ticket, r.count))
                .collect(),
            urgency: 0.95,
        });
    }
    if level >= ACTS[ENDGAME as usize - 1]
        && let Some(next) = Endgame::embedded().next(progress.endgame.as_deref())
    {
        let (text, details) = match progress.endgame {
            Some(_) => (next.goal.clone(), next.how.clone()),
            None => (
                "엔드게임을 어디까지 했는지 표시하기".to_owned(),
                vec!["표시해 두면 다음에 할 일을 알려 드립니다.".to_owned()],
            ),
        };
        steps.push(Step {
            kind: StepKind::Endgame,
            text,
            details,
            urgency: 0.9,
        });
    }
    steps
}

fn gain(r: &Reward) -> String {
    if r.choices.is_empty() {
        r.reward.clone()
    } else {
        // What follows a colon only explains the choice.
        let names = r.choices.iter().map(|c| c.split(':').next().unwrap_or(c));
        let names: Vec<_> = names.collect();
        format!("{} ({})", r.reward, names.join(" / "))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trial {
    Sekhemas,
    Chaos,
}

/// The advice for an item that opens a trial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// Whether it gives the next points. `None` if that cannot be told.
    pub useful: Option<bool>,
    pub label: String,
    pub reasons: Vec<String>,
}

/// Reads a trial's entry item. `None` for every other item.
pub fn ticket(item: &Item, points: Option<u32>) -> Option<Verdict> {
    let trial = match item.base.as_str() {
        "진 바리야" | "발바라의 바리야" | "Djinn Barya" | "Balbala's Barya" => {
            Trial::Sekhemas
        }
        "새겨진 결전"
        | "키메랄 새겨진 결전"
        | "Inscribed Ultimatum"
        | "Chimeral Inscribed Ultimatum" => Trial::Chaos,
        _ => return None,
    };
    let area = number(&item.raw, &["지역 레벨", "Area Level"]);
    let count = number(&item.raw, &["시련 수", "시련 횟수", "Number of Trials"])
        .or_else(|| area.map(|level| count_at(trial, level)));
    let name = match trial {
        Trial::Sekhemas => "세케마의 시련",
        Trial::Chaos => "혼돈의 시련",
    };
    let verdict = |useful, label: &str, reasons| {
        Some(Verdict {
            useful,
            label: label.to_owned(),
            reasons,
        })
    };

    let Some(count) = count else {
        let reason = format!("{name} 입장 아이템이지만 시련 수를 읽지 못했습니다");
        return verdict(None, "시련 입장 아이템", vec![reason]);
    };
    let unit = if trial == Trial::Sekhemas {
        "층"
    } else {
        "개"
    };
    let mut reasons = vec![match area {
        Some(level) => format!("{name} {count}{unit}, 지역 레벨 {level}"),
        None => format!("{name} {count}{unit}"),
    }];
    let Some(points) = points else {
        reasons.push("가이드에서 전직 포인트를 선택하면 쓸모를 알려 드립니다".to_owned());
        return verdict(None, "시련 입장 아이템", reasons);
    };
    let Some(next) = Campaign::embedded().next_ascent(points) else {
        reasons.push("전직 포인트 8점을 이미 모두 얻었습니다".to_owned());
        return verdict(Some(false), "전직에는 필요 없음", reasons);
    };
    let Some(route) = next.routes.iter().find(|r| r.trial == name) else {
        // Only the first ascent has a single route.
        let ticket = &next.routes[0].ticket;
        reasons.push(format!("첫 전직은 {ticket}로 먼저 하는 것을 추천합니다"));
        return verdict(None, "시련 입장 아이템", reasons);
    };
    if count < route.count {
        reasons.push(format!(
            "전직 포인트 {}점을 얻으려면 시련 수 {}이 필요합니다",
            next.points, route.count
        ));
        return verdict(Some(false), "다음 전직에는 부족함", reasons);
    }
    reasons.push(format!("전직 포인트 {}점을 얻을 수 있습니다", next.points));
    if next.points == 8 {
        reasons.push(match trial {
            Trial::Sekhemas => "4층의 시간의 자로크까지 처치해야 합니다".to_owned(),
            Trial::Chaos => {
                "비겁한, 치명적인, 승리의 운명을 모아 시련의 대가를 처치해야 합니다".to_owned()
            }
        });
    }
    verdict(Some(true), "다음 전직에 사용", reasons)
}

/// How many trials the game puts on an item of this area level.
fn count_at(trial: Trial, level: u32) -> u32 {
    match (trial, level) {
        (Trial::Sekhemas, 75..) => 4,
        (Trial::Sekhemas, 60..) => 3,
        (Trial::Sekhemas, 45..) => 2,
        (Trial::Sekhemas, _) => 1,
        (Trial::Chaos, 75..) => 10,
        (Trial::Chaos, 60..) => 7,
        (Trial::Chaos, _) => 4,
    }
}

/// The number in a "label: number" line.
fn number(raw: &str, labels: &[&str]) -> Option<u32> {
    raw.lines().find_map(|line| {
        let (label, value) = line.split_once(':')?;
        labels.contains(&label.trim()).then_some(())?;
        let digits: String = value
            .trim()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    })
}
