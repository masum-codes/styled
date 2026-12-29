//! Speaking any language and having it typed in English, live, into whatever field has the cursor.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use styled_core::i18n::tr;
use styled_core::live::{Told, Trouble, Typist, KEY};
use styled_platform as os;
use styled_platform::audio::Of;
use styled_platform::live::Live;
use styled_platform::util::thread;
use styled_platform::{keys, util, vault, web, wins};
use std::time::{Duration, Instant};

/// Nobody has spoken for so long: then it stops listening by itself.
const QUIET: u64 = 60_000;
/// So long the end waits for a field that takes it.
const PATIENCE: Duration = Duration::from_secs(4);
/// So many letters at a time, so that slow programs keep up.
const LETTERS: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Rest,
    /// It listens already, but there is no connection yet.
    Open,
    Listen,
}
/// What there is to see of it.
#[derive(Default)]
pub struct Speech {
    pub mood: Mood,
    pub heard: String,
    pub english: String,
    pub has_key: bool,
    /// Whether the service knows the key, once it has been asked.
    pub good: Option<bool>,
    /// The languages are shown in the settings.
    pub choose: bool,
}
#[derive(Default)]
pub struct Dictation {
    live: Option<Live>,
    id: u64,
    /// The one before, by its number: its microphone is closed, and the last words are still on their way.
    last: Option<(u64, Live)>,
    typist: Typist,
    /// What is still to be typed.
    left: String,
    /// Since when it is all there, but nobody takes it.
    over: Option<Instant>,
}

impl App {
    pub fn speech_start(&mut self) {
        self.st.speech.has_key = vault::has(KEY);
        self.after(Tick::Tongue, 60_000);
    }
    /// The shortcut: begin, or stop.
    pub fn dictate(&mut self) {
        if self.run.hands_off {
            return;
        }
        if self.st.speech.mood != Mood::Rest {
            return self.stop_dictating();
        }
        let Some(key) = vault::get(KEY) else {
            // The same keys put away what they have opened.
            if self.keyed && self.settings() == Some(Page::Speech) {
                return self.shut_settings();
            }
            self.st.speech.has_key = false;
            self.open(What::Settings(Page::Speech), None, None);
            return self.say(tr("Voice typing needs a key"), tr("It is free. Add it here once."));
        };
        if self.st.mic == Some(true) {
            return self.say(tr("The microphone is off"), tr("Turn it on, then try again."));
        }
        self.dictation.id += 1;
        let (id, link) = (self.dictation.id, self.link.clone());
        if self.dictation.left.is_empty() && self.dictation.last.is_none() {
            self.dictation.typist = Typist::default();
        }
        self.dictation.over = None;
        self.dictation.live = Some(Live::start(key, self.st.cfg.speech.language.clone(), move |t| link.send(Msg::Live(id, t))));
        (self.st.speech.mood, self.st.speech.heard, self.st.speech.english) = (Mood::Open, String::new(), String::new());
        self.later(Tick::SpeechQuiet, QUIET);
        self.move_sound("open");
        self.dirty |= topic::SPEECH;
    }
    /// No more is heard, and the island goes at once. What was said until now is still typed.
    pub fn stop_dictating(&mut self) {
        if let Some(l) = self.dictation.live.take() {
            l.finish();
            self.dictation.last = Some((self.dictation.id, l));
        }
        if self.st.speech.mood != Mood::Rest {
            self.st.speech.mood = Mood::Rest;
            self.move_sound("close");
        }
        self.cancel(Tick::SpeechQuiet);
        self.dirty |= topic::SPEECH;
    }
    pub fn dictation_ends(&mut self) {
        (self.dictation.live, self.dictation.last) = (None, None);
    }
    pub fn live(&mut self, id: u64, t: Told) {
        if self.dictation.last.as_ref().is_some_and(|l| l.0 == id) {
            return self.last_words(t);
        }
        if self.dictation.live.is_none() || self.dictation.id != id {
            return;
        }
        let keep = |s: &mut String, t: &str| {
            s.push_str(t);
            // Only its end is ever shown.
            let n = s.chars().count();
            if n > 400 {
                *s = s.chars().skip(n - 200).collect();
            }
        };
        match t {
            Told::Level(v) => {
                let shape = [0.55, 0.85, 1.0, 0.8, 0.5];
                let n = (v * 1000.0) as usize;
                // Not all of them alike, or it would look like one bar.
                let l: [f32; 5] = std::array::from_fn(|i| (v * (shape[i] + ((n / (i + 3)) % 5) as f32 * 0.06)).clamp(0.0, 1.0));
                for s in self.screens.with_frame() {
                    s.levels(Of::Voice, &l, Duration::from_millis(70));
                }
                return;
            }
            Told::Ready if self.st.speech.mood == Mood::Open => self.st.speech.mood = Mood::Listen,
            Told::Ready => {}
            Told::Turn => {
                self.dictation.typist.turn();
                if !self.st.speech.heard.ends_with(' ') {
                    self.st.speech.heard.push(' ');
                }
            }
            Told::Heard(t) => {
                keep(&mut self.st.speech.heard, &t);
                self.later(Tick::SpeechQuiet, QUIET);
            }
            Told::English(t) => {
                let t = self.dictation.typist.add(&t);
                keep(&mut self.st.speech.english, &t);
                self.dictation.left += &t;
                self.after(Tick::Type, 0);
            }
            Told::Over(why) => {
                self.dictation.live = None;
                self.cancel(Tick::SpeechQuiet);
                self.st.speech.mood = Mood::Rest;
                self.all_said();
                if let Some(t) = why {
                    self.trouble(t);
                }
            }
        }
        self.dirty |= topic::SPEECH;
    }
    /// What still comes after it was stopped. There is nothing to see of it but the letters.
    fn last_words(&mut self, t: Told) {
        match t {
            Told::Turn => self.dictation.typist.turn(),
            Told::English(t) => {
                let t = self.dictation.typist.add(&t);
                self.dictation.left += &t;
                self.after(Tick::Type, 0);
            }
            Told::Over(_) => {
                self.dictation.last = None;
                self.all_said();
            }
            _ => {}
        }
    }
    fn all_said(&mut self) {
        // What is said next into the same field stands apart.
        if !self.dictation.typist.add(" ").is_empty() {
            self.dictation.left.push(' ');
        }
        if self.dictation.live.is_none() {
            self.dictation.over = Some(Instant::now());
        }
        self.after(Tick::Type, 0);
    }
    fn trouble(&mut self, t: Trouble) {
        let gave = tr("Voice typing has stopped");
        match t {
            Trouble::NoMicrophone => self.say(gave, tr("No microphone found")),
            Trouble::Silent => self.say(gave, tr("The microphone is silent. It may be muted, or not allowed in the privacy settings of Windows.")),
            Trouble::NoNetwork => self.say(gave, tr("Gemini could not be reached.")),
            Trouble::Key => {
                self.st.speech.good = Some(false);
                self.say(gave, tr("Gemini does not accept the key. You can change it in the settings."));
            }
            Trouble::Used => self.say(gave, tr("What your Gemini account may use for now is used up. Try again later.")),
            Trouble::Place => self.say(gave, tr("Gemini is not available where you are.")),
            Trouble::Long => self.say(gave, tr("It can listen for an hour at a time. Press the keys again to go on.")),
            Trouble::Else(s) => self.say(gave, &format!("{} {s}", tr("Gemini says:"))),
        }
    }

    /// Type the next letters where the cursor is.
    pub fn type_on(&mut self) {
        if self.dictation.left.is_empty() {
            return;
        }
        let to = wins::foreground();
        let pid = wins::pid(util::hwnd(to));
        let own = pid == std::process::id();
        // Neither the desktop nor the bar has a field, and Windows keeps keys from a program that may do more than we may.
        let takes = to != 0 && if own { self.st.field.is_some() } else { !wins::is_shell(pid) && (!wins::elevated(pid) || wins::elevated(std::process::id())) };
        // With Ctrl or the Windows key held down the letters would be shortcuts.
        if takes && !keys::busy() {
            let n = self.dictation.left.char_indices().nth(LETTERS).map_or(self.dictation.left.len(), |c| c.0);
            let now: String = self.dictation.left.drain(..n).collect();
            keys::write(&now);
            if self.dictation.over.is_some() {
                self.dictation.over = Some(Instant::now());
            }
            if !self.dictation.left.is_empty() {
                self.after(Tick::Type, 8);
            }
            return;
        }
        if self.dictation.over.is_some_and(|t| t.elapsed() > PATIENCE) {
            let t = std::mem::take(&mut self.dictation.left);
            if !t.trim().is_empty() && os::clipboard::write(self.link_host(), &os::clipboard::Clip::Text(t.trim().into())) {
                self.say(tr("There was no field to type into"), tr("The English is copied. Ctrl+V puts it where you want it"));
            }
            return;
        }
        self.after(Tick::Type, if takes { 15 } else { 120 });
    }

    // The key.

    /// As it was written; `false` when it cannot be one.
    pub fn take_key(&mut self, k: &str) -> bool {
        let good = (20..=300).contains(&k.len()) && k.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
        if !good || !vault::put(KEY, k) {
            self.say(tr("That is not a key of Gemini"), "");
            return false;
        }
        self.st.speech.has_key = true;
        self.check_key();
        true
    }
    pub fn check_key(&mut self) {
        (self.st.speech.has_key, self.st.speech.good) = (vault::has(KEY), None);
        self.dirty |= topic::SPEECH;
        if self.run.hands_off {
            return;
        }
        let Some(k) = vault::get(KEY) else { return };
        let link = self.link.clone();
        thread("key", move || {
            let good = match web::allowed("https://generativelanguage.googleapis.com/v1beta/models?pageSize=1", &format!("x-goog-api-key: {k}")) {
                Ok(200) => Some(true),
                Ok(400 | 401 | 403) => Some(false),
                _ => None,
            };
            link.send(Msg::KeyIs(good));
        });
    }
    pub fn forget_key(&mut self) {
        self.stop_dictating();
        vault::forget(KEY);
        (self.st.speech.has_key, self.st.speech.good) = (false, None);
        self.dirty |= topic::SPEECH;
    }
}
