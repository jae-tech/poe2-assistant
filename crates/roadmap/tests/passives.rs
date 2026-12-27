use build_file::{BuildFile, BuildPassive};
use game_log::Happening::{self, Level};
use roadmap::{Taken, compare};
use std::collections::BTreeSet;

fn build() -> Vec<BuildPassive> {
    let file = r#"{"passives": [
        {"id": "a", "level_interval": [2, 100]},
        {"id": "old", "level_interval": [2, 20]},
        {"id": "d", "level_interval": [9, 100]},
        {"id": "b", "level_interval": [3, 100], "additional_text": "<b>{힘}"},
        {"id": "c", "level_interval": [4, 100]},
        {"id": "AscendancyX1", "level_interval": [2, 100]},
        {"id": "AscendancyX2", "level_interval": [2, 100]}
    ]}"#;
    BuildFile::parse(file).unwrap().passives()
}

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

/// Missing, next, extra.
fn compared(taken: &[&str]) -> [String; 3] {
    compared_with(taken, 0)
}

fn compared_with(taken: &[&str], surplus: u32) -> [String; 3] {
    let (build, taken) = (build(), set(taken));
    let out = compare(&build, &taken, 30, surplus);
    let ids = |list: &[&BuildPassive]| {
        let ids: Vec<_> = list.iter().map(|p| p.id.as_str()).collect();
        ids.join(" ")
    };
    [ids(&out.missing), ids(&out.next), out.extra.join(" ")]
}

#[test]
fn following_the_build_misses_nothing_whatever_its_levels_say() {
    let nothing_missing = ["", "c d AscendancyX1 AscendancyX2", ""];
    assert_eq!(compared(&["a", "b"]), nothing_missing);
}

#[test]
fn another_order_than_the_builds_misses_nothing() {
    assert_eq!(
        compared(&["d", "c", "AscendancyX2"]),
        ["", "a b AscendancyX1", ""]
    );
}

#[test]
fn a_skipped_passive_is_missing_and_a_strange_one_is_extra() {
    assert_eq!(
        compared(&["a", "c", "x"]),
        ["b", "d AscendancyX1 AscendancyX2", "x"]
    );
    // What the build has dropped by this level counts as strange, too.
    assert_eq!(compared(&["old"])[2], "old");
}

#[test]
fn passives_beyond_the_points_make_none_missing() {
    let taken = ["a", "x", "y"];
    assert_eq!(compared_with(&taken, 0)[0], "b c");
    assert_eq!(compared_with(&taken, 1)[0], "b");
    assert_eq!(compared_with(&taken, 2)[0], "");
}

#[test]
fn ascendancy_passives_are_counted_apart() {
    let [missing, next, _] = compared(&["a", "AscendancyY"]);
    assert_eq!(
        (missing.as_str(), next.as_str()),
        ("AscendancyX1", "b c d AscendancyX2")
    );
}

fn took(id: &str) -> Happening {
    Happening::Passive {
        id: id.into(),
        taken: true,
    }
}

fn gave_back(id: &str) -> Happening {
    Happening::Passive {
        id: id.into(),
        taken: false,
    }
}

#[test]
fn hearing_the_same_log_again_changes_nothing() {
    let history = [Level(2), took("a"), Level(3), took("b"), gave_back("a")];
    let mut taken = Taken::default();
    assert!(taken.learn(&history));
    assert_eq!((taken.ids.clone(), taken.since), (set(&["b"]), Some(2)));
    assert!(!taken.learn(&history));
    // The log was emptied, and the character went on.
    assert!(taken.learn(&[Level(4), took("c")]));
    assert_eq!(
        (taken.ids.clone(), taken.since),
        (set(&["b", "c"]), Some(2))
    );
    // Somebody new took the name.
    taken.learn(&[Level(2), took("z")]);
    assert_eq!(taken.ids, set(&["z"]));
}

#[test]
fn a_log_with_gaps_is_not_taken_for_all_passives() {
    let mut late = Taken::default();
    late.learn(&[Level(30), took("a")]);
    assert_eq!(late.unspent(2), None);

    let mut whole = Taken::default();
    whole.learn(&[Level(2)]);
    assert_eq!(whole.unspent(1), None, "no passive line at all");
    whole.learn(&[took("a"), took("AscendancyX1")]);
    assert_eq!(whole.unspent(3), Some(2));
    // Weapon sets can use more than was counted.
    assert_eq!(whole.unspent(0), Some(0));
    assert_eq!((whole.surplus(0), whole.surplus(3)), (1, 0));
    assert_eq!(whole.unspent(50), None);
}
