use std::iter::Peekable;
use std::str::Chars;

/// Far more than any filter needs.
const MAX_SIZE: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FilterError {
    #[error("아이템 필터 파일이 아닙니다. 확장자가 .filter인 파일을 선택하세요.")]
    NotAFilter,
    #[error("파일이 너무 큽니다.")]
    TooLarge,
    #[error("다른 필터를 불러오는(Import) 필터는 지원하지 않습니다.")]
    Import,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// `==`: the whole name for names.
    Exact,
    /// `=` or nothing: a part of a name is enough.
    Equal,
    Not,
    Less,
    AtMost,
    More,
    AtLeast,
}

impl Op {
    fn read(word: &str) -> Option<(Self, &str)> {
        // The longer ones first.
        let all = [
            ("==", Self::Exact),
            ("!=", Self::Not),
            ("<=", Self::AtMost),
            (">=", Self::AtLeast),
            ("=", Self::Equal),
            ("!", Self::Not),
            ("<", Self::Less),
            (">", Self::More),
        ];
        all.into_iter()
            .find_map(|(sign, op)| Some((op, word.strip_prefix(sign)?)))
    }

    pub fn holds(self, left: f64, right: f64) -> bool {
        match self {
            Self::Exact | Self::Equal => left == right,
            Self::Not => left != right,
            Self::Less => left < right,
            Self::AtMost => left <= right,
            Self::More => left > right,
            Self::AtLeast => left >= right,
        }
    }
}

#[derive(Debug)]
pub struct Condition {
    pub key: String,
    pub op: Op,
    /// The number glued to the operator: `HasExplicitMod >=2 "a" "b"`.
    pub count: Option<f64>,
    pub values: Vec<String>,
}

#[derive(Debug)]
pub struct Block {
    pub show: bool,
    pub conditions: Vec<Condition>,
    /// Beam, icon and sound: turned on, turned off or left as they were.
    pub signals: [Option<bool>; 3],
    pub goes_on: bool,
    pub group: Group,
}

/// NeverSink's own note of what a rule is about. Filters made from it on
/// FilterBlade keep the notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// The filter does not say.
    Unnamed,
    /// Rare equipment whose base is this good, 1 being the best.
    RareBase(u8),
    Named,
}

impl Group {
    fn read(line: &str) -> Self {
        let after = |start: &str| line.split_once(start)?.1.split([' ', '\t']).next();
        let (Some(kind), Some(tier)) = (after("$type->"), after("$tier->")) else {
            return Self::Unnamed;
        };
        let digits = tier.strip_prefix('t').map(|t| t.split('_').next());
        match digits.flatten().and_then(|t| t.parse().ok()) {
            Some(n) if kind.split("->").next() == Some("rr") => Self::RareBase(n),
            _ => Self::Named,
        }
    }
}

pub fn blocks(text: &str) -> Result<Vec<Block>, FilterError> {
    if text.len() > MAX_SIZE {
        return Err(FilterError::TooLarge);
    }
    let mut blocks: Vec<Block> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let mut words = words(line).into_iter();
        let Some(key) = words.next() else { continue };
        let values: Vec<String> = words.collect();
        if key == "Import" {
            return Err(FilterError::Import);
        }
        if matches!(&*key, "Show" | "Hide" | "Minimal") {
            blocks.push(Block {
                show: key != "Hide",
                conditions: Vec::new(),
                signals: [None; 3],
                goes_on: false,
                group: Group::read(line),
            });
            continue;
        }
        let Some(block) = blocks.last_mut() else {
            return Err(FilterError::NotAFilter);
        };
        let first = values.first().map_or("", String::as_str);
        match &*key {
            "Continue" => block.goes_on = true,
            "PlayEffect" => block.signals[0] = Some(first != "None"),
            "MinimapIcon" => block.signals[1] = Some(first != "-1"),
            "PlayAlertSound"
            | "PlayAlertSoundPositional"
            | "CustomAlertSound"
            | "CustomAlertSoundOptional" => {
                block.signals[2] = Some(!matches!(first, "None" | "-1"));
            }
            "DisableDropSound" | "EnableDropSound" => {}
            "DisableDropSoundIfAlertSound" | "EnableDropSoundIfAlertSound" => {}
            _ if key.starts_with("Set") => {}
            _ => block.conditions.push(condition(key, values)),
        }
    }
    match blocks.is_empty() {
        true => Err(FilterError::NotAFilter),
        false => Ok(blocks),
    }
}

fn condition(key: String, mut values: Vec<String>) -> Condition {
    let (mut op, mut count) = (Op::Equal, None);
    if let Some((found, rest)) = values.first().and_then(|v| Op::read(v)) {
        op = found;
        let rest = rest.to_owned();
        values.remove(0);
        // `>=65` is the same as `>= 65`, but a number before names counts them.
        match rest.parse() {
            Ok(n) if !values.is_empty() => count = Some(n),
            _ if !rest.is_empty() => values.insert(0, rest),
            _ => {}
        }
    }
    Condition {
        key,
        op,
        count,
        values,
    }
}

/// The words of a line up to its comment. Quotes hold a name together.
fn words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut chars = line.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        match chars.peek() {
            None | Some('#') => return words,
            Some('"') => {
                chars.next();
                words.push(until(&mut chars, |c| c == '"'));
                chars.next();
            }
            Some(_) => words.push(until(&mut chars, |c| {
                c.is_whitespace() || c == '"' || c == '#'
            })),
        }
    }
}

fn until(chars: &mut Peekable<Chars>, end: impl Fn(char) -> bool) -> String {
    let mut word = String::new();
    while let Some(c) = chars.next_if(|c| !end(*c)) {
        word.push(c);
    }
    word
}
