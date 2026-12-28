//! Having the texts of the interface translated by Gemini, into a language that is not built in. It gets these texts and nothing else.
use crate::i18n;
use crate::live::LANGUAGES;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const HOME: &str = "https://generativelanguage.googleapis.com/v1beta/models";
/// If the list of models cannot be understood.
const USUAL: [&str; 2] = ["gemini-3.5-flash-lite", "gemini-3.8-flash"];
/// So many texts at a time: an answer that is too long takes long and may be cut off, and a free key has only so many questions.
pub const PART: usize = 60;
/// Under this name the file says for which version it was made. No text is called that.
pub const MADE_FOR: &str = "";

/// What Gemini can write, besides those it can also hear: the code, the name, and what it calls itself.
#[rustfmt::skip]
const MORE: [Named; 66] = [
    ("as", "Assamese", "অসমীয়া"),
    ("ay", "Aymara", "Aymar aru"),
    ("bm", "Bambara", "Bamanankan"),
    ("ba", "Bashkir", "Башҡортса"),
    ("bho", "Bhojpuri", "भोजपुरी"),
    ("bs", "Bosnian", "Bosanski"),
    ("br", "Breton", "Brezhoneg"),
    ("yue", "Cantonese", "粵語"),
    ("ceb", "Cebuano", "Cebuano"),
    ("zh-Hant", "Chinese (Traditional)", "繁體中文"),
    ("cv", "Chuvash", "Чӑвашла"),
    ("co", "Corsican", "Corsu"),
    ("dv", "Dhivehi", "ދިވެހި"),
    ("dz", "Dzongkha", "རྫོང་ཁ"),
    ("eo", "Esperanto", "Esperanto"),
    ("ee", "Ewe", "Eʋegbe"),
    ("fo", "Faroese", "Føroyskt"),
    ("fy", "Frisian", "Frysk"),
    ("lg", "Ganda", "Luganda"),
    ("gn", "Guarani", "Avañe'ẽ"),
    ("ht", "Haitian Creole", "Kreyòl ayisyen"),
    ("haw", "Hawaiian", "ʻŌlelo Hawaiʻi"),
    ("hmn", "Hmong", "Hmoob"),
    ("ig", "Igbo", "Igbo"),
    ("ilo", "Ilocano", "Ilokano"),
    ("ga", "Irish", "Gaeilge"),
    ("rn", "Kirundi", "Ikirundi"),
    ("kok", "Konkani", "कोंकणी"),
    ("ku", "Kurdish (Kurmanji)", "Kurdî"),
    ("ckb", "Kurdish (Sorani)", "کوردیی ناوەندی"),
    ("ky", "Kyrgyz", "Кыргызча"),
    ("la", "Latin", "Latina"),
    ("ln", "Lingala", "Lingála"),
    ("lb", "Luxembourgish", "Lëtzebuergesch"),
    ("mai", "Maithili", "मैथिली"),
    ("mg", "Malagasy", "Malagasy"),
    ("mt", "Maltese", "Malti"),
    ("mi", "Maori", "Te reo Māori"),
    ("mni", "Meitei", "ꯃꯩꯇꯩꯂꯣꯟ"),
    ("oc", "Occitan", "Occitan"),
    ("or", "Odia", "ଓଡ଼ିଆ"),
    ("om", "Oromo", "Afaan Oromoo"),
    ("ps", "Pashto", "پښتو"),
    ("qu", "Quechua", "Runasimi"),
    ("sm", "Samoan", "Gagana Sāmoa"),
    ("sa", "Sanskrit", "संस्कृतम्"),
    ("gd", "Scottish Gaelic", "Gàidhlig"),
    ("nso", "Sepedi", "Sepedi"),
    ("sr-Latn", "Serbian (Latin)", "Srpski"),
    ("st", "Sesotho", "Sesotho"),
    ("sn", "Shona", "chiShona"),
    ("so", "Somali", "Soomaali"),
    ("tg", "Tajik", "Тоҷикӣ"),
    ("tt", "Tatar", "Татарча"),
    ("bo", "Tibetan", "བོད་སྐད་"),
    ("ti", "Tigrinya", "ትግርኛ"),
    ("to", "Tongan", "Lea faka-Tonga"),
    ("ts", "Tsonga", "Xitsonga"),
    ("tn", "Tswana", "Setswana"),
    ("tk", "Turkmen", "Türkmençe"),
    ("ug", "Uyghur", "ئۇيغۇرچە"),
    ("cy", "Welsh", "Cymraeg"),
    ("wo", "Wolof", "Wolof"),
    ("xh", "Xhosa", "isiXhosa"),
    ("yi", "Yiddish", "ייִדיש"),
    ("yo", "Yoruba", "Yorùbá"),
];
pub type Named = (&'static str, &'static str, &'static str);

/// Every language the interface can have, in the order of the names.
pub fn all() -> impl Iterator<Item = &'static Named> {
    static ALL: OnceLock<Vec<&'static Named>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v: Vec<_> = LANGUAGES.iter().chain(&MORE).collect();
        v.sort_by_key(|l| l.1);
        v
    })
    .iter()
    .copied()
}
pub fn language(code: &str) -> Option<&'static Named> {
    all().find(|l| l.0 == code)
}
/// Whether this is looked for: by its name, by what it is called here, by what it calls itself, or by its code.
pub fn found(l: &Named, here: &str, words: &str) -> bool {
    let low = |s: &str| s.chars().map(crate::search::fold).collect::<String>();
    let text = low(&format!("{} {here} {} {}", l.1, l.2, l.0));
    low(words).split_whitespace().all(|w| text.contains(w))
}
/// The code for what Windows says, such as `bn-BD`.
pub fn like(tag: &str) -> Option<&'static str> {
    let low = tag.to_lowercase();
    let part = low.split('-').next().filter(|p| !p.is_empty())?;
    let part = match part {
        "nb" | "nn" => "no",
        "tl" => "fil",
        p => p,
    };
    let low = match low.as_str() {
        "zh-tw" | "zh-hk" | "zh-mo" => "zh-hant".to_string(),
        _ if low.starts_with("sr-latn") => "sr-latn".into(),
        _ if low.starts_with("zh-hant") => "zh-hant".into(),
        _ => low.clone(),
    };
    // Written like it, or the first that is spoken the same.
    let of = |c: &str| c.to_lowercase();
    all().find(|l| of(l.0) == low).or_else(|| all().find(|l| of(l.0) == part)).or_else(|| all().find(|l| of(l.0).split('-').next() == Some(part))).map(|l| l.0)
}
/// What is known of a language: the English, and what it is there.
pub type Texts = BTreeMap<String, String>;

/// Whether this can stand for the English: as many places to fill in, one line, and not a story.
pub fn fits(en: &str, other: &str) -> bool {
    let places = |s: &str| s.matches("{}").count();
    !other.trim().is_empty() && !other.contains(['\n', '\r']) && places(en) == places(other) && other.chars().count() <= en.chars().count() * 4 + 40
}
/// What still has no words there.
pub fn missing(have: &Texts) -> Vec<&'static str> {
    i18n::texts().into_iter().filter(|t| !have.get(*t).is_some_and(|o| fits(t, o))).collect()
}
/// Enough of it to be used; single texts may have been refused.
pub fn enough(have: &Texts) -> bool {
    missing(have).len() * 10 <= i18n::texts().len()
}

/// The models to ask, from the list the service gives: the newest of the light ones, which answer at once and may be asked
/// often with a free key, and after it the newest of the quick ones, which think first.
pub fn models(list: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(list).unwrap_or_default();
    let version = |n: &str, kind: &str| -> Option<(u32, u32)> {
        let n = n.strip_prefix("gemini-")?.strip_suffix(kind)?;
        let (a, b) = n.split_once('.').unwrap_or((n, "0"));
        Some((a.parse().ok()?, b.parse().ok()?))
    };
    let able = |m: &&Value| m["supportedGenerationMethods"].as_array().is_none_or(|a| a.iter().any(|x| x == "generateContent"));
    let names: Vec<&str> = v["models"].as_array().into_iter().flatten().filter(able).filter_map(|m| m["name"].as_str()?.strip_prefix("models/")).collect();
    let newest = |kind: &str| names.iter().filter_map(|n| Some((version(n, kind)?, *n))).max().map(|m| m.1.to_string());
    let found: Vec<String> = ["-flash-lite", "-flash"].into_iter().filter_map(newest).collect();
    if found.is_empty() { USUAL.map(String::from).into() } else { found }
}
/// What to ask, for a language by its English name.
pub fn ask(language: &str, texts: &[&str]) -> String {
    let how = format!(
        "These are the texts of a Windows 11 desktop shell called Styled: buttons, settings, menus, short notes. Translate each from English into {language}, \
         the way Windows itself would say it: short, natural, polite. Keep every {{}} exactly, for something is filled in there. Keep names of products, \
         keys such as Win + V, addresses and file names as they are. Mon, Tue and so on are short names of weekdays; January to December are months. \
         Answer with a JSON array of {} strings in the same order, and nothing else.\n{}",
        texts.len(),
        Value::from(texts.to_vec())
    );
    json!({ "contents": [{ "role": "user", "parts": [{ "text": how }] }], "generationConfig": { "responseMimeType": "application/json" } }).to_string()
}
/// The texts out of the answer; nothing if it is not one for each.
pub fn read(answer: &str, texts: &[&str]) -> Option<Vec<(String, String)>> {
    let v: Value = serde_json::from_str(answer).ok()?;
    let parts = v["candidates"][0]["content"]["parts"].as_array()?;
    // What it thought on the way is marked as such.
    let said: String = parts.iter().filter(|p| p["thought"] != true).filter_map(|p| p["text"].as_str()).collect();
    let said = said.trim().trim_start_matches("```json").trim_matches('`').trim();
    let all: Vec<String> = serde_json::from_str(said).ok()?;
    (all.len() == texts.len()).then(|| texts.iter().zip(all).filter(|(t, o)| fits(t, o)).map(|(t, o)| (t.to_string(), o.trim().to_string())).collect())
}
/// What the service says is wrong.
pub fn complaint(answer: &str) -> String {
    serde_json::from_str::<Value>(answer).ok().and_then(|v| v["error"]["message"].as_str().map(str::to_string)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_language_is_there_once_and_can_be_found() {
        let mut codes: Vec<_> = all().map(|l| l.0).collect();
        let n = codes.len();
        codes.sort();
        codes.dedup();
        assert_eq!((codes.len(), n), (n, LANGUAGES.len() + MORE.len()));
        let known = i18n::texts();
        assert_eq!(all().filter(|l| !known.contains(&l.1)).map(|l| l.1).collect::<Vec<_>>(), [""; 0], "without a Polish name");
        let by = |w: &str| all().filter(|l| found(l, "", w)).map(|l| l.0).collect::<Vec<_>>();
        assert_eq!((by("beng"), by("বাংলা"), by("ESPAN"), by("chinese trad")), (vec!["bn"], vec!["bn"], vec!["es"], vec!["zh-Hant"]));
        assert!(by("").len() == n && by("no such").is_empty());
        assert!(found(language("de").unwrap(), "niemiecki", "niem"));
    }
    #[test]
    fn what_windows_speaks_is_found() {
        let all = ["bn-BD", "en-US", "pl-PL", "pt-PT", "pt-AO", "zh-CN", "zh-TW", "nb-NO", "sr-Latn-RS", "sr-Cyrl-RS", "de", "", "xx-YY"].map(like);
        assert_eq!(all, [Some("bn"), Some("en"), Some("pl"), Some("pt-PT"), Some("pt-BR"), Some("zh-Hans"), Some("zh-Hant"), Some("no"), Some("sr-Latn"), Some("sr"), Some("de"), None, None]);
    }
    #[test]
    fn the_newest_light_and_quick_models_are_taken() {
        let m = |n: &str, how: &str| json!({ "name": format!("models/{n}"), "supportedGenerationMethods": [how] });
        let list = json!({ "models": [m("gemini-3.5-flash", "generateContent"), m("gemini-3.10-flash", "generateContent"), m("gemini-3.9-flash-lite", "generateContent"), m("gemini-4-flash", "bidiGenerateContent"), m("gemini-9-pro", "generateContent"), m("x", "generateContent")] });
        assert_eq!(models(&list.to_string()), ["gemini-3.9-flash-lite", "gemini-3.10-flash"]);
        assert!(models("{}") == USUAL && models("no") == USUAL);
    }
    #[test]
    fn only_what_fits_is_taken_from_an_answer() {
        let t = ["Close", "Styled {} is here", "Open"];
        let say = |s: &str| json!({ "candidates": [{ "content": { "parts": [{ "text": "hm", "thought": true }, { "text": s }] } }] }).to_string();
        let got = read(&say("```json\n[\"বন্ধ করুন\", \"Styled এসেছে\", \" খুলুন \"]\n```"), &t).unwrap();
        assert_eq!(got, [("Close".to_string(), "বন্ধ করুন".to_string()), ("Open".into(), "খুলুন".into())], "the one that has lost its place to fill in is left out");
        assert!(read(&say("[\"a\", \"b\"]"), &t).is_none() && read("{}", &t).is_none() && read(&say("sorry"), &t).is_none());
        assert_eq!(complaint(r#"{"error": {"message": "API key not valid."}}"#), "API key not valid.");
    }
    #[test]
    fn the_question_has_every_text_and_the_count() {
        let q: Value = serde_json::from_str(&ask("Bengali", &["Say \"no\"", "Win + V"])).unwrap();
        let t = q["contents"][0]["parts"][0]["text"].as_str().unwrap();
        assert!(t.contains("into Bengali") && t.contains("array of 2 strings") && t.contains(r#"["Say \"no\"","Win + V"]"#) && t.contains("every {} exactly"));
    }
    #[test]
    fn a_language_is_ready_when_nearly_all_is_there() {
        let mut have: Texts = i18n::texts().into_iter().map(|t| (t.to_string(), t.to_string())).collect();
        assert!(missing(&have).is_empty() && enough(&have));
        have.insert("Close".into(), String::new());
        assert_eq!(missing(&have), ["Close"]);
        assert!(enough(&have) && !enough(&Texts::new()));
        assert!(!i18n::texts().contains(&MADE_FOR));
    }
}
