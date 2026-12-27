//! Finds the player's characters in the log the Kakao client writes, and what
//! the campaign gave them.
//!
//! Only the game's own lines listed in [`Event`] are understood. Every other
//! line, chat included, is dropped as soon as it is read.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::path::PathBuf;

/// A character as its last level-up described it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub name: String,
    /// The word in the log: an ascendancy once there is one, else the class.
    pub class: String,
    pub level: u32,
}

#[derive(Debug, PartialEq)]
enum Event<'a> {
    LevelUp {
        name: &'a str,
        class: &'a str,
        level: u32,
    },
    Death(&'a str),
    /// The game reports this for other players only.
    Neighbour(&'a str),
    /// The client connects to the login server: another character may follow.
    Login,
    /// Something that belongs to a character. Only a reward names it.
    Happened(Option<&'a str>, Happening),
}

/// What comes after the sixth act.
pub const ENDGAME: u32 = 7;
/// The area level of the lowest maps. A hideout that is called a map is lower.
const FIRST_MAP: u32 = 65;

/// What the log tells about one character's way through the campaign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Happening {
    /// Came to an area, by the name the game shows.
    Area(String),
    /// The game made an area of the campaign: the act and the area's level. A
    /// map counts as the act [`ENDGAME`].
    Made {
        act: u32,
        level: u32,
    },
    /// A lasting reward, in the game's words.
    Reward(String),
    /// A passive was taken, or given back. The id is the one build files use.
    Passive {
        id: String,
        taken: bool,
    },
    Level(u32),
}

impl<'a> Event<'a> {
    /// A system message follows the log prefix as `] : text`. A chat line has
    /// its channel mark and sender there, so it cannot pass for one.
    fn read(line: &'a str) -> Option<Self> {
        let (_, message) = line.split_once("] ")?;
        let Some(text) = message.strip_prefix(": ").map(str::trim_end) else {
            return Self::read_client(message.trim_end());
        };
        if let Some(body) = text.strip_suffix("레벨이 되었습니다.") {
            let (who, level) = body.rsplit_once(" 님이 ")?;
            let (name, class) = who.strip_suffix(')')?.split_once('(')?;
            return Some(Self::LevelUp {
                name: character_name(name)?,
                class,
                level: level.parse().ok()?,
            });
        }
        if let Some(name) = text.strip_suffix(" 님이 사망했습니다.") {
            return character_name(name).map(Self::Death);
        }
        if let Some(gained) = text.strip_suffix(" 획득했습니다.") {
            // This one names nobody. A line about plain passive points comes
            // with it, so counting both would count the reward twice.
            if let Some(n) = gained.strip_prefix("무기 세트 패시브 스킬 포인트를 ") {
                let reward = format!("무기 세트 패시브 스킬 포인트 +{n}");
                return Some(Self::Happened(None, Happening::Reward(reward)));
            }
            let (name, what) = gained.split_once(" 님이 ")?;
            let what = what.strip_suffix("을(를)")?;
            let reward = Happening::Reward(shown(what));
            return Some(Self::Happened(Some(character_name(name)?), reward));
        }
        text.strip_suffix(" 님이 지역에 들어왔습니다.")
            .or_else(|| text.strip_suffix(" 님이 지역에서 나갔습니다."))
            .and_then(character_name)
            .map(Self::Neighbour)
    }

    /// Lines of the client itself. They are in English in every language and
    /// have no `: ` in front.
    fn read_client(text: &str) -> Option<Self> {
        if text.starts_with("Async connecting to ") && text.contains("login") {
            return Some(Self::Login);
        }
        let happening = if let Some(area) = text.strip_prefix("[SCENE] Set Source [") {
            let name = area.strip_suffix(']')?;
            // "(null)" and the like while the game is loading.
            if name.is_empty() || name.starts_with('(') {
                return None;
            }
            Happening::Area(name.to_owned())
        } else if let Some(made) = text.strip_prefix("Generating level ") {
            let (level, rest) = made.split_once(" area \"")?;
            let level = level.parse().ok()?;
            if rest.starts_with("Map") && level >= FIRST_MAP {
                return Some(Self::Happened(
                    None,
                    Happening::Made {
                        act: ENDGAME,
                        level,
                    },
                ));
            }
            let (act, place) = rest.strip_prefix('G')?.split_once('_')?;
            // Towns share their level with areas that give something.
            if place.starts_with("town") {
                return None;
            }
            Happening::Made {
                act: act.parse().ok()?,
                level,
            }
        } else {
            let (taken, rest) = match text.strip_prefix("Successfully allocated ") {
                Some(rest) => (true, rest),
                None => (false, text.strip_prefix("Successfully unallocated ")?),
            };
            let (id, _) = rest.strip_prefix("passive skill id: ")?.split_once(',')?;
            Happening::Passive {
                id: id.to_owned(),
                taken,
            }
        };
        Some(Self::Happened(None, happening))
    }
}

/// The text as the game shows it: `[Resistances|냉기] 저항` is "냉기 저항".
fn shown(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, link)) = rest.split_once('[') {
        let Some((link, after)) = link.split_once(']') else {
            break;
        };
        out.push_str(before);
        out.push_str(link.rsplit('|').next().unwrap_or(link));
        rest = after;
    }
    out + rest
}

fn character_name(text: &str) -> Option<&str> {
    (!text.is_empty() && !text.contains([' ', ':', '('])).then_some(text)
}

/// Whether what `next` gives back was there after `history`, and what it takes
/// was not.
fn fits(history: &[Happening], next: &[Happening]) -> bool {
    let mut held = HashSet::new();
    for happening in history {
        match happening {
            Happening::Passive { id, taken: true } => {
                held.insert(id);
            }
            Happening::Passive { id, taken: false } => {
                held.remove(id);
            }
            _ => {}
        }
    }
    next.iter().all(|happening| match happening {
        Happening::Passive { id, taken: true } => held.insert(id),
        Happening::Passive { id, taken: false } => held.remove(id),
        _ => true,
    })
}

pub struct GameLog {
    path: PathBuf,
    /// Everything before this byte has been read.
    read_to: u64,
    /// With the number of the event that mentioned the character last.
    seen: HashMap<String, (Seen, u64)>,
    neighbours: HashSet<String>,
    events: u64,
    /// Who is being played, once a line since the last login has said so.
    playing: Option<String>,
    /// What happened since that login while nobody was named.
    unclaimed: Vec<Happening>,
    histories: HashMap<String, Vec<Happening>>,
    area: Option<String>,
}

impl GameLog {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            read_to: 0,
            seen: HashMap::new(),
            neighbours: HashSet::new(),
            events: 0,
            playing: None,
            unclaimed: Vec::new(),
            histories: HashMap::new(),
            area: None,
        }
    }

    /// The area visited last, by whichever character.
    pub fn area(&self) -> Option<&str> {
        self.area.as_deref()
    }

    /// What happened to each character, the oldest first. Passives nobody was
    /// named for yet are with whom they fit.
    pub fn histories(&self) -> Cow<'_, HashMap<String, Vec<Happening>>> {
        let Some((name, passives)) = self.guess() else {
            return Cow::Borrowed(&self.histories);
        };
        let mut all = self.histories.clone();
        all.entry(name).or_default().extend(passives);
        Cow::Owned(all)
    }

    /// The unclaimed passives and whose they seem to be. Changing passives in a
    /// town and leaving names nobody. Of several characters it is the one played
    /// last that had what was given back and lacked what was taken.
    fn guess(&self) -> Option<(String, Vec<Happening>)> {
        let is_passive = |h: &&Happening| matches!(h, Happening::Passive { .. });
        let passives: Vec<_> = self.unclaimed.iter().filter(is_passive).cloned().collect();
        if passives.is_empty() {
            return None;
        }
        let own = self.histories.iter();
        let own: Vec<_> = own
            .filter(|(name, _)| !self.neighbours.contains(*name))
            .collect();
        let fits = own
            .iter()
            .filter(|(_, history)| own.len() == 1 || fits(history, &passives));
        let (name, _) =
            fits.max_by_key(|(name, _)| self.seen.get(*name).map_or(0, |(_, last)| *last))?;
        Some(((*name).clone(), passives))
    }

    /// A line named the character being played.
    fn plays(&mut self, name: &str) {
        if self.neighbours.contains(name) {
            return;
        }
        // Without a login in between, it was somebody else all along.
        if self.playing.as_deref() != Some(name) {
            self.playing = Some(name.to_owned());
        }
        let waiting = std::mem::take(&mut self.unclaimed);
        let history = self.histories.entry(name.to_owned()).or_default();
        history.extend(waiting);
    }

    fn happened(&mut self, happening: Happening) {
        if let Happening::Area(name) = &happening {
            self.area = Some(name.clone());
        }
        let list = match &self.playing {
            Some(name) => self.histories.entry(name.clone()).or_default(),
            None => &mut self.unclaimed,
        };
        // Loading the same area again adds nothing.
        if list.last() != Some(&happening) || matches!(happening, Happening::Reward(_)) {
            list.push(happening);
        }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Reads what the game has added since the last call.
    pub fn catch_up(&mut self) -> io::Result<()> {
        let file = File::open(&self.path)?;
        let length = file.metadata()?.len();
        if length < self.read_to {
            // Emptied or replaced.
            *self = Self::new(std::mem::take(&mut self.path));
        }
        if length == self.read_to {
            return Ok(());
        }
        let mut reader = BufReader::new(file);
        reader.seek(SeekFrom::Start(self.read_to))?;
        let mut line = Vec::new();
        loop {
            line.clear();
            let bytes = reader.read_until(b'\n', &mut line)?;
            // The game may still be writing the last line. It waits for next time.
            if line.last() != Some(&b'\n') {
                return Ok(());
            }
            self.read_to += bytes as u64;
            if let Some(event) = Event::read(&String::from_utf8_lossy(&line)) {
                self.note(event);
            }
        }
    }

    fn note(&mut self, event: Event) {
        self.events += 1;
        match event {
            Event::Login => {
                if let Some((name, passives)) = self.guess() {
                    self.histories.entry(name).or_default().extend(passives);
                }
                self.playing = None;
                self.unclaimed.clear();
            }
            Event::Happened(None, happening) => self.happened(happening),
            Event::Happened(Some(name), happening) => {
                self.plays(name);
                if self.playing.as_deref() == Some(name) {
                    self.happened(happening);
                }
            }
            Event::LevelUp { name, class, level } => {
                self.plays(name);
                let seen = Seen {
                    name: name.to_owned(),
                    class: class.to_owned(),
                    level,
                };
                self.seen.insert(name.to_owned(), (seen, self.events));
                if self.playing.as_deref() == Some(name) {
                    self.happened(Happening::Level(level));
                }
            }
            Event::Death(name) => {
                self.plays(name);
                if let Some((_, last)) = self.seen.get_mut(name) {
                    *last = self.events;
                }
            }
            Event::Neighbour(name) => {
                self.neighbours.insert(name.to_owned());
            }
        }
    }

    /// The character that levelled up or died last and was never reported as
    /// a neighbour.
    pub fn current(&self) -> Option<&Seen> {
        self.seen
            .values()
            .filter(|(seen, _)| !self.neighbours.contains(&seen.name))
            .max_by_key(|(_, last)| last)
            .map(|(seen, _)| seen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    struct Written(tempfile::NamedTempFile);

    impl Written {
        fn new() -> (Self, GameLog) {
            let file = tempfile::NamedTempFile::new().unwrap();
            let log = GameLog::new(file.path().to_owned());
            (Self(file), log)
        }
        fn raw(&mut self, bytes: &[u8]) {
            self.0.write_all(bytes).unwrap();
        }
        fn system(&mut self, text: &str) {
            self.raw(line(&format!(": {text}")).as_bytes());
        }
        fn level(&mut self, name: &str, level: u32) {
            self.system(&format!("{name}(위치헌터) 님이 {level}레벨이 되었습니다."));
        }
    }

    fn line(message: &str) -> String {
        format!("2026/12/22 21:04:05 1234567 3ef232c0 [INFO Client 4242] {message}\r\n")
    }

    fn current(log: &mut GameLog) -> Option<(String, u32)> {
        log.catch_up().unwrap();
        log.current().map(|s| (s.name.clone(), s.level))
    }

    #[test]
    fn a_level_up_names_the_character_its_class_and_level() {
        let (mut file, mut log) = Written::new();
        file.level("사냥꾼", 41);
        log.catch_up().unwrap();
        let expected = Seen {
            name: "사냥꾼".into(),
            class: "위치헌터".into(),
            level: 41,
        };
        assert_eq!(log.current(), Some(&expected));
    }

    #[test]
    fn the_last_area_is_known_before_anybody_is_named() {
        let (mut file, mut log) = Written::new();
        client(&mut file, "[SCENE] Set Source [수로]");
        client(&mut file, "[SCENE] Set Source [(null)]");
        log.catch_up().unwrap();
        assert_eq!(log.area(), Some("수로"));
        client(&mut file, "[SCENE] Set Source [은신처]");
        log.catch_up().unwrap();
        assert_eq!(log.area(), Some("은신처"));
    }

    #[test]
    fn chat_that_copies_a_system_line_is_ignored() {
        for sender in ["#", "$", "%", "&", "@From "] {
            let chat = line(&format!(
                "{sender}someone: : Fake(위치헌터) 님이 99레벨이 되었습니다."
            ));
            assert_eq!(Event::read(&chat), None, "{sender}");
        }
    }

    #[test]
    fn a_neighbour_is_never_the_player() {
        let (mut file, mut log) = Written::new();
        file.level("Mine", 40);
        file.system("Friend 님이 지역에 들어왔습니다.");
        file.level("Friend", 41);
        file.system("Friend 님이 사망했습니다.");
        assert_eq!(current(&mut log), Some(("Mine".into(), 40)));
    }

    #[test]
    fn a_death_is_enough_to_follow_the_player_to_another_character() {
        let (mut file, mut log) = Written::new();
        file.level("Old", 8);
        file.level("New", 40);
        assert_eq!(current(&mut log), Some(("New".into(), 40)));
        file.system("Old 님이 사망했습니다.");
        assert_eq!(current(&mut log), Some(("Old".into(), 8)));
    }

    #[test]
    fn a_half_written_line_waits_for_its_end() {
        let (mut file, mut log) = Written::new();
        let text = line(": Mine(위치헌터) 님이 40레벨이 되었습니다.");
        // In the middle of a Korean letter.
        let cut = text.find('위').unwrap() + 1;
        file.raw(&text.as_bytes()[..cut]);
        assert_eq!(current(&mut log), None);
        file.raw(&text.as_bytes()[cut..]);
        assert_eq!(current(&mut log), Some(("Mine".into(), 40)));
    }

    #[test]
    fn an_emptied_log_starts_over() {
        let (mut file, mut log) = Written::new();
        file.level("Old", 90);
        file.level("Old", 91);
        assert_eq!(current(&mut log), Some(("Old".into(), 91)));
        std::fs::write(file.0.path(), line(": New(위치) 님이 2레벨이 되었습니다.")).unwrap();
        assert_eq!(current(&mut log), Some(("New".into(), 2)));
    }

    fn client(file: &mut Written, text: &str) {
        file.raw(line(text).as_bytes());
    }

    fn rewards(log: &GameLog, name: &str) -> Vec<String> {
        let histories = log.histories();
        let history = histories.get(name).into_iter().flatten();
        let reward = |h: &Happening| match h {
            Happening::Reward(r) => Some(r.clone()),
            _ => None,
        };
        history.filter_map(reward).collect()
    }

    #[test]
    fn a_reward_goes_to_the_character_it_names() {
        let (mut file, mut log) = Written::new();
        client(&mut file, "[SCENE] Set Source [클리어펠]");
        client(&mut file, "[SCENE] Set Source [(null)]");
        client(&mut file, "Generating level 2 area \"G1_2\" with seed 7");
        file.system("Mine 님이 [Resistances|냉기] 저항 +10%을(를) 획득했습니다.");
        log.catch_up().unwrap();
        let expected = [
            Happening::Area("클리어펠".into()),
            Happening::Made { act: 1, level: 2 },
            Happening::Reward("냉기 저항 +10%".into()),
        ];
        assert_eq!(log.histories()["Mine"], expected);
    }

    #[test]
    fn a_map_is_the_endgame_and_a_hideout_is_not() {
        let (mut file, mut log) = Written::new();
        file.level("Mine", 66);
        client(
            &mut file,
            "Generating level 46 area \"MapHideoutShoreline_Claimable\" with seed 7",
        );
        client(
            &mut file,
            "Generating level 65 area \"MapAcademy\" with seed 7",
        );
        log.catch_up().unwrap();
        let made = Happening::Made {
            act: ENDGAME,
            level: 65,
        };
        assert_eq!(log.histories()["Mine"], [Happening::Level(66), made]);
    }

    #[test]
    fn points_wait_for_the_name_that_comes_after_a_login() {
        let (mut file, mut log) = Written::new();
        file.level("Old", 30);
        client(
            &mut file,
            "Async connecting to kr.login.pathofexile2.com:20481",
        );
        file.system("패시브 스킬 포인트 2포인트를 획득했습니다.");
        file.system("무기 세트 패시브 스킬 포인트를 2 획득했습니다.");
        log.catch_up().unwrap();
        assert!(rewards(&log, "Old").is_empty());
        file.level("New", 12);
        log.catch_up().unwrap();
        assert!(rewards(&log, "Old").is_empty());
        assert_eq!(rewards(&log, "New"), ["무기 세트 패시브 스킬 포인트 +2"]);
    }

    #[test]
    fn passives_and_levels_are_kept_in_order() {
        let (mut file, mut log) = Written::new();
        let took = "Successfully allocated passive skill id: strength34, name: Attribute";
        client(&mut file, took);
        file.level("Mine", 3);
        client(&mut file, &took.replace("allocated", "unallocated"));
        file.system(took);
        client(&mut file, &format!("#Someone: {took}"));
        log.catch_up().unwrap();
        let passive = |taken| Happening::Passive {
            id: "strength34".into(),
            taken,
        };
        let expected = [passive(true), Happening::Level(3), passive(false)];
        assert_eq!(log.histories()["Mine"], expected);
    }

    #[test]
    fn passives_changed_between_two_logins_are_not_lost() {
        let passive = |id: &str, taken: bool| Happening::Passive {
            id: id.into(),
            taken,
        };
        let change = |file: &mut Written, id: &str, taken: bool| {
            let what = if taken { "allocated" } else { "unallocated" };
            client(
                file,
                &format!("Successfully {what} passive skill id: {id}, name: X"),
            );
        };
        let login = |file: &mut Written| {
            client(file, "Async connecting to kr.login.pathofexile2.com:20481");
        };
        let (mut file, mut log) = Written::new();
        change(&mut file, "a", true);
        file.level("Mine", 3);
        login(&mut file);
        change(&mut file, "a", false);
        change(&mut file, "b", true);
        log.catch_up().unwrap();
        let mine = [
            passive("a", true),
            Happening::Level(3),
            passive("a", false),
            passive("b", true),
        ];
        assert_eq!(log.histories()["Mine"], mine);
        login(&mut file);

        // Played last, but never had "b".
        change(&mut file, "c", true);
        file.level("Other", 9);
        login(&mut file);
        change(&mut file, "b", false);
        login(&mut file);
        log.catch_up().unwrap();
        assert_eq!(log.histories()["Mine"][..4], mine);
        assert_eq!(log.histories()["Mine"][4..], [passive("b", false)]);
        assert_eq!(log.histories()["Other"].len(), 2);

        // Whoever is named in the end has it, once.
        change(&mut file, "d", true);
        file.level("Mine", 4);
        log.catch_up().unwrap();
        assert_eq!(
            log.histories()["Mine"][5..],
            [passive("d", true), Happening::Level(4)]
        );
        assert_eq!(log.histories()["Other"].len(), 2);
    }

    #[test]
    fn a_neighbours_reward_and_a_copied_line_are_not_the_players() {
        let (mut file, mut log) = Written::new();
        file.level("Mine", 12);
        file.system("Friend 님이 지역에 들어왔습니다.");
        file.system("Friend 님이 [Spirit|정신력] +30을(를) 획득했습니다.");
        client(
            &mut file,
            "#Someone: Mine 님이 정신력 +30을(를) 획득했습니다.",
        );
        client(
            &mut file,
            "#Someone: : Mine 님이 정신력 +30을(를) 획득했습니다.",
        );
        log.catch_up().unwrap();
        assert!(rewards(&log, "Mine").is_empty());
        assert!(!log.histories().contains_key("Friend"));
    }

    #[test]
    fn a_missing_log_is_an_error_not_an_empty_one() {
        assert!(GameLog::new("no/such/file".into()).catch_up().is_err());
    }
}
