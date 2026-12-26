use campaign::*;
use game_log::Happening;
use roadmap::StepKind;
use std::collections::BTreeSet;

fn having(points: Option<u32>, rewards: &[&str]) -> Progress {
    Progress {
        rewards: rewards.iter().map(|r| r.to_string()).collect(),
        points,
        ..Default::default()
    }
}

fn all_up_to(level: u32) -> Vec<&'static str> {
    let all = Campaign::embedded().rewards.iter();
    all.filter(|r| r.level < level)
        .map(|r| r.id.as_str())
        .collect()
}

#[test]
fn the_data_is_in_order_and_adds_up() {
    let data = Campaign::embedded();
    let ids: BTreeSet<_> = data.rewards.iter().map(|r| &r.id).collect();
    assert_eq!(ids.len(), data.rewards.len());
    assert!(data.rewards.is_sorted_by_key(|r| (r.act, r.level)));
    let total = |what: &str| -> u32 {
        let gains = data
            .rewards
            .iter()
            .filter_map(|r| r.reward.strip_prefix(what));
        gains.map(|n| n.parse::<u32>().unwrap()).sum()
    };
    // The totals public lists agree on.
    assert_eq!(total("무기 세트 패시브 스킬 포인트 +"), 24);
    assert_eq!(total("정신력 +"), 100);
    let points: Vec<_> = data.ascents.iter().map(|a| a.points).collect();
    assert_eq!(points, [2, 4, 6, 8]);
}

#[test]
fn asks_once_before_calling_anything_missed() {
    let steps = steps(50, &Progress::default());
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].text, "받은 퀘스트 보상 표시하기");
}

#[test]
fn names_only_what_lies_behind_the_character() {
    let mut done = all_up_to(50);
    assert!(steps(50, &having(None, &done)).is_empty());
    done.retain(|id| *id != "a1-mists");
    let missed = steps(50, &having(None, &done));
    assert_eq!(missed[0].text, "아직 받지 않은 퀘스트 보상 1개");
    assert_eq!(missed[0].details, ["1막 프레이쏜: 정신력 +30"]);
}

#[test]
fn the_next_trial_waits_for_its_level() {
    let done = all_up_to(100);
    assert!(steps(50, &having(Some(4), &done)).is_empty());
    let at_60 = steps(60, &having(Some(4), &done));
    assert_eq!(at_60[0].kind, StepKind::Trial);
    assert_eq!(at_60[0].text, "전직 포인트 6점까지 올리기");
    let late = steps(50, &having(Some(2), &done));
    assert_eq!(late[0].text, "전직 포인트 4점까지 올리기");
    assert!(steps(64, &having(Some(8), &done)).is_empty());
}

#[test]
fn unknown_progress_is_dropped() {
    let p = having(Some(3), &["a1-beira", "gone"]).checked();
    assert_eq!(p, having(None, &["a1-beira"]));
}

fn read(name: &str, lines: &str, points: Option<u32>) -> Option<Verdict> {
    let raw = format!(
        "아이템 종류: 시련 주화\n아이템 희귀도: 화폐\n{name}\n--------\n{lines}\n--------\n아이템 레벨: 79"
    );
    ticket(&item_parser::parse(&raw).unwrap(), points)
}

#[test]
fn an_entry_item_is_held_against_the_next_ascent() {
    let barya = |lines, points| read("진 바리야", lines, Some(points)).unwrap().useful;
    assert_eq!(barya("지역 레벨: 62\n시련 수: 3", 4), Some(true));
    assert_eq!(barya("지역 레벨: 62\n시련 수: 3", 6), Some(false));
    assert_eq!(barya("지역 레벨: 76", 6), Some(true));
    assert_eq!(barya("지역 레벨: 76", 8), Some(false));
    let ultimatum = |lines| read("새겨진 결전", lines, Some(4)).unwrap().useful;
    assert_eq!(ultimatum("지역 레벨: 66"), Some(false));
    assert_eq!(ultimatum("지역 레벨: 75"), Some(true));
    // What the item shows wins over what its level suggests.
    assert_eq!(ultimatum("지역 레벨: 66\n시련 수: 10"), Some(true));
}

#[test]
fn it_says_so_when_something_is_missing() {
    assert_eq!(read("진 바리야", "?", Some(4)).unwrap().useful, None);
    assert_eq!(read("진 바리야", "시련 수: 3", None).unwrap().useful, None);
    assert_eq!(
        read("새겨진 결전", "시련 수: 4", Some(0)).unwrap().useful,
        None
    );
    assert_eq!(read("세공사의 프리즘", "시련 수: 3", Some(4)), None);
}

#[test]
fn the_english_client_works_too() {
    let raw = "Item Class: Trial Coins\nRarity: Currency\nDjinn Barya\n--------\nArea Level: 75\nNumber of Trials: 4\n--------\nItem Level: 75";
    let verdict = ticket(&item_parser::parse(raw).unwrap(), Some(6)).unwrap();
    assert_eq!(verdict.useful, Some(true));
}

fn area(name: &str) -> Happening {
    Happening::Area(name.into())
}

fn reward(text: &str) -> Happening {
    Happening::Reward(text.into())
}

fn points() -> Happening {
    reward("무기 세트 패시브 스킬 포인트 +2")
}

fn ids(history: &[Happening]) -> Vec<String> {
    found(history).rewards.into_iter().collect()
}

#[test]
fn a_reward_that_reads_like_no_other_needs_no_area() {
    let history = [
        reward("냉기 저항 +10%"),
        reward("민첩 +5"),
        reward("정신력 +40"),
    ];
    assert_eq!(ids(&history), ["a1-beira", "a4-tawhoa", "a5-blight"]);
    assert!(ids(&[reward("정신력 +10")]).is_empty());
}

#[test]
fn rewards_that_read_the_same_go_by_the_area_visited_last() {
    // The lute is handed in at the camp.
    let history = [
        area("사냥터"),
        points(),
        area("오검 농지"),
        area("클리어펠 야영지"),
        points(),
        area("프레이쏜"),
        reward("정신력 +30"),
    ];
    assert_eq!(ids(&history), ["a1-crowbell", "a1-lute", "a1-mists"]);
    let by_level = [Happening::Made { act: 3, level: 40 }, reward("정신력 +30")];
    assert_eq!(ids(&by_level), ["a3-ignagduk"]);
    // Rather nothing than a guess.
    assert!(ids(&[area("클리어펠"), points()]).is_empty());
}

#[test]
fn ascendancy_passives_tell_the_points() {
    let node = |id: &str, taken| Happening::Passive {
        id: format!("Ascendancy{id}"),
        taken,
    };
    let history = [node("A", true), node("B", true), node("C", true)];
    assert_eq!(found(&history).points, 4);
    let swapped = [node("A", true), node("A", false), node("B", true)];
    assert_eq!(found(&swapped).points, 2);
    let ordinary = Happening::Passive {
        id: "strength34".into(),
        taken: true,
    };
    assert_eq!(found(&[ordinary]).points, 0);
}

#[test]
fn the_player_can_correct_what_the_log_said() {
    let mut p = Progress::default();
    let mut log = found(&[reward("냉기 저항 +10%")]);
    assert!(p.learn(&log));
    assert!(p.rewards.remove("a1-beira"));
    assert!(!p.learn(&log));
    assert!(p.rewards.is_empty());
    log.points = 4;
    assert!(p.learn(&log));
    assert_eq!(p.points, Some(4));
}

#[test]
fn every_reward_can_be_found_in_the_log() {
    let all = &Campaign::embedded().rewards;
    let history: Vec<_> = all
        .iter()
        .flat_map(|r| [area(&r.area), reward(&r.log[0])])
        .collect();
    assert_eq!(found(&history).rewards.len(), all.len());
}

#[test]
fn passive_points_come_from_ticked_quests() {
    let mut p = Progress::default();
    assert_eq!(passive_points(100, &p), (0, 24));
    p.rewards.insert("a1-crowbell".into());
    p.rewards.insert("a1-beira".into());
    assert_eq!(passive_points(100, &p), (2, 22));
    // Its area may still lie ahead.
    assert_eq!(passive_points(12, &p), (2, 0));
}

#[test]
fn passives_taken_on_the_way_do_not_hide_the_area_of_a_reward() {
    let passive = |n: usize| Happening::Passive {
        id: format!("p{n}"),
        taken: true,
    };
    let mut history = vec![Happening::Area("사냥터".into())];
    history.extend((0..60).map(passive));
    history.push(reward("무기 세트 패시브 스킬 포인트 +2"));
    assert!(found(&history).rewards.contains("a1-crowbell"));
}

#[test]
fn every_act_behind_the_character_costs_resistance() {
    let none = Progress::default();
    for (level, act, penalty) in [(1, 1, 0), (16, 2, -10), (60, 5, -40), (90, 7, -60)] {
        let got = resistances(level, &none);
        assert_eq!((got.act, got.penalty), (act, penalty), "{level}");
        assert!(!got.act_known);
    }
    // The log knows better than the level, and a reward proves an act.
    let made = Happening::Made { act: 3, level: 34 };
    let mut p = Progress::default();
    assert!(p.learn(&found(&[made])));
    let got = resistances(60, &p);
    assert_eq!((got.act, got.act_known, got.penalty), (3, true, -20));
    p.rewards.insert("a4-mists".into());
    assert_eq!(resistances(60, &p).act, 4);
}

#[test]
fn resistances_from_quests_count_once_the_character_has_them() {
    let mut p = having(None, &["a1-beira", "a4-tawhoa"]);
    let got = resistances(48, &p);
    assert_eq!((got.rewards.cold, got.rewards.lightning), (10, 0));
    // Not ticked, or ticked without a word about the choice.
    let left = ["번개 저항 +10%", "화염 저항 +10%"];
    let choices = ["번개 저항 +5%", "냉기 저항 +5%", "화염 저항 +5%"];
    assert_eq!(got.left_out, [&left[..], &choices[..]].concat());

    let log = found(&[
        area("죽음의 전당"),
        reward("번개 저항 +5%"),
        reward("힘 +5"),
    ]);
    assert!(p.learn(&log));
    assert!(!p.learn(&log));
    let got = resistances(48, &p);
    assert_eq!((got.rewards.lightning, got.rewards.fire), (5, 0));
    assert!(!got.left_out.contains(&"화염 저항 +5%".to_owned()));
    // The player takes it back.
    p.rewards.remove("a4-tawhoa");
    assert_eq!(resistances(48, &p).rewards.lightning, 0);
}

#[test]
fn the_endgame_goes_on_after_the_last_step_done() {
    let steps_after = |id: Option<&str>| {
        let progress = Progress {
            endgame: id.map(str::to_owned),
            ..having(Some(8), &all_up_to(100))
        };
        steps(72, &progress)
    };
    let guide = Endgame::embedded();
    assert!(guide.steps.is_sorted_by_key(|s| s.tier));
    let ids: BTreeSet<_> = guide.steps.iter().map(|s| &s.id).collect();
    assert_eq!(ids.len(), guide.steps.len());

    let asked = steps_after(None);
    assert_eq!(asked[0].kind, StepKind::Endgame);
    assert_eq!(asked[0].text, "엔드게임을 어디까지 했는지 표시하기");
    let first = &guide.steps[0].id;
    assert_eq!(steps_after(Some(first))[0].text, guide.steps[1].goal);
    let last = &guide.steps.last().unwrap().id;
    assert!(steps_after(Some(last)).is_empty());
}

#[test]
fn an_endgame_step_of_another_version_is_dropped() {
    let progress = Progress {
        endgame: Some("gone".into()),
        ..Default::default()
    };
    assert_eq!(progress.checked().endgame, None);
}
