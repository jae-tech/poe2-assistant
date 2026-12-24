use campaign::{BossGuide, Campaign};
use std::collections::BTreeSet;

#[test]
fn the_bosses_are_in_order_and_complete() {
    let bosses = &BossGuide::embedded().bosses;
    let names: BTreeSet<_> = bosses.iter().map(|b| &b.name).collect();
    assert_eq!(names.len(), bosses.len());
    assert!(bosses.is_sorted_by_key(|b| (b.act, b.level)));
    for b in bosses {
        assert!(!b.phases.is_empty(), "{}", b.name);
        assert!(b.phases.iter().all(|p| !p.attacks.is_empty()), "{}", b.name);
        // Phases are told apart by their names.
        let named = b.phases.iter().filter(|p| p.name.is_some()).count();
        assert!(named + 1 >= b.phases.len(), "{}", b.name);
    }
}

#[test]
fn a_boss_and_its_reward_are_in_the_same_area() {
    let rewards = &Campaign::embedded().rewards;
    for b in &BossGuide::embedded().bosses {
        let Some(id) = &b.reward else { continue };
        let reward = rewards.iter().find(|r| r.id == *id).expect(id);
        assert_eq!((&b.area, b.level), (&reward.area, reward.level));
    }
}
