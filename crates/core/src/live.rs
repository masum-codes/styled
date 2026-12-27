//! Speaking in one language and having it typed in English: what is said to the live translation of Gemini, what it
//! answers, and how the pieces of an answer become text for somebody's field.
use serde_json::{json, Value};

/// How often a second the microphone is measured, in Hz, and how much goes out at a time: 100 ms.
pub const RATE: usize = 16_000;
pub const PIECE: usize = RATE / 10;
pub const MODEL: &str = "gemini-4-live-translate";
/// Under this name the key is kept.
pub const KEY: &str = "gemini";
pub const HOST: &str = "generativelanguage.googleapis.com";
pub const PATH: &str = "/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";

/// What there is to tell while somebody speaks.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// It listens and is connected.
    Ready,
    /// 0–1.
    Level(f32),
    /// More of what was said, in the language it was said in.
    Heard(String),
    /// More of the translation.
    English(String),
    /// What comes next begins a new sentence.
    Turn,
    /// Nothing more comes.
    Over(Option<Trouble>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    NoMicrophone,
    /// It is there, but gives nothing at all: muted, or not allowed.
    Silent,
    NoNetwork,
    Key,
    /// Nothing is left of what the account may do for now.
    Used,
    /// Not where the user is.
    Place,
    /// It has been going on for as long as it may.
    Long,
    Else(String),
}

/// What can be spoken: the code, the name, and what it calls itself. In the order of the names.
#[rustfmt::skip]
pub const LANGUAGES: [(&str, &str, &str); 77] = [
    ("af", "Afrikaans", "Afrikaans"),
    ("ak", "Akan", "Akan"),
    ("sq", "Albanian", "Shqip"),
    ("am", "Amharic", "አማርኛ"),
    ("ar", "Arabic", "العربية"),
    ("hy", "Armenian", "Հայերեն"),
    ("az", "Azerbaijani", "Azərbaycanca"),
    ("eu", "Basque", "Euskara"),
    ("be", "Belarusian", "Беларуская"),
    ("bn", "Bengali", "বাংলা"),
    ("bg", "Bulgarian", "Български"),
    ("my", "Burmese", "မြန်မာ"),
    ("ca", "Catalan", "Català"),
    ("zh-Hans", "Chinese", "中文"),
    ("hr", "Croatian", "Hrvatski"),
    ("cs", "Czech", "Čeština"),
    ("da", "Danish", "Dansk"),
    ("nl", "Dutch", "Nederlands"),
    ("en", "English", "English"),
    ("et", "Estonian", "Eesti"),
    ("fil", "Filipino", "Filipino"),
    ("fi", "Finnish", "Suomi"),
    ("fr", "French", "Français"),
    ("gl", "Galician", "Galego"),
    ("ka", "Georgian", "ქართული"),
    ("de", "German", "Deutsch"),
    ("el", "Greek", "Ελληνικά"),
    ("gu", "Gujarati", "ગુજરાતી"),
    ("ha", "Hausa", "Hausa"),
    ("he", "Hebrew", "עברית"),
    ("hi", "Hindi", "हिन्दी"),
    ("hu", "Hungarian", "Magyar"),
    ("is", "Icelandic", "Íslenska"),
    ("id", "Indonesian", "Bahasa Indonesia"),
    ("it", "Italian", "Italiano"),
    ("ja", "Japanese", "日本語"),
    ("jv", "Javanese", "Basa Jawa"),
    ("kn", "Kannada", "ಕನ್ನಡ"),
    ("kk", "Kazakh", "Қазақша"),
    ("km", "Khmer", "ខ្មែរ"),
    ("rw", "Kinyarwanda", "Ikinyarwanda"),
    ("ko", "Korean", "한국어"),
    ("lo", "Lao", "ລາວ"),
    ("lv", "Latvian", "Latviešu"),
    ("lt", "Lithuanian", "Lietuvių"),
    ("mk", "Macedonian", "Македонски"),
    ("ms", "Malay", "Bahasa Melayu"),
    ("ml", "Malayalam", "മലയാളം"),
    ("mr", "Marathi", "मराठी"),
    ("mn", "Mongolian", "Монгол"),
    ("ne", "Nepali", "नेपाली"),
    ("no", "Norwegian", "Norsk"),
    ("fa", "Persian", "فارسی"),
    ("pl", "Polish", "Polski"),
    ("pt-BR", "Portuguese (Brazil)", "Português"),
    ("pt-PT", "Portuguese (Portugal)", "Português"),
    ("pa", "Punjabi", "ਪੰਜਾਬੀ"),
    ("ro", "Romanian", "Română"),
    ("ru", "Russian", "Русский"),
    ("sr", "Serbian", "Српски"),
    ("sd", "Sindhi", "سنڌي"),
    ("si", "Sinhala", "සිංහල"),
    ("sk", "Slovak", "Slovenčina"),
    ("sl", "Slovenian", "Slovenščina"),
    ("es", "Spanish", "Español"),
    ("su", "Sundanese", "Basa Sunda"),
    ("sw", "Swahili", "Kiswahili"),
    ("sv", "Swedish", "Svenska"),
    ("ta", "Tamil", "தமிழ்"),
    ("te", "Telugu", "తెలుగు"),
    ("th", "Thai", "ไทย"),
    ("tr", "Turkish", "Türkçe"),
    ("uk", "Ukrainian", "Українська"),
    ("ur", "Urdu", "اردو"),
    ("uz", "Uzbek", "Oʻzbekcha"),
    ("vi", "Vietnamese", "Tiếng Việt"),
    ("zu", "Zulu", "isiZulu"),
];
/// None for a code that is empty or not known: then it finds out by itself.
pub fn language(code: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    LANGUAGES.iter().find(|l| l.0 == code)
}

/// The service has no field for the language that is spoken, so it is told in words.
pub fn setup(code: &str) -> String {
    let who = match language(code) {
        Some((c, name, _)) => format!("The speaker talks {name} ({c}). Hear everything as {name}, not as a language that sounds like it. They talk"),
        None => "The speaker may use any language, and may change it. They talk".into(),
    };
    json!({ "setup": {
        "model": format!("models/{MODEL}"),
        "inputAudioTranscription": {},
        "outputAudioTranscription": {},
        "systemInstruction": { "parts": [{ "text": format!("{who} in an everyday way, often with a regional accent and with English words mixed in. Translate the meaning faithfully into natural written English. Keep names, numbers and English words as they were said.") }] },
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            // What is said in English already is wanted as well.
            "translationConfig": { "targetLanguageCode": "en", "echoTargetLanguage": true }
        }
    }})
    .to_string()
}
pub fn audio(v: &[i16]) -> String {
    let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    format!(r#"{{"realtimeInput":{{"audio":{{"data":"{}","mimeType":"audio/pcm;rate={RATE}"}}}}}}"#, base64(&b))
}
pub const END: &str = r#"{"realtimeInput":{"audioStreamEnd":true}}"#;

fn base64(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// What one of its messages means. The spoken translation is in there too, and is let go.
pub fn read(json: &str) -> Vec<Told> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    let mut out = vec![];
    if v.get("setupComplete").is_some() {
        out.push(Told::Ready);
    }
    let c = &v["serverContent"];
    let words = |k: &str| c[k]["text"].as_str().filter(|t| !t.is_empty()).map(str::to_string);
    out.extend(words("inputTranscription").map(Told::Heard));
    out.extend(words("outputTranscription").map(Told::English));
    if c["turnComplete"] == true || c["generationComplete"] == true {
        out.push(Told::Turn);
    }
    if v.get("goAway").is_some() {
        out.push(Told::Over(Some(Trouble::Long)));
    }
    if let Some(e) = v.get("error") {
        out.push(Told::Over(Some(why(e["code"].as_u64().unwrap_or(0) as u32, e["message"].as_str().unwrap_or("")))));
    }
    out
}
/// Why it has hung up, by the number of the answer or of the end, and by what it said about it.
pub fn why(code: u32, said: &str) -> Trouble {
    let low = said.to_lowercase();
    let has = |all: &[&str]| all.iter().any(|w| low.contains(w));
    match code {
        _ if has(&["location is not supported", "region"]) => Trouble::Place,
        _ if has(&["quota", "exhausted", "billing", "credit", "rate limit"]) => Trouble::Used,
        _ if has(&["api key", "api_key", "unauthenticated", "credential", "unregistered callers"]) => Trouble::Key,
        401 | 403 => Trouble::Key,
        402 | 429 => Trouble::Used,
        _ => Trouble::Else(said.trim().chars().take(160).collect()),
    }
}

/// Puts the pieces together, so that they can be typed one after the other.
#[derive(Default)]
pub struct Typist {
    last: Option<char>,
    turn: bool,
}
impl Typist {
    pub fn turn(&mut self) {
        self.turn = true;
    }
    /// What to type for the next piece. Never a line break: in many a field that sends what is there.
    pub fn add(&mut self, t: &str) -> String {
        let mut out = String::new();
        let first = t.chars().next();
        let apart = first.is_some_and(|f| f.is_alphanumeric() || "\"'“‘(".contains(f));
        // Within a sentence the spaces come along. Between two of them there may be none.
        let ended = self.last.is_some_and(|l| ".!?…".contains(l)) && first.is_some_and(char::is_uppercase);
        if self.last.is_some_and(|l| !l.is_whitespace()) && apart && (std::mem::take(&mut self.turn) || ended) {
            out.push(' ');
            self.last = Some(' ');
        }
        self.turn = false;
        for c in t.chars() {
            let c = if c.is_whitespace() || c.is_control() { ' ' } else { c };
            if c == ' ' && self.last.is_none_or(|l| l == ' ') {
                continue;
            }
            out.push(c);
            self.last = Some(c);
        }
        out
    }
}
/// The end of a text, from the beginning of a word.
pub fn tail(t: &str, most: usize) -> String {
    let n = t.chars().count();
    if n <= most {
        return t.trim().into();
    }
    let rest: String = t.chars().skip(n - most).collect();
    format!("…{}", rest.split_once(' ').map_or(rest.as_str(), |r| r.1).trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sound_is_packed_as_it_should() {
        assert_eq!((base64(b""), base64(b"f"), base64(b"fo"), base64(b"foo"), base64(b"foobar")), ("".into(), "Zg==".into(), "Zm8=".into(), "Zm9v".into(), "Zm9vYmFy".into()));
        let v: Value = serde_json::from_str(&audio(&[1, -1])).unwrap();
        assert_eq!((v["realtimeInput"]["audio"]["data"].as_str(), v["realtimeInput"]["audio"]["mimeType"].as_str()), (Some("AQD//w=="), Some("audio/pcm;rate=16000")));
        let s: Value = serde_json::from_str(&setup("")).unwrap();
        assert_eq!(s["setup"]["generationConfig"]["translationConfig"]["targetLanguageCode"], "en");
        assert!(serde_json::from_str::<Value>(END).is_ok());
        assert!(setup("bn").contains("talks Bengali (bn)"));
        assert!(!setup("").contains("Bengali") && setup("") == setup("no such"), "it is to find out the language by itself");
        let mut codes: Vec<_> = LANGUAGES.iter().map(|l| l.0).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), LANGUAGES.len());
        assert!(LANGUAGES.is_sorted_by_key(|l| l.1));
    }
    #[test]
    fn answers_are_understood() {
        assert_eq!(read(r#"{"setupComplete":{}}"#), [Told::Ready]);
        assert_eq!(read(r#"{"serverContent":{"inputTranscription":{"text":"আমি ভালো","languageCode":"bn"},"outputTranscription":{"text":" I am"}}}"#), [Told::Heard("আমি ভালো".into()), Told::English(" I am".into())]);
        assert_eq!(read(r#"{"serverContent":{"modelTurn":{"parts":[{"inlineData":{"data":"AAAA"}}]}}}"#), []);
        assert_eq!(read(r#"{"serverContent":{"turnComplete":true}}"#), [Told::Turn]);
        assert_eq!(read(r#"{"goAway":{"timeLeft":"50s"}}"#), [Told::Over(Some(Trouble::Long))]);
        assert_eq!(read("nonsense"), []);
    }
    #[test]
    fn what_went_wrong() {
        assert_eq!(why(1007, "API key not valid. Please pass a valid API key."), Trouble::Key);
        assert_eq!(why(1011, "You exceeded your current quota"), Trouble::Used);
        assert_eq!(why(1007, "User location is not supported for the API use."), Trouble::Place);
        assert_eq!((why(403, ""), why(429, "")), (Trouble::Key, Trouble::Used));
        assert_eq!(why(1011, "Internal error"), Trouble::Else("Internal error".into()));
    }
    #[test]
    fn pieces_become_sentences() {
        let mut t = Typist::default();
        let mut all = String::new();
        for p in [" I am", " going", " home", ".\n"] {
            all += &t.add(p);
        }
        t.turn();
        all += &t.add("What about you");
        all += &t.add("?");
        all += &t.add("Come soon");
        t.turn();
        all += &t.add(", please");
        assert_eq!(all, "I am going home. What about you? Come soon, please");
        assert!(!t.add("a\r\n\r\nb").contains(['\r', '\n']));
    }
    #[test]
    fn only_the_end_is_shown() {
        assert_eq!((tail("one two three", 20), tail("one two three", 9)), ("one two three".into(), "…three".into()));
    }
}
