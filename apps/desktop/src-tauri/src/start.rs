//! Starting the game on Kakao's official pages: which page gets which button
//! pressed, how often, and when the player has to take over. No window is
//! touched here, so all of it can be tested.
//!
//! The app never sees a password. The player signs in on Kakao's own page
//! once, the window keeps that sign-in, and from then on the app presses the
//! buttons the player would press.

use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::Url;

pub const HOME: &str = "https://pathofexile2.kakaogames.com/main";
/// The windows may go to these domains and below them, over https only.
const DOMAINS: &[&str] = &[
    "kakaogames.com",
    "kakao.com",
    "daum.net",
    // The game's maker, which the character page may pass through.
    "pathofexile.com",
    "pathofexile2.com",
];
const STARTER: &str = "kakaogamesstarter";

/// A page that loads nothing for this long is waiting for the player.
const STALL: Duration = Duration::from_secs(20);
/// How long the game may take to appear once the starter was called.
const STARTER_WAIT: Duration = Duration::from_secs(90);
const GIVE_UP: Duration = Duration::from_secs(600);
/// The security center may call the starter once, and the game start once.
const STARTER_CALLS: u8 = 2;

pub fn allowed(url: &Url) -> bool {
    if url.scheme() == STARTER || url.as_str() == "about:blank" {
        return true;
    }
    let Some(host) = url.host_str().filter(|_| url.scheme() == "https") else {
        return false;
    };
    DOMAINS.iter().any(|d| {
        host.strip_suffix(d)
            .is_some_and(|front| front.is_empty() || front.ends_with('.'))
    })
}

/// The link as handed to Windows, or `None` when it is not a starter link.
/// Nothing in it can end the quoted argument of the starter's command line.
pub fn starter_link(url: &Url) -> Option<String> {
    if url.scheme() != STARTER {
        return None;
    }
    let safe = |b: u8| b.is_ascii_graphic() && b != b'"';
    Some(url.as_str().bytes().fold(String::new(), |mut out, b| {
        if safe(b) {
            out.push(b.into());
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
        out
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Page {
    Home,
    /// The popup behind the home page's start button.
    Popup,
    /// Kakao Games asks how to sign in.
    SignIn,
    /// Kakao lists the accounts it remembers.
    Remembered,
    /// Kakao wants the password. Nothing is ever pressed here.
    Password,
    SecurityCenter,
    /// After the security center, with one last start button.
    Checked,
}

impl Page {
    fn of(url: &Url) -> Option<Self> {
        if url.scheme() != "https" {
            return None;
        }
        let path = url.path().trim_end_matches('/');
        Some(match (url.host_str()?, path) {
            ("pathofexile2.kakaogames.com", _) => Self::Home,
            ("pubsvc.kakaogames.com", "/gamestart/poe2.html") => Self::Popup,
            ("pubsvc.kakaogames.com", "/securitycenter/completed.html") => Self::Checked,
            // With a code it is the way back from Kakao, not a question.
            ("member.kakaogames.com", "/login") if !url.query_pairs().any(|(k, _)| k == "code") => {
                Self::SignIn
            }
            ("accounts.kakao.com", "/login") => Self::Password,
            ("accounts.kakao.com", p) if p.starts_with("/login/simple") => Self::Remembered,
            ("security-center.kakaogames.com", _) => Self::SecurityCenter,
            _ => return None,
        })
    }

    /// How often one start may press here. The first time on a page can end
    /// in a detour through signing in, so most pages get a second one.
    fn presses(self, confirm_pc: bool) -> u8 {
        match self {
            Self::Home | Self::SignIn | Self::Remembered => 2,
            Self::Popup => 3,
            Self::Checked => 1,
            Self::SecurityCenter => confirm_pc.into(),
            Self::Password => 0,
        }
    }

    fn script(self) -> String {
        let (close, buttons, label) = match self {
            // An introduction can lie over the button.
            Self::Home => (
                "#layerIntro.on .btn_today, #layerIntro.on .btn_close",
                &[".btn_start"][..],
                "",
            ),
            Self::Popup => (
                "",
                &[".btn-start-game", "span.btn_g", ".popup__link--confirm"][..],
                "",
            ),
            Self::SignIn => (
                "",
                &["button.btn-common.btn-type--icon.btn-type__emph3"][..],
                "",
            ),
            Self::Remembered => ("", &[".list_easy li:first-child a[role='button']"][..], ""),
            // Only the notice about reading PC data, never another button.
            Self::SecurityCenter => ("", &["[ganame='PC정보수집안내_확인_버튼']"][..], ""),
            Self::Checked => ("", &["a, button, [role=button]"][..], "게임시작"),
            Self::Password => unreachable!("nothing is pressed on the password page"),
        };
        let quoted = |v: serde_json::Value| v.to_string();
        include_str!("press.js")
            .replace("$CLOSE", &quoted(close.into()))
            .replace("$BUTTONS", &quoted(buttons.into()))
            .replace("$LABEL", &quoted(label.into()))
    }
}

/// Presses the button of the pages that only ask how to sign in.
pub fn sign_in_script(url: &Url) -> Option<String> {
    Page::of(url)
        .filter(|p| matches!(p, Page::SignIn | Page::Remembered))
        .map(Page::script)
}

/// What to do about a page that has just loaded.
#[derive(Debug, PartialEq, Eq)]
pub struct Loaded {
    pub script: Option<String>,
    pub needs_player: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Tick {
    Wait,
    /// Show the window with this label.
    Show(String),
    /// The game did not appear after the starter was called.
    Late,
    GaveUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    SigningIn,
    CheckingPc,
    Starting,
}

/// One press of the start button, until the game runs or it is given up.
pub struct Start {
    confirm_pc: bool,
    pressed: HashMap<Page, u8>,
    starter_calls: u8,
    phase: Phase,
    /// The window that loaded a page last.
    label: String,
    shown: bool,
    began: Instant,
    quiet_since: Instant,
}

impl Start {
    pub fn new(label: &str, confirm_pc: bool, now: Instant) -> Self {
        Self {
            confirm_pc,
            pressed: HashMap::new(),
            starter_calls: 0,
            phase: Phase::SigningIn,
            label: label.to_owned(),
            shown: false,
            began: now,
            quiet_since: now,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn loaded(&mut self, label: &str, url: &Url, now: Instant) -> Loaded {
        let mut out = Loaded {
            script: None,
            needs_player: false,
        };
        // Pressing on would start the game twice.
        if self.phase == Phase::Starting {
            return out;
        }
        self.label = label.to_owned();
        self.quiet_since = now;
        let page = Page::of(url);
        self.phase = if page == Some(Page::SecurityCenter) {
            Phase::CheckingPc
        } else {
            Phase::SigningIn
        };
        let Some(page) = page else { return out };
        let pressed = self.pressed.entry(page).or_default();
        if *pressed < page.presses(self.confirm_pc) {
            *pressed += 1;
            out.script = Some(page.script());
        }
        out.needs_player =
            page == Page::Password || (page == Page::SecurityCenter && !self.confirm_pc);
        self.shown |= out.needs_player;
        out
    }

    /// A page called the starter. True if the app should pass the link on
    /// itself: a browser only obeys a real click, not a scripted one.
    pub fn starter_called(&mut self, now: Instant) -> bool {
        if self.phase == Phase::Starting || self.starter_calls == STARTER_CALLS {
            return false;
        }
        self.starter_calls += 1;
        self.quiet_since = now;
        // The security center calls the starter for its own check.
        if self.phase != Phase::CheckingPc {
            self.phase = Phase::Starting;
        }
        true
    }

    pub fn tick(&mut self, now: Instant) -> Tick {
        let quiet = now.saturating_duration_since(self.quiet_since);
        if self.phase == Phase::Starting {
            return if quiet >= STARTER_WAIT {
                Tick::Late
            } else {
                Tick::Wait
            };
        }
        if now.saturating_duration_since(self.began) >= GIVE_UP {
            return Tick::GaveUp;
        }
        if !self.shown && quiet >= STALL {
            self.shown = true;
            return Tick::Show(self.label.clone());
        }
        Tick::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POPUP: &str = "https://pubsvc.kakaogames.com/gamestart/poe2.html?x=1";
    const SECURITY: &str = "https://security-center.kakaogames.com/auth";
    const PASSWORD: &str = "https://accounts.kakao.com/login/?continue=x";

    fn url(s: &str) -> Url {
        s.parse().unwrap()
    }

    fn start(confirm_pc: bool) -> (Start, Instant) {
        let now = Instant::now();
        (Start::new("portal", confirm_pc, now), now)
    }

    /// How many times in a row a page gets a script.
    fn presses(start: &mut Start, page: &str) -> usize {
        let now = Instant::now();
        (0..10)
            .take_while(|_| start.loaded("portal", &url(page), now).script.is_some())
            .count()
    }

    #[test]
    fn windows_stay_on_official_pages() {
        for ok in [
            HOME,
            PASSWORD,
            "https://logins.daum.net/x",
            "kakaogamesstarter://launch?token=abc",
            "about:blank",
        ] {
            assert!(allowed(&url(ok)), "{ok}");
        }
        for bad in [
            "http://kakao.com/",
            "https://evilkakao.com/",
            "https://kakaogames.com.evil.com/",
            "https://kakao.com@evil.com/",
            "file:///C:/Windows",
            "javascript:alert(1)",
            "steam://run/1",
        ] {
            assert!(!allowed(&url(bad)), "{bad}");
        }
    }

    #[test]
    fn signing_in_never_presses_on_the_password_page() {
        assert!(sign_in_script(&url("https://member.kakaogames.com/login?a=b")).is_some());
        assert!(sign_in_script(&url("https://accounts.kakao.com/login/simple/")).is_some());
        for other in [PASSWORD, HOME, POPUP, SECURITY] {
            assert!(sign_in_script(&url(other)).is_none(), "{other}");
        }
    }

    #[test]
    fn every_page_is_pressed_a_limited_number_of_times() {
        for (page, times) in [
            (HOME, 2),
            (POPUP, 3),
            ("https://member.kakaogames.com/login?continue=x", 2),
            ("https://accounts.kakao.com/login/simple/?continue=x", 2),
            (
                "https://pubsvc.kakaogames.com/securitycenter/completed.html",
                1,
            ),
            // The password, the way back from Kakao, and unknown pages.
            (PASSWORD, 0),
            ("https://member.kakaogames.com/login?code=abc", 0),
            ("https://pubsvc.kakaogames.com/other.html", 0),
            ("http://pathofexile2.kakaogames.com/main", 0),
        ] {
            assert_eq!(presses(&mut start(true).0, page), times, "{page}");
        }
    }

    #[test]
    fn the_password_page_is_shown_and_left_alone() {
        let (mut s, now) = start(true);
        let loaded = s.loaded("portal", &url(PASSWORD), now);
        assert_eq!((loaded.script, loaded.needs_player), (None, true));
    }

    #[test]
    fn the_pc_notice_is_confirmed_only_when_switched_on() {
        let (mut s, now) = start(false);
        let loaded = s.loaded("portal", &url(SECURITY), now);
        assert_eq!((loaded.script, loaded.needs_player), (None, true));

        let (mut s, now) = start(true);
        let loaded = s.loaded("portal", &url(SECURITY), now);
        assert!(!loaded.needs_player);
        assert!(loaded.script.unwrap().contains("PC정보수집안내_확인_버튼"));
    }

    #[test]
    fn nothing_is_pressed_after_the_game_start_was_called() {
        let (mut s, now) = start(true);
        s.loaded("portal", &url(SECURITY), now);
        assert!(s.starter_called(now), "for the PC check");
        assert!(s.loaded("portal-1", &url(POPUP), now).script.is_some());
        assert!(s.starter_called(now), "for the game");
        assert_eq!(s.phase(), Phase::Starting);
        assert!(!s.starter_called(now));
        assert_eq!(presses(&mut s, HOME), 0);
    }

    #[test]
    fn the_starter_is_called_at_most_twice() {
        let (mut s, now) = start(true);
        s.loaded("portal", &url(SECURITY), now);
        assert!(s.starter_called(now) && s.starter_called(now));
        assert!(!s.starter_called(now));
    }

    #[test]
    fn a_page_that_waits_is_shown_once() {
        let (mut s, t) = start(false);
        let at = |secs| t + Duration::from_secs(secs);
        s.loaded("portal-1", &url(POPUP), at(5));
        assert_eq!(s.tick(at(24)), Tick::Wait);
        assert_eq!(s.tick(at(25)), Tick::Show("portal-1".into()));
        assert_eq!(s.tick(at(26)), Tick::Wait);
        assert_eq!(s.tick(at(600)), Tick::GaveUp);
    }

    #[test]
    fn a_late_game_is_reported_without_showing_a_page() {
        let (mut s, t) = start(false);
        assert!(s.starter_called(t));
        assert_eq!(s.tick(t + Duration::from_secs(60)), Tick::Wait);
        assert_eq!(s.tick(t + Duration::from_secs(90)), Tick::Late);
    }

    #[test]
    fn a_starter_link_cannot_add_arguments() {
        let link = starter_link(&url("kakaogamesstarter:abc%3D|x\" --y z")).unwrap();
        assert!(link.starts_with("kakaogamesstarter:abc%3D|x%22"), "{link}");
        assert!(!link.contains([' ', '"']), "{link}");
        assert_eq!(starter_link(&url(HOME)), None);
    }

    /// For trying the scripts in a real browser: see docs/adr/0003.
    #[test]
    #[ignore = "prints the scripts"]
    fn print_scripts() {
        let all = [
            Page::Home,
            Page::Popup,
            Page::SignIn,
            Page::Remembered,
            Page::SecurityCenter,
            Page::Checked,
        ]
        .map(|p| (format!("{p:?}"), p.script()));
        println!("{}", serde_json::to_string(&HashMap::from(all)).unwrap());
    }
}
