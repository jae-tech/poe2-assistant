//! Finds the player's current character in the log the Kakao client writes.
//!
//! Only four kinds of system lines are understood: a level-up, a death, and
//! someone entering or leaving the area. Every other line, chat included, is
//! dropped as soon as it is read.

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
}

impl<'a> Event<'a> {
    /// A system message follows the log prefix as `] : text`. A chat line has
    /// its channel mark and sender there, so it cannot pass for one.
    fn read(line: &'a str) -> Option<Self> {
        let (_, message) = line.split_once("] ")?;
        let text = message.strip_prefix(": ")?.trim_end();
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
        text.strip_suffix(" 님이 지역에 들어왔습니다.")
            .or_else(|| text.strip_suffix(" 님이 지역에서 나갔습니다."))
            .and_then(character_name)
            .map(Self::Neighbour)
    }
}

fn character_name(text: &str) -> Option<&str> {
    (!text.is_empty() && !text.contains([' ', ':', '('])).then_some(text)
}

pub struct GameLog {
    path: PathBuf,
    /// Everything before this byte has been read.
    read_to: u64,
    /// With the number of the event that mentioned the character last.
    seen: HashMap<String, (Seen, u64)>,
    neighbours: HashSet<String>,
    events: u64,
}

impl GameLog {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            read_to: 0,
            seen: HashMap::new(),
            neighbours: HashSet::new(),
            events: 0,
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
            Event::LevelUp { name, class, level } => {
                let seen = Seen {
                    name: name.to_owned(),
                    class: class.to_owned(),
                    level,
                };
                self.seen.insert(name.to_owned(), (seen, self.events));
            }
            Event::Death(name) => {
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

    #[test]
    fn a_missing_log_is_an_error_not_an_empty_one() {
        assert!(GameLog::new("no/such/file".into()).catch_up().is_err());
    }
}
