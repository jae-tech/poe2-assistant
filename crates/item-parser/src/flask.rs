//! The sentences that flasks and charms have in place of `label: number`.

use crate::lines::number;
use domain::{Flask, is_charge_state};
use regex::Regex;
use std::sync::LazyLock;

static SENTENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)^(?:
        (?P<s1>N)초\ 동안\ (?P<a1>N)\ (?:생명력|마나)\ 회복
        | Recovers\ (?P<a2>N)\ (?:Life|Mana)\ over\ (?P<s2>N)\ Seconds?
        | (?P<s3>N)초\ 지속
        | Lasts\ (?P<s4>N)\ Seconds?
        | 사용\ 시\ 충전\ (?P<c1>N)\ 중\ (?P<u1>N)\ 소모
        | Consumes\ (?P<u2>N)\ of\ (?P<c2>N)\ Charges?\ on\ use
        )$"
        .replace('N', r"[\d,.]+")
        .as_str(),
    )
    .expect("valid pattern")
});

/// How to use it, which the game writes on every one.
const MANUAL: [&str; 4] = [
    "마시려면 우클릭하십시오.",
    "조건이 충족되면 자동으로 사용됩니다.",
    "Right click to drink.",
    "Used automatically when condition is met.",
];

/// Whether the section is the one with the numbers.
pub fn is_printed(section: &[&str]) -> bool {
    let plain = section.iter().map(|l| without_marks(l));
    plain.into_iter().any(|l| SENTENCE.is_match(&l))
}

/// Returns false when the line says nothing about charges, amount or time.
pub fn read(flask: &mut Flask, line: &str) -> bool {
    if is_charge_state(line) || MANUAL.iter().any(|m| line.starts_with(m)) {
        return true;
    }
    let line = without_marks(line);
    let Some(found) = SENTENCE.captures(&line) else {
        return false;
    };
    let first = |names: &[&str]| {
        let found = names.iter().find_map(|n| found.name(n));
        found.and_then(|m| number(m.as_str()))
    };
    flask.amount = first(&["a1", "a2"]).or(flask.amount);
    flask.seconds = first(&["s1", "s2", "s3", "s4"]).or(flask.seconds);
    flask.used = first(&["u1", "u2"]).or(flask.used);
    flask.capacity = first(&["c1", "c2"]).or(flask.capacity);
    true
}

/// The game marks numbers that a modifier has changed.
fn without_marks(line: &str) -> String {
    line.replace(" (augmented)", "").replace("(augmented)", "")
}
