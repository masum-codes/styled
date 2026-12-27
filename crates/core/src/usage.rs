//! How much of an AI plan is used up, read from what the tools leave on this PC.
use crate::config::{Ai, Number, Seat};
use crate::date::{Date, DAY};
use crate::i18n::tr;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// What is limited, when it is not simply everything: a model, a feature.
    pub label: String,
    /// Per cent.
    pub used: f32,
    /// Unix seconds; 0 when nobody said.
    pub resets_at: i64,
    pub length: i64,
}

/// One account somewhere.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Stays the same from one reading to the next, whoever did the reading.
    pub id: String,
    pub name: String,
    /// Whose service it is; may be the same as the name.
    pub maker: String,
    pub windows: Vec<Window>,
    /// When the numbers were written, Unix seconds.
    pub seen: i64,
    /// How often a limit can still be reset by hand.
    pub spare: u32,
}

/// Something worth telling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    NearlyOut,
    Fresh,
}
const NEARLY: f32 = 90.0;

/// What happened between two readings of the same limit, in per cent.
pub fn turn(was: f32, is: f32) -> Option<Turn> {
    match (was >= NEARLY, is >= NEARLY) {
        (false, true) => Some(Turn::NearlyOut),
        (true, false) if is < was / 2.0 => Some(Turn::Fresh),
        _ => None,
    }
}

impl Window {
    /// The window as of `now`: after its reset nothing is used.
    pub fn current(&self, now: i64) -> Window {
        let over = self.resets_at > 0 && now >= self.resets_at;
        Window { used: if over { 0.0 } else { self.used }, ..self.clone() }
    }
    /// How much of its time has gone by, 0–1.
    pub fn gone(&self, now: i64) -> Option<f32> {
        let left = self.resets_at - now;
        (self.length > 0 && left > 0 && left <= self.length).then_some(1.0 - left as f32 / self.length as f32)
    }
    /// In how many seconds it will be used up, if things go on like this and that is before the reset.
    pub fn runs_out(&self, now: i64) -> Option<i64> {
        let left = self.resets_at - now;
        let gone = self.length - left;
        // The first moments of a window say little about the rest.
        if left <= 0 || gone <= self.length / 20 || self.used <= 1.0 {
            return None;
        }
        let empty = ((100.0 - self.used) * gone as f32 / self.used) as i64;
        (empty < left).then_some(empty.max(0))
    }
}

impl Plan {
    /// The one number that stands for the whole plan.
    pub fn main(&self, which: Number, now: i64) -> Option<Window> {
        // A limit on everything says more than one on a single model.
        let whole: Vec<_> = self.windows.iter().filter(|w| w.label.is_empty()).collect();
        let from = if whole.is_empty() { self.windows.iter().collect() } else { whole };
        let from = from.into_iter().map(|w| w.current(now));
        match which {
            Number::Fullest => from.max_by(|a, b| a.used.total_cmp(&b.used)),
            Number::Session => from.min_by_key(|w| w.length),
            Number::Week => from.min_by_key(|w| (w.length - 7 * DAY).abs()),
        }
    }
}

/// Where each account is shown. Unless told otherwise, the first account of each of the first three
/// services is on the bar.
pub fn seats(cfg: &Ai, plans: &[Plan]) -> Vec<Seat> {
    let mut makers: Vec<&str> = vec![];
    plans
        .iter()
        .map(|p| {
            let first = !makers.contains(&p.maker.as_str());
            if first {
                makers.push(&p.maker);
            }
            cfg.accounts.get(&p.id).copied().unwrap_or(if first && makers.len() <= 3 { Seat::Bar } else { Seat::Panel })
        })
        .collect()
}

/// The same account can be read in more than one way: keep the newest numbers, in the order of first sight.
pub fn merge(all: Vec<Plan>) -> Vec<Plan> {
    let mut out: Vec<Plan> = vec![];
    for p in all {
        match out.iter_mut().find(|o| o.id == p.id) {
            Some(o) if p.seen > o.seen => *o = p,
            Some(_) => {}
            None => out.push(p),
        }
    }
    out
}

fn num(v: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|k| v.get(k)).and_then(|x| x.as_f64().or_else(|| x.as_str()?.parse().ok()))
}
/// Whole seconds, within reason: what is read may be anything.
fn secs(n: f64) -> i64 {
    n.clamp(0.0, 1e11) as i64
}
fn length(minutes: Option<f64>) -> i64 {
    secs(minutes.unwrap_or(0.0) * 60.0)
}
/// A moment as Unix seconds, or written out: `2026-12-26T17:50:51.000Z`.
fn moment(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_f64() {
        // Some count in thousandths.
        return Some(secs(if n > 1e11 { n / 1000.0 } else { n }));
    }
    let s = v.as_str()?;
    let day = Date::parse(s.get(..10)?)?;
    let part = |r: std::ops::Range<usize>| s.get(r).and_then(|x| x.parse::<i64>().ok());
    let mut t = day.days() * DAY;
    if s.len() > 10 {
        t += part(11..13)? * 3600 + part(14..16)? * 60 + part(17..19).unwrap_or(0);
    }
    // `+02:00` at the end.
    let zone = s.len().checked_sub(6).and_then(|i| s.get(i..)).filter(|z| s.len() > 19 && z.starts_with(['+', '-']) && z.as_bytes()[3] == b':');
    if let Some(z) = zone {
        let away = z.get(1..3)?.parse::<i64>().ok()? * 3600 + z.get(4..6)?.parse::<i64>().ok()? * 60;
        t -= if z.starts_with('-') { -away } else { away };
    }
    Some(t)
}

/// What Claude Code passes to a status line command on stdin.
pub fn claude(json: &str, seen: i64) -> Option<Plan> {
    let v: Value = serde_json::from_str(json).ok()?;
    let limits = v.get("rate_limits")?;
    let win = |k: &str, length: i64| {
        let w = limits.get(k)?;
        Some(Window { label: String::new(), used: num(w, &["used_percentage"])? as f32, resets_at: secs(num(w, &["resets_at"])?), length })
    };
    let windows: Vec<_> = [win("five_hour", 5 * 3600), win("seven_day", 7 * DAY)].into_iter().flatten().collect();
    (!windows.is_empty()).then(|| Plan { id: "claude".into(), name: "Claude".into(), maker: "Claude".into(), windows, seen, spare: 0 })
}

/// What Claude Code answers to `claude -p /usage --output-format json`. It writes for people, in local time, which is `away`
/// seconds ahead of UTC:
/// `Current session: 17% used · 4h 20m of 5h · resets Dec 26, 9:50am (Asia/Dhaka)`
pub fn claude_says(json: &str, now: i64, away: i64) -> Option<Plan> {
    let v: Value = serde_json::from_str(json).ok()?;
    let windows: Vec<_> = v.get("result")?.as_str()?.lines().filter_map(|l| claude_line(l.trim(), now + away)).map(|w| Window { resets_at: if w.resets_at > 0 { w.resets_at - away } else { 0 }, ..w }).collect();
    (!windows.is_empty()).then(|| Plan { windows, seen: now, ..waiting() })
}
fn claude_line(l: &str, now: i64) -> Option<Window> {
    let (what, rest) = l.split_once(':')?;
    let (label, length) = match what {
        "Current session" => ("", 5 * 3600),
        _ => {
            let of = what.strip_prefix("Current week")?.trim().trim_matches(['(', ')']);
            (if of == "all models" { "" } else { of }, 7 * DAY)
        }
    };
    let used = rest.split_once("% used")?.0.trim().parse::<f32>().ok()?.clamp(0.0, 100.0);
    let resets_at = rest.split_once("resets ").and_then(|(_, t)| local_moment(t.split(" (").next()?, now)).unwrap_or(0);
    Some(Window { label: label.into(), used, resets_at, length })
}
/// `Dec 26, 9:50am`, `Dec 28, 7pm` or only `9:50am`: the next time it is that late.
fn local_moment(s: &str, now: i64) -> Option<i64> {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let s = s.replace(" at ", ", ");
    let (day, time) = match s.split_once(',') {
        Some((d, t)) => (Some(d.trim()), t.trim()),
        None => (None, s.trim()),
    };
    let time = time.to_lowercase();
    let (clock, late) = match (time.strip_suffix("am"), time.strip_suffix("pm")) {
        (Some(t), _) => (t.trim(), Some(false)),
        (_, Some(t)) => (t.trim(), Some(true)),
        _ => (time.as_str(), None),
    };
    let (h, m) = clock.split_once(':').unwrap_or((clock, "0"));
    let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
    if late.is_some() && !(1..=12).contains(&h) {
        return None;
    }
    let h = late.map_or(h, |late| h % 12 + if late { 12 } else { 0 });
    if !(0..24).contains(&h) || !(0..60).contains(&m) {
        return None;
    }
    let today = Date::of(now);
    let at = |d: Date| d.days() * DAY + h * 3600 + m * 60;
    let Some(day) = day else {
        let t = at(today);
        return Some(if t < now - 60 { t + DAY } else { t });
    };
    let (month, d) = day.split_once(' ')?;
    let month = MONTHS.iter().position(|m| month.starts_with(m))? as u8 + 1;
    let d = d.trim().parse::<u8>().ok().filter(|d| (1..=31).contains(d))?;
    // Nobody says the year. At its end the reset is in the next one.
    [today.y, today.y + 1].map(|y| at(Date::new(y, month, d))).into_iter().find(|t| *t > now - 30 * DAY)
}
/// What `claude auth status` tells.
pub fn signed_out(json: &str) -> bool {
    serde_json::from_str::<Value>(json).is_ok_and(|v| v.get("loggedIn").and_then(Value::as_bool) == Some(false))
}
/// The answer of Codex to `account/rateLimits/read`.
pub fn codex_says(v: &Value, now: i64) -> Option<Plan> {
    let r = v.get("result")?;
    let mut p = codex(&serde_json::json!({ "rate_limits": r.get("rateLimits")? }).to_string(), now)?;
    p.spare = r.pointer("/rateLimitResetCredits/availableCount").and_then(Value::as_u64).unwrap_or(0) as u32;
    Some(p)
}

/// What `agy usage --json` tells. Its makers do not say what that looks like, only how the limits look that they pass
/// to a status line, so nothing else is taken for a number: rather none than a wrong one.
pub fn antigravity_says(json: &str, now: i64) -> Option<Plan> {
    fn collect(name: &str, v: &Value, now: i64, deep: u32, out: &mut Vec<Window>) {
        let left = num(v, &["remaining_fraction", "remainingFraction"]).filter(|f| (0.0..=1.0).contains(f));
        if let Some(left) = left {
            let name = ["id", "bucket_id", "bucketId", "name"].iter().find_map(|k| v.get(k)?.as_str()).unwrap_or(name).to_lowercase();
            let (kind, length) = match () {
                _ if name.contains("week") => (tr("Week"), 7 * DAY),
                _ if ["5h", "5-h", "5_h", "five", "session"].iter().any(|k| name.contains(k)) => (tr("Session"), 5 * 3600),
                _ => ("", 0),
            };
            let resets_at = ["reset_time", "resetTime"].iter().find_map(|k| moment(v.get(k)?)).or_else(|| num(v, &["reset_in_seconds", "resetInSeconds"]).map(|s| now + secs(s)));
            // `gemini-weekly`: what comes first is the group of models.
            let group = name.split(['-', '_', ' ']).next().unwrap_or_default();
            let mut group: String = group.chars().take(1).flat_map(char::to_uppercase).chain(group.chars().skip(1)).collect();
            if !kind.is_empty() {
                group = format!("{group}: {kind}");
            }
            out.push(Window { label: group, used: ((1.0 - left) * 100.0) as f32, resets_at: resets_at.unwrap_or(0), length });
        } else if deep > 0 {
            match v {
                Value::Object(m) => m.iter().for_each(|(k, v)| collect(k, v, now, deep - 1, out)),
                Value::Array(l) => l.iter().for_each(|v| collect(name, v, now, deep - 1, out)),
                _ => {}
            }
        }
    }
    let mut windows = vec![];
    collect("", &serde_json::from_str(json).ok()?, now, 6, &mut windows);
    (!windows.is_empty()).then(|| Plan { windows, seen: now, ..waiting_for("Antigravity") })
}

/// Claude is connected but has not said anything yet: the account is there, its numbers are not.
pub fn waiting() -> Plan {
    waiting_for("Claude")
}
pub fn waiting_for(name: &str) -> Plan {
    Plan { id: name.to_lowercase(), name: name.into(), maker: name.into(), ..Default::default() }
}

/// The last limits recorded in a Codex session file (one JSON object per line).
pub fn codex(jsonl: &str, seen: i64) -> Option<Plan> {
    jsonl.lines().rev().filter(|l| l.contains("rate_limits")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        let limits = v.pointer("/payload/rate_limits").or_else(|| v.get("rate_limits"))?;
        let mut windows = vec![];
        for k in ["primary", "secondary"] {
            let Some(w) = limits.get(k).filter(|w| w.is_object()) else { continue };
            let long = num(w, &["window_minutes", "windowDurationMins"]).map(|m| length(Some(m))).unwrap_or(if k == "primary" { 5 * 3600 } else { 7 * DAY });
            let resets_at = num(w, &["resets_at", "resetsAt", "reset_at"]).map(secs).or_else(|| num(w, &["resets_in_seconds"]).map(|t| seen + secs(t)))?;
            windows.push(Window { label: String::new(), used: num(w, &["used_percent", "usedPercent"])? as f32, resets_at, length: long });
        }
        (!windows.is_empty()).then(|| Plan { id: "codex".into(), name: "Codex".into(), maker: "Codex".into(), windows, seen, spare: 0 })
    })
}

/// One of the files in which T3 Code keeps what it knows about a provider.
pub fn t3(json: &str) -> Option<Plan> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
    if v.get("enabled").and_then(Value::as_bool) == Some(false) {
        return None;
    }
    let limits = v.get("usageLimits")?;
    let windows: Vec<_> = limits
        .get("windows")?
        .as_array()?
        .iter()
        .filter_map(|w| {
            let label = w.get("label").and_then(Value::as_str).unwrap_or_default();
            Some(Window {
                label: if ["", "Session", "Weekly", "Monthly", "Overall"].contains(&label) { String::new() } else { label.into() },
                used: num(w, &["usedPercent"])? as f32,
                resets_at: w.get("resetsAt").and_then(moment).unwrap_or(0),
                length: length(num(w, &["windowDurationMins"])),
            })
        })
        .collect();
    let (driver, instance) = (text("driver"), text("instanceId"));
    let maker = match driver {
        "claudeAgent" => "Claude".into(),
        "opencode" => "OpenCode".into(),
        d => crate::i18n::capital(d),
    };
    let id = match instance {
        "claudeAgent" => "claude",
        "" => driver,
        i => i,
    };
    if windows.is_empty() || id.is_empty() {
        return None;
    }
    Some(Plan {
        id: id.into(),
        name: if text("displayName").is_empty() { maker.clone() } else { text("displayName").into() },
        maker,
        windows,
        seen: limits.get("checkedAt").and_then(moment).unwrap_or(0),
        spare: limits.pointer("/resetCredits/availableCount").and_then(Value::as_u64).unwrap_or(0) as u32,
    })
}

/// Numbers somebody writes down for us: one account, a list of them, or `{"accounts": […]}`.
/// `{"name": "…", "windows": [{"label": "…", "used": 42, "of": 100, "resets_at": …, "minutes": 10080}]}`
pub fn own(json: &str, from: &str, seen: i64) -> Vec<Plan> {
    if let Some(p) = t3(json) {
        return vec![p];
    }
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    let list = match v.get("accounts").unwrap_or(&v) {
        Value::Array(a) => a.clone(),
        one => vec![one.clone()],
    };
    let plan = |v: &Value| {
        let name = v.get("name")?.as_str()?.to_string();
        let one = |w: &Value| {
            let of = num(w, &["of"]).filter(|o| *o > 0.0).unwrap_or(100.0);
            Some(Window {
                label: w.get("label").and_then(Value::as_str).unwrap_or_default().into(),
                used: (num(w, &["used"])? / of * 100.0).clamp(0.0, 100.0) as f32,
                resets_at: w.get("resets_at").and_then(moment).unwrap_or(0),
                length: length(num(w, &["minutes"])),
            })
        };
        let windows: Vec<_> = v.get("windows")?.as_array()?.iter().filter_map(one).collect();
        let seen = v.get("seen").and_then(moment).unwrap_or(seen);
        (!windows.is_empty()).then(|| Plan { id: format!("{from}#{name}"), maker: name.clone(), name, windows, seen, spare: 0 })
    };
    list.iter().filter_map(plan).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn win(used: f32, resets_at: i64, length: i64) -> Window {
        Window { label: String::new(), used, resets_at, length }
    }
    #[test]
    fn reads_claude() {
        let p = claude(r#"{"model":{},"rate_limits":{"five_hour":{"used_percentage":34,"resets_at":1000},"seven_day":{"used_percentage":58.5,"resets_at":2000}}}"#, 5).unwrap();
        assert_eq!(p.windows, [win(34.0, 1000, 18000), win(58.5, 2000, 7 * DAY)]);
        assert_eq!(claude(r#"{"rate_limits":{}}"#, 0), None);
        assert_eq!(claude("nope", 0), None);
    }
    #[test]
    fn reads_what_claude_says() {
        // Saturday, 26 December 2026, 05:32 in a place six hours ahead of UTC.
        let away = 6 * 3600;
        let now = Date::new(2026, 12, 26).days() * DAY + 5 * 3600 + 32 * 60 - away;
        let at = |y, m, d, min: i64| Date::new(y, m, d).days() * DAY + min * 60 - away;
        let say = |t: &str| claude_says(&serde_json::json!({ "result": t }).to_string(), now, away);
        let p = say("You are using your subscription\n\nCurrent session: 17% used · 4h 20m of 5h · resets Dec 26, 9:50am (Asia/Dhaka)\nCurrent week (all models): 8% used · day 5 of 7 · resets Dec 28, 7pm (Asia/Dhaka)\nCurrent week (Opus): 3.5% used · resets Jan 2 at 12am (Asia/Dhaka)\n\nLast 24h · 200 requests\n  91%  Start fresh").unwrap();
        assert_eq!((p.id.as_str(), p.seen), ("claude", now));
        let week = |label: &str, used, resets_at| Window { label: label.into(), used, resets_at, length: 7 * DAY };
        assert_eq!(p.windows, [win(17.0, at(2026, 12, 26, 590), 18000), week("", 8.0, at(2026, 12, 28, 19 * 60)), week("Opus", 3.5, at(2027, 1, 2, 0))]);
        let resets = |t: &str| say(&format!("Current session: 1% used · resets {t}")).unwrap().windows[0].resets_at;
        assert_eq!((resets("9:50am"), resets("12:10am (X)"), resets("21:05")), (at(2026, 12, 26, 590), at(2026, 12, 27, 10), at(2026, 12, 26, 21 * 60 + 5)));
        assert_eq!((resets("soon"), resets("Foo 3, 7pm"), resets("Dec 40, 7pm"), resets("Dec 26, 77pm")), (0, 0, 0, 0), "a limit without its end is still one");
        assert_eq!((say("Usage: 0 input, 0 output"), say(""), claude_says("nope", 0, 0)), (None, None, None));
        assert!(signed_out(r#"{"loggedIn": false}"#) && !signed_out(r#"{"loggedIn": true}"#) && !signed_out(""));
    }
    #[test]
    fn reads_what_codex_says() {
        let v: Value = serde_json::from_str(r#"{"id":6,"result":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":25,"windowDurationMins":15,"resetsAt":1730947200},"secondary":null},"rateLimitResetCredits":{"availableCount":2}}}"#).unwrap();
        let p = codex_says(&v, 7).unwrap();
        assert_eq!((p.windows, p.spare, p.seen), (vec![win(25.0, 1730947200, 900)], 2, 7));
        assert_eq!(codex_says(&serde_json::json!({"id": 6, "error": {"message": "x"}}), 0), None);
    }
    #[test]
    fn reads_the_last_codex_line() {
        let f = "{\"payload\":{\"type\":\"token_count\",\"rate_limits\":{\"primary\":{\"used_percent\":10.0,\"window_minutes\":300,\"resets_at\":50}}}}\n{\"x\":1}\n{\"payload\":{\"rate_limits\":{\"primary\":{\"used_percent\":46.0,\"window_minutes\":300,\"resets_at\":99},\"secondary\":{\"used_percent\":61.0,\"window_minutes\":10080,\"resets_in_seconds\":10}}}}\nbroken rate_limits";
        assert_eq!(codex(f, 100).unwrap().windows, [win(46.0, 99, 18000), win(61.0, 110, 7 * DAY)]);
    }
    const T3: &str = r#"{"displayName":"Work","driver":"cursor","instanceId":"cursor_work","enabled":true,"auth":{"x":1},"usageLimits":{"checkedAt":"1970-01-02T00:00:10.500Z","windows":[
        {"id":"a","kind":"monthly","label":"Other Models","usedPercent":100,"resetsAt":"1970-01-03T01:00:00.000Z","windowDurationMins":44640},
        {"id":"t","kind":"monthly","label":"Overall","usedPercent":66.6,"resetsAt":"1970-01-03T01:00:00.000Z","windowDurationMins":44640}],"resetCredits":{"availableCount":2}}}"#;
    #[test]
    fn reads_t3_code() {
        let p = t3(T3).unwrap();
        assert_eq!((p.id.as_str(), p.name.as_str(), p.maker.as_str(), p.seen, p.spare), ("cursor_work", "Work", "Cursor", DAY + 10, 2));
        assert_eq!(p.windows[1], win(66.6, 2 * DAY + 3600, 44640 * 60));
        assert_eq!(p.main(Number::Fullest, 0).unwrap().used, 66.6, "one model being used up is not the whole plan");
        assert_eq!(t3(r#"{"driver":"claudeAgent","instanceId":"claudeAgent","usageLimits":{"windows":[{"label":"Weekly","usedPercent":3}]}}"#).unwrap().id, "claude");
        for bad in ["", "[]", "{}", r#"{"driver":"x","usageLimits":{"windows":[],"unavailable":{}}}"#, &T3.replace("true", "false")] {
            assert_eq!(t3(bad), None, "{bad}");
        }
    }
    #[test]
    fn reads_what_people_write() {
        let p = own(r#"[{"name":"Budget","windows":[{"label":"Tokens","used":5,"of":20,"resets_at":"1970-01-02","minutes":60}]},{"name":"empty","windows":[]},7]"#, "f", 9);
        assert_eq!((p.len(), p[0].id.as_str(), p[0].windows[0].used, p[0].windows[0].resets_at, p[0].seen), (1, "f#Budget", 25.0, DAY, 9));
        assert_eq!(own(r#"{"accounts":[{"name":"A","windows":[{"used":300}]}]}"#, "f", 0)[0].windows[0].used, 100.0);
        assert_eq!(own(T3, "f", 0)[0].id, "cursor_work");
        assert!(own("{", "f", 0).is_empty() && own("{}", "f", 0).is_empty());
    }
    #[test]
    fn knows_moments() {
        let m = |s: &str| moment(&Value::String(s.into()));
        assert_eq!(m("1970-01-01T02:00:00+02:00"), Some(0));
        assert_eq!(m("1970-01-01T00:00:05.250Z"), Some(5));
        assert_eq!(moment(&serde_json::json!(1_700_000_000_000i64)), Some(1_700_000_000));
        assert_eq!((m("soon"), m("1970-01-01T"), m("ąęśćżźółnń")), (None, None, None));
    }
    #[test]
    fn the_newest_reading_counts() {
        let p = |id: &str, seen| Plan { id: id.into(), seen, ..Default::default() };
        let m = merge(vec![p("a", 1), p("b", 5), p("a", 3), p("b", 2)]);
        assert_eq!(m.iter().map(|p| (p.id.as_str(), p.seen)).collect::<Vec<_>>(), [("a", 3), ("b", 5)]);
    }
    #[test]
    fn reads_what_antigravity_says() {
        let p = antigravity_says(r#"{"email":"x","quota":{"gemini-weekly":{"remaining_fraction":0.75,"reset_time":"1970-01-02T00:00:00Z"},"gemini-5h":{"remaining_fraction":0.5,"reset_in_seconds":60}}}"#, 10).unwrap();
        let mut all: Vec<_> = p.windows.iter().map(|w| (w.label.as_str(), w.used, w.resets_at, w.length)).collect();
        all.sort_by_key(|w| w.3);
        assert_eq!((p.id.as_str(), all), ("antigravity", vec![("Gemini: Session", 50.0, 70, 5 * 3600), ("Gemini: Week", 25.0, DAY, 7 * DAY)]));
        for other in ["", "Gemini 75%", "{}", r#"{"usage":{"total_tokens":0}}"#, r#"{"a":{"remaining_fraction":75}}"#] {
            assert_eq!(antigravity_says(other, 10), None, "{other}");
        }
    }
    #[test]
    fn a_connected_account_is_there_before_its_numbers() {
        let read = claude(r#"{"rate_limits":{"five_hour":{"used_percentage":34,"resets_at":1000}}}"#, 5).unwrap();
        for all in [vec![read.clone(), waiting()], vec![waiting(), read.clone()]] {
            assert_eq!(merge(all), [read.clone()], "numbers always count more");
        }
        assert_eq!((merge(vec![waiting()]), waiting().main(Number::Fullest, 0)), (vec![waiting()], None));
        assert_eq!(seats(&Ai::default(), &[waiting()]), [Seat::Bar]);
    }
    #[test]
    fn one_account_of_each_service_is_on_the_bar() {
        let p = |id: &str, maker: &str| Plan { id: id.into(), maker: maker.into(), ..Default::default() };
        let all = [p("a", "A"), p("a2", "A"), p("b", "B"), p("c", "C"), p("d", "D")];
        let mut cfg = Ai::default();
        assert_eq!(seats(&cfg, &all), [Seat::Bar, Seat::Panel, Seat::Bar, Seat::Bar, Seat::Panel]);
        cfg.accounts = [("a".to_string(), Seat::Hidden), ("a2".to_string(), Seat::Bar)].into();
        assert_eq!(seats(&cfg, &all)[..2], [Seat::Hidden, Seat::Bar]);
    }
    #[test]
    fn predicts() {
        let w = win(80.0, 18000, 18000);
        assert!(w.runs_out(9000).is_some_and(|s| (s - 2250).abs() < 3));
        assert_eq!((w.current(18000).used, win(80.0, 0, 0).current(5).used), (0.0, 80.0));
        assert_eq!((w.gone(9000), w.gone(-1), w.gone(18000)), (Some(0.5), None, None));
        assert_eq!((win(30.0, 7 * DAY, 7 * DAY).runs_out(5 * DAY), win(9.0, 18000, 18000).runs_out(10), win(50.0, 0, 0).runs_out(5)), (None, None, None));
    }
    #[test]
    fn says_it_once() {
        assert_eq!([turn(89.0, 91.0), turn(91.0, 95.0), turn(95.0, 89.0), turn(95.0, 0.0), turn(0.0, 10.0)], [Some(Turn::NearlyOut), None, None, Some(Turn::Fresh), None]);
    }
}
