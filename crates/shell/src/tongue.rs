//! The language of the interface. English and Polish are built in; any other is translated once by Gemini and then stays here.
use crate::app::App;
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;
use styled_core::config::Config;
use styled_core::i18n::{self, tr};
use styled_core::live::{self, Trouble};
use styled_core::store;
use styled_core::tongue::{self, Texts};
use styled_platform::{util, vault, web};

/// Requests at the same time. More would be too many for a free key.
const HANDS: usize = 2;
/// How often to ask again for a part, and how long to wait when the account has to catch its breath.
const TRIES: u32 = 6;
const BREATH: Duration = Duration::from_secs(12);

#[derive(Default)]
pub struct Tongue {
    /// The languages are shown in the settings.
    pub choose: bool,
    /// Being translated: which, and how far it is.
    pub busy: Option<(&'static str, f32)>,
    /// The service has no time right now and is asked again.
    pub waits: bool,
}
pub enum Step {
    Far(f32),
    Wait,
    /// Which was asked for by hand is put to use.
    Done(bool, Option<Trouble>),
}

pub fn built_in(code: &str) -> bool {
    matches!(code, "auto" | "en" | "pl")
}
fn file(code: &str) -> PathBuf {
    util::data_dir().join("languages").join(format!("{code}.json"))
}
/// The code that is meant: `auto` is what Windows speaks, and English if that is none we know.
pub fn meant(chosen: &str, polish: bool) -> &'static str {
    static WINDOWS: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    match tongue::language(chosen) {
        Some(l) => l.0,
        None if polish => "pl",
        None => WINDOWS.get_or_init(|| tongue::like(&util::language()).unwrap_or("en")),
    }
}
/// In the language of the settings. `polish`: Windows is in Polish.
pub fn speak(c: &Config, polish: bool) {
    let code = meant(&c.general.language, polish);
    i18n::set_polish(code == "pl");
    if built_in(code) {
        i18n::set_other(None);
    } else if i18n::other().as_deref() != Some(code) {
        i18n::set_other(Some((code, &store::load(&file(code)))));
    }
}

/// Ask for all of these. What comes is handed over at once, part by part, so that nothing is lost if this ends early.
/// `ask` gets a model and a question. `wait`: the service is busy, and is asked again after a while.
fn translate(models: &[String], language: &str, texts: &[&'static str], ask: impl Fn(&str, &str) -> Result<(u32, String), ()> + Sync, breath: Duration, got: impl Fn(Vec<(String, String)>) + Sync, wait: impl Fn() + Sync) -> Option<Trouble> {
    let left: Mutex<VecDeque<(Vec<&'static str>, u32)>> = Mutex::new(texts.chunks(tongue::PART).map(|p| (p.to_vec(), 0)).collect());
    let wrong = Mutex::new(None);
    // The one that is asked now. All change to the next when it does not answer.
    let which = AtomicUsize::new(0);
    let hand = || loop {
        if wrong.lock().is_ok_and(|w| w.is_some()) {
            return;
        }
        let Some((part, tries)) = left.lock().ok().and_then(|mut l| l.pop_front()) else { return };
        let now = which.load(Relaxed);
        let trouble = match ask(&models[now], &tongue::ask(language, &part)) {
            Ok((200, said)) => match tongue::read(&said, &part) {
                Some(v) => {
                    got(v);
                    continue;
                }
                None => Trouble::Else(tr("The answer could not be read").into()),
            },
            Ok((code, said)) => live::why(code as _, &tongue::complaint(&said)),
            Err(()) => Trouble::NoNetwork,
        };
        let garbled = matches!(&trouble, Trouble::Else(t) if t == tr("The answer could not be read")) && part.len() > 1;
        let mut tries = tries + 1;
        if !garbled && tries >= 2 && now + 1 < models.len() && !matches!(trouble, Trouble::Key | Trouble::Place) {
            let _ = which.compare_exchange(now, now + 1, Relaxed, Relaxed);
            tries = 0;
        } else if tries >= TRIES || matches!(trouble, Trouble::Key | Trouble::Place) {
            if let Ok(mut w) = wrong.lock() {
                *w = Some(trouble);
            }
            return;
        } else if !garbled {
            wait();
            std::thread::sleep(breath);
        }
        if let Ok(mut l) = left.lock() {
            // Halves are easier to get right.
            let half = if garbled { part.len() / 2 } else { part.len() };
            let (a, b) = part.split_at(half);
            for p in [a, b].into_iter().filter(|p| !p.is_empty()) {
                l.push_back((p.to_vec(), tries));
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 0..HANDS {
            s.spawn(hand);
        }
    });
    wrong.into_inner().unwrap_or_default()
}
/// The models a key may ask, or what is wrong with it.
fn models(head: &str) -> Result<Vec<String>, Trouble> {
    match web::ask(&format!("{}?pageSize=1000", tongue::HOME), head, &[]) {
        Ok((200, list)) => Ok(tongue::models(&list)),
        Ok((code, said)) => Err(live::why(code as _, &tongue::complaint(&said))),
        Err(_) => Err(Trouble::NoNetwork),
    }
}
fn head(key: &str) -> String {
    format!("x-goog-api-key: {key}\r\nContent-Type: application/json")
}
impl App {
    /// Shows the languages in the settings, or puts them away; the search in them begins anew.
    pub fn show_tongues(&mut self, speech: bool) {
        let open = if speech { &mut self.st.speech.choose } else { &mut self.st.tongue.choose };
        *open = !*open;
        let open = *open;
        self.st.drafts.insert(Field::Tongue, Default::default());
        self.set_field(open.then_some(Field::Tongue));
        self.dirty |= topic::SPEECH | topic::EDIT;
    }
    /// Enter in the search: the first one that is found.
    pub fn first_tongue(&mut self) {
        let words = self.st.draft(Field::Tongue).trim().to_string();
        if words.is_empty() {
            return;
        }
        let hit = |l: &&tongue::Named| tongue::found(l, tr(l.1), &words);
        match self.panel() {
            Some(What::Settings(Page::Speech)) => {
                if let Some(l) = live::LANGUAGES.iter().find(hit) {
                    self.choose_spoken(l.0);
                }
            }
            Some(What::Settings(_)) if self.st.tongue.choose => {
                if let Some(l) = tongue::all().find(hit) {
                    self.choose_tongue(l.0);
                }
            }
            _ => {}
        }
    }
    /// The one that is spoken, for typing by voice.
    pub fn choose_spoken(&mut self, code: &'static str) {
        self.st.speech.choose = false;
        self.set_field(None);
        self.set(|c| c.speech.language = code.into());
        self.dirty |= topic::SPEECH;
    }
    /// One was chosen in the settings.
    pub fn choose_tongue(&mut self, code: &'static str) {
        self.st.tongue.choose = false;
        self.set_field(None);
        self.dirty |= topic::SPEECH;
        if built_in(code) || tongue::enough(&store::load(&file(code))) {
            return self.set(|c| c.general.language = code.into());
        }
        if !vault::has(live::KEY) {
            self.st.speech.has_key = false;
            self.open(What::Settings(Page::Speech), None, None);
            return self.say(tr("Gemini translates this language"), tr("Add your free key here once, then choose the language again."));
        }
        self.learn(code, true);
    }
    /// Windows may speak one that was never translated, and after an update there may be texts it does not know yet.
    pub fn catch_up(&mut self) {
        let Some(l) = tongue::language(meant(&self.st.cfg.general.language, self.st.look.polish)).filter(|l| !built_in(l.0)) else { return };
        let have: Texts = store::load(&file(l.0));
        if have.get(tongue::MADE_FOR).is_none_or(|v| v != env!("CARGO_PKG_VERSION")) && !tongue::missing(&have).is_empty() {
            self.learn(l.0, false);
        }
    }
    fn learn(&mut self, code: &'static str, asked: bool) {
        let (Some(l), Some(key), None) = (tongue::language(code), vault::get(live::KEY), self.st.tongue.busy) else { return };
        if self.run.hands_off {
            return;
        }
        self.st.tongue.busy = Some((code, 0.0));
        self.dirty |= topic::SPEECH;
        let link = self.link.clone();
        util::thread("language", move || {
            let have: Texts = store::load(&file(code));
            let texts = tongue::missing(&have);
            // What is there from an earlier time counts too.
            let all = i18n::texts().len().max(1) as f32;
            let _ = std::fs::create_dir_all(util::data_dir().join("languages"));
            let have = Mutex::new((have, true));
            let keep = |v: Vec<(String, String)>| {
                let Ok(mut h) = have.lock() else { return };
                h.0.extend(v);
                h.1 = store::save(&file(code), &h.0).is_ok();
                link.send(Msg::Tongue(code, Step::Far(1.0 - tongue::missing(&h.0).len() as f32 / all)));
            };
            let head = head(&key);
            let ask = |model: &str, what: &str| web::ask(&format!("{}/{model}:generateContent", tongue::HOME), &head, what.as_bytes()).map_err(drop);
            let trouble = match models(&head) {
                Ok(m) => translate(&m, l.1, &texts, ask, BREATH, keep, || link.send(Msg::Tongue(code, Step::Wait))),
                Err(t) => Some(t),
            };
            let (mut have, mut kept) = have.into_inner().unwrap_or_default();
            if trouble.is_none() {
                have.insert(tongue::MADE_FOR.into(), env!("CARGO_PKG_VERSION").into());
                kept = store::save(&file(code), &have).is_ok();
            }
            let trouble = trouble.or((!kept).then(|| Trouble::Else(tr("It could not be saved").into())));
            link.send(Msg::Tongue(code, Step::Done(asked, trouble)));
        });
    }
    pub fn learned(&mut self, code: &'static str, s: Step) {
        self.dirty |= topic::SPEECH;
        let (asked, trouble) = match s {
            Step::Wait => return self.st.tongue.waits = true,
            Step::Far(f) => return (self.st.tongue.busy, self.st.tongue.waits) = (Some((code, f)), false),
            Step::Done(a, t) => (a, t),
        };
        (self.st.tongue.busy, self.st.tongue.waits) = (None, false);
        let ready = tongue::enough(&store::load(&file(code)));
        if ready && (asked || meant(&self.st.cfg.general.language, self.st.look.polish) == code) {
            // Read it anew, even if it is in use already.
            i18n::set_other(None);
            if asked {
                self.set(|c| c.general.language = code.into());
            }
            self.look();
            self.dirty |= topic::ALL;
        } else if let (true, Some(t)) = (asked, trouble) {
            let why = match t {
                Trouble::Key => tr("Gemini does not accept the key. You can change it in the settings.").to_string(),
                Trouble::Used => tr("What your Gemini account may use for now is used up. Try again later.").into(),
                Trouble::Place => tr("Gemini is not available where you are.").into(),
                Trouble::Else(s) => format!("{} {s}", tr("Gemini says:")),
                _ => tr("Gemini could not be reached.").into(),
            };
            self.say(tr("The language could not be translated"), &why);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Asks the real service with a key that is none; no text of ours is sent, for it refuses at the first question.
    #[test]
    #[ignore]
    fn a_wrong_key_is_told() {
        assert_eq!(models(&head("practice-key-that-is-none")), Err(Trouble::Key));
    }
    /// A service made up here. `answer`: which model, and the texts it is asked for.
    fn run(n: usize, answer: impl Fn(&str, usize) -> Result<(u32, String), ()> + Sync) -> (usize, Option<Trouble>, usize) {
        let texts: Vec<&'static str> = i18n::texts().into_iter().filter(|t| !t.contains("{}")).take(n).collect();
        let (got, waits) = (Mutex::new(vec![]), AtomicUsize::new(0));
        let ask = |model: &str, what: &str| {
            let n = what.split("array of ").nth(1).and_then(|s| s.split(' ').next()?.parse().ok()).unwrap();
            answer(model, n)
        };
        let models = ["light".to_string(), "quick".to_string()];
        let trouble = translate(&models, "Bengali", &texts, ask, Duration::ZERO, |v| got.lock().unwrap().extend(v), || drop(waits.fetch_add(1, Relaxed)));
        let mut got = got.into_inner().unwrap();
        got.sort();
        got.dedup();
        (got.len(), trouble, waits.into_inner())
    }
    fn good(n: usize) -> Result<(u32, String), ()> {
        let all = serde_json::Value::from(vec!["x"; n]).to_string();
        Ok((200, serde_json::json!({ "candidates": [{ "content": { "parts": [{ "text": all }] } }] }).to_string()))
    }
    #[test]
    fn every_text_comes_whatever_happens_on_the_way() {
        assert_eq!(run(200, |_, n| good(n)), (200, None, 0));
        // The light one has no time at all, so the other does it.
        assert_eq!(run(200, |m, n| if m == "light" { Ok((503, String::new())) } else { good(n) }).0, 200);
        // Long answers cannot be read.
        assert_eq!(run(200, |_, n| if n > 20 { Ok((200, "{}".into())) } else { good(n) }).0, 200);
    }
    #[test]
    fn it_ends_when_nothing_helps() {
        let (n, trouble, waits) = run(200, |_, _| Err(()));
        assert!(n == 0 && trouble == Some(Trouble::NoNetwork) && waits > 0);
        assert_eq!(run(200, |_, _| Ok((403, String::new()))), (0, Some(Trouble::Key), 0));
        // What came before is kept.
        let first = AtomicUsize::new(0);
        let (n, trouble, _) = run(200, |_, n| if first.fetch_add(1, Relaxed) == 0 { good(n) } else { Ok((429, String::new())) });
        assert_eq!((n, trouble), (tongue::PART, Some(Trouble::Used)));
    }
}