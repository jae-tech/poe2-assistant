//! Reading single lines: numbers, roll ranges and modifier headers.

use crate::words::Words;
use domain::*;
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// A number with an optional roll range: `+84(80-89)`, `6.87(6-6.9)`,
/// `-10(-15--10)`. A leading sign only counts at the start of a word, so the
/// dash in `23-80` is not a minus.
static ROLL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?P<sign>^[+-]|(?P<gap>\s)[+-])?(?P<value>\d[\d,]*(?:\.\d+)?)(?:\((?P<a>-?\d+(?:\.\d+)?)-(?P<b>-?\d+(?:\.\d+)?)\))?",
    )
    .expect("valid pattern")
});
static RANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d[\d,]*(?:\.\d+)?)-(\d[\d,]*(?:\.\d+)?)").expect("valid pattern")
});
static TIER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((?:Tier|등급): (\d+)\)").expect("valid pattern"));
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""([^"]*)""#).expect("valid pattern"));

/// A line that a jewel adds to the passives in its radius.
static IN_RADIUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:반경 내 (?P<ko>소형|주요) 패시브 스킬이 (?:추가로 )?(?P<a>.+?)(?:도)? 부여|(?P<en>Small|Notable) Passive Skills in Radius also grant (?P<b>.+))$",
    )
    .expect("valid pattern")
});

/// The passives the line is for, and what each of them gets.
fn in_radius(body: &str) -> Option<(PassiveKind, &str)> {
    let c = IN_RADIUS.captures(body)?;
    let kind = match c.name("ko").or(c.name("en"))?.as_str() {
        "소형" | "Small" => PassiveKind::Small,
        _ => PassiveKind::Notable,
    };
    Some((kind, c.name("a").or(c.name("b"))?.as_str()))
}

pub fn number(text: &str) -> Option<f64> {
    text.replace(',', "").parse().ok()
}

pub fn first_number(text: &str) -> Option<f64> {
    let caps = ROLL.captures(text)?;
    let negative = caps.name("sign").is_some_and(|s| s.as_str().ends_with('-'));
    number(&caps["value"]).map(|n| if negative { -n } else { n })
}

pub fn damage_ranges(text: &str) -> Vec<DamageRange> {
    RANGE
        .captures_iter(text)
        .filter_map(|c| {
            Some(DamageRange {
                min: number(&c[1])?,
                max: number(&c[2])?,
            })
        })
        .collect()
}

/// `{ Prefix Modifier "Stout" (Tier: 4) — Life }`
pub fn modifier_header(line: &str, words: &Words) -> Option<Mod> {
    let inner = line.strip_prefix('{')?.strip_suffix('}')?.trim();
    // The tags after the dash repeat the modifier type's words.
    let kind = inner.split(" — ").next().unwrap_or(inner);
    let without_name = NAME.replace(kind, "");
    let kind_words = words.modifier_kind(&without_name);
    Some(Mod {
        origin: kind_words.origin.unwrap_or(ModOrigin::Unspecified),
        name: NAME.captures(kind).map(|c| c[1].to_owned()),
        tier: TIER.captures(kind).and_then(|c| c[1].parse().ok()),
        fractured: kind_words.fractured,
        desecrated: kind_words.desecrated,
        crafted: kind_words.crafted,
        lines: Vec::new(),
    })
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Marks {
    pub origin: Option<ModOrigin>,
    pub fractured: bool,
    pub desecrated: bool,
    pub crafted: bool,
}

pub fn mod_line(raw: &str, locale: Locale, class: ItemClass) -> (ModLine, Marks) {
    let (body, marks) = strip_marks(raw);
    let body = [" — 변경이 불가능한 값", " — Unscalable Value"]
        .iter()
        .find_map(|s| body.strip_suffix(s))
        .unwrap_or(body)
        .trim_end();

    let whole = body;
    let radius = in_radius(body).filter(|_| class == ItemClass::Jewel);
    let (per_passive, body) = radius.map_or((None, body), |(kind, line)| (Some(kind), line));

    let mut values = Vec::new();
    let template = ROLL.replace_all(body, |c: &Captures| {
        let all = c.get(0).expect("the whole match");
        let after = &body[all.end()..];
        // "1초마다" (every second) and "1회당" (per use) are wording, not rolls.
        if after.starts_with("초마다") || after.starts_with("회당") {
            return all.as_str().to_owned();
        }
        let negative = c.name("sign").is_some_and(|s| s.as_str().ends_with('-'));
        let value = number(&c["value"]).unwrap_or(0.0);
        let bound = |k| c.name(k).and_then(|m| number(m.as_str()));
        let (min, max) = match (bound("a"), bound("b")) {
            (Some(a), Some(b)) => (Some(a.min(b)), Some(a.max(b))),
            _ => (None, None),
        };
        values.push(RolledValue {
            value: if negative { -value } else { value },
            min,
            max,
        });
        format!("{}#", c.name("gap").map_or("", |g| g.as_str()))
    });
    let text = ROLL.replace_all(whole, |c: &Captures| {
        format!(
            "{}{}",
            c.name("sign").map_or("", |s| s.as_str()),
            &c["value"]
        )
    });

    // Another number in the wording makes it another modifier.
    let found = crate::catalog().find(locale, &template).filter(|m| {
        m.fixed
            .iter()
            .all(|f| values.get(f.place).is_some_and(|v| v.value == f.number))
    });
    for f in found.iter().flat_map(|m| m.fixed).rev() {
        values.remove(f.place);
    }
    if found.is_some_and(|m| m.negated) {
        for v in &mut values {
            v.value = -v.value;
            (v.min, v.max) = (v.max.map(|n| -n), v.min.map(|n| -n));
        }
    }
    let line = ModLine {
        raw: raw.to_owned(),
        text: text.into_owned(),
        stat: found.map(|m| m.stat.id.clone()),
        values,
        local: found.is_some_and(|m| m.stat.is_local_on(class)),
        per_passive,
    };
    (line, marks)
}

/// Removes trailing markers such as `(rune)` and reports them.
fn strip_marks(raw: &str) -> (&str, Marks) {
    let mut marks = Marks::default();
    let mut body = raw.trim_end();
    while let Some((rest, mark)) = body.strip_suffix(')').and_then(|b| b.rsplit_once(" (")) {
        match mark {
            "implicit" => marks.origin = Some(ModOrigin::Implicit),
            "rune" => marks.origin = Some(ModOrigin::Rune),
            "enchant" => marks.origin = Some(ModOrigin::Enchant),
            "fractured" => marks.fractured = true,
            "desecrated" => marks.desecrated = true,
            "crafted" => marks.crafted = true,
            _ => break,
        }
        body = rest.trim_end();
    }
    (body, marks)
}
