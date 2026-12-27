//! Parsers for the few things that come from the network, and for Steam's own files.
use crate::{rect, Rect};
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

/// Open-Meteo's geocoding answer: every town of that name, so the user can pick.
pub fn towns(json: &str) -> Vec<Town> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let region = [s(t, "admin1"), s(t, "country")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            Some(Town { name: s(t, "name"), region, lat: t["latitude"].as_f64()?, lon: t["longitude"].as_f64()? })
        })
        .collect()
}

/// One of GIPHY's.
#[derive(Clone, Debug, PartialEq)]
pub struct Gif {
    pub id: String,
    pub title: String,
    /// Its height, when it is 1 wide.
    pub shape: f32,
    /// A picture of it that does not move, and all of it.
    pub still: String,
    pub file: String,
    pub page: String,
}
/// Where to ask for them, after so many others; without words, for those many people like now.
pub fn gifs_url(key: &str, words: &str, from: usize) -> String {
    let lang = if crate::i18n::polish() { "pl" } else { "en" };
    let key = crate::search::encode(key);
    match words {
        "" => format!("https://api.giphy.com/v1/gifs/trending?api_key={key}&limit=50&offset={from}&rating=pg"),
        w => format!("https://api.giphy.com/v1/gifs/search?api_key={key}&limit=50&offset={from}&rating=pg&lang={lang}&q={}", crate::search::encode(w)),
    }
}
/// Some of them, and how many to skip for the next ones, if there are more.
pub fn gifs(json: &str) -> (Vec<Gif>, Option<usize>) {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    // Only from there, whatever the answer says.
    let ours = |u: &str| u.strip_prefix("https://").and_then(|u| u.split('/').next()).is_some_and(|h| h == "giphy.com" || h.ends_with(".giphy.com"));
    let of = |x: &Value| x.as_str().filter(|u| ours(u)).map(String::from);
    let all = v["data"].as_array().map_or(&[][..], |a| a);
    let p = |k: &str| v["pagination"][k].as_u64().unwrap_or(0) as usize;
    let next = p("offset") + all.len();
    // GIPHY goes no further than this.
    let total = v["pagination"]["total_count"].as_u64().map_or(usize::MAX, |n| n as usize);
    let more = (!all.is_empty() && next < total.min(4950)).then_some(next);
    let list = all.iter().filter_map(|x| {
        // It becomes the name of a file.
        let id = x["id"].as_str().filter(|i| !i.is_empty() && i.len() < 64 && i.bytes().all(|b| b.is_ascii_alphanumeric()))?;
        let i = &x["images"];
        // Numbers, but written as texts.
        let side = |k: &str| i["fixed_width_still"][k].as_str().and_then(|s| s.parse::<f32>().ok()).filter(|s| *s > 0.0);
        let title = x["title"].as_str().unwrap_or("").split(" GIF").next().unwrap_or("").trim();
        Some(Gif {
            id: id.into(),
            title: if title.is_empty() { "GIF".into() } else { title.into() },
            shape: side("height").zip(side("width")).map_or(1.0, |(h, w)| h / w),
            still: of(&i["fixed_width_still"]["url"])?,
            file: of(&i["downsized"]["url"]).or_else(|| of(&i["original"]["url"]))?,
            page: of(&x["url"]).unwrap_or_default(),
        })
    });
    (list.collect(), more)
}
/// Places for pictures of these shapes in columns, each below the shortest one, and how high it all gets.
/// Those that are there stay where they are when others follow.
pub fn wall(shapes: impl Iterator<Item = f32>, cols: usize, width: f32, gap: f32) -> (Vec<Rect>, f32) {
    let w = (width - gap * (cols - 1) as f32) / cols as f32;
    let mut ends = vec![0.0f32; cols];
    let all = shapes.map(|s| {
        let k = (0..cols).min_by(|a, b| ends[*a].total_cmp(&ends[*b])).unwrap_or(0);
        // Banners and towers are cut a little, or they could not be seen or would fill everything.
        let r = rect(k as f32 * (w + gap), ends[k], w, (w * s.clamp(0.35, 2.5)).round());
        ends[k] = r.bottom() + gap;
        r
    });
    let all = all.collect();
    (all, ends.into_iter().fold(0.0, f32::max))
}
/// The one next to `at` in this direction.
pub fn beside(all: &[Rect], at: usize, dx: i32, dy: i32) -> usize {
    let Some(r) = all.get(at) else { return 0 };
    let to = all.iter().enumerate().filter(|(_, q)| match (dx, dy) {
        (0, d) if d > 0 => q.x == r.x && q.y > r.y,
        (0, _) => q.x == r.x && q.y < r.y,
        (d, _) if d > 0 => q.x > r.x,
        _ => q.x < r.x,
    });
    // The nearest column first, then what is most at the same height.
    let far = |q: &Rect| (q.x - r.x).abs() * 1e4 + (q.cy() - r.cy()).abs();
    to.min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map_or(at, |x| x.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

pub fn sky(code: i64) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 => Sky::Partly,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95.. => Sky::Storm,
        _ => Sky::Cloudy,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    /// When the sun rises and sets today, in minutes.
    pub sun: Option<(i64, i64)>,
    /// How strong it gets.
    pub uv: Option<f32>,
    pub temp: f32,
    pub feels: f32,
    pub wind: f32,
    pub humidity: f32,
    pub sky: Sky,
    pub day: bool,
    /// Local hour, temperature, sky, chance of rain.
    pub hours: Vec<(u8, f32, Sky, f32)>,
    /// Date, low, high, sky.
    pub days: Vec<(Date, f32, f32, Sky)>,
}

pub fn weather(json: &str) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let c = v.get("current")?;
    let f = |x: &Value| x.as_f64().unwrap_or(0.0) as f32;
    let now = c["time"].as_str()?;
    let h = &v["hourly"];
    let hours = h["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter(|(_, t)| t.as_str().is_some_and(|t| t >= now.get(..13).unwrap_or(now)))
        .take(24)
        .filter_map(|(i, t)| Some((t.as_str()?.get(11..13)?.parse().ok()?, f(&h["temperature_2m"][i]), sky(h["weather_code"][i].as_i64()?), f(&h["precipitation_probability"][i]))))
        .collect();
    let d = &v["daily"];
    let days = d["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, t)| Some((Date::parse(t.as_str()?)?, f(&d["temperature_2m_min"][i]), f(&d["temperature_2m_max"][i]), sky(d["weather_code"][i].as_i64()?))))
        .collect();
    let sun = |k: &str| {
        let t = d[k][0].as_str()?.get(11..16)?;
        Some(t.get(..2)?.parse::<i64>().ok()? * 60 + t.get(3..)?.parse::<i64>().ok()?)
    };
    Some(Weather {
        sun: sun("sunrise").zip(sun("sunset")),
        uv: d["uv_index_max"][0].as_f64().map(|v| v as f32),
        temp: f(&c["temperature_2m"]),
        feels: f(&c["apparent_temperature"]),
        wind: f(&c["wind_speed_10m"]),
        humidity: f(&c["relative_humidity_2m"]),
        sky: sky(c["weather_code"].as_i64()?),
        day: c["is_day"].as_i64() != Some(0),
        hours,
        days,
    })
}

/// The public contributions calendar of a GitHub profile: `(date, level 0-4, count)`, oldest first.
pub fn contributions(html: &str) -> Vec<(Date, u8, u32)> {
    let attr = |tag: &str, k: &str| -> Option<String> {
        let s = tag.find(&format!("{k}=\""))? + k.len() + 2;
        Some(tag[s..].split('"').next()?.to_string())
    };
    let mut counts = std::collections::HashMap::new();
    for t in html.split("<tool-tip").skip(1) {
        let (Some(id), Some(text)) = (attr(t.split('>').next().unwrap_or(""), "for"), t.split('>').nth(1)) else { continue };
        let n = text.trim_start().split(' ').next().unwrap_or("").replace(',', "").parse::<u32>().unwrap_or(0);
        counts.insert(id, n);
    }
    let mut out: Vec<_> = html
        .split("<td")
        .skip(1)
        .filter_map(|t| {
            let tag = t.split('>').next()?;
            let date = Date::parse(&attr(tag, "data-date")?)?;
            let n = attr(tag, "id").and_then(|id| counts.get(&id).copied()).unwrap_or(0);
            Some((date, attr(tag, "data-level")?.parse().ok()?, n))
        })
        .collect();
    out.sort();
    out
}

/// `"key" "value"` pairs anywhere in a Valve KeyValues file.
pub fn vdf<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    text.lines()
        .filter_map(|l| {
            let mut q = l.split('"');
            q.next()?;
            let k = q.next()?;
            q.next()?;
            let v = q.next()?;
            k.eq_ignore_ascii_case(key).then_some(v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_of_all_shapes_fill_the_columns() {
        let shapes = [1.0, 2.0, 0.5, 1.0, 9.0, 0.01];
        let (v, h) = wall(shapes.into_iter(), 3, 320.0, 10.0);
        assert_eq!(v[..4], [rect(0.0, 0.0, 100.0, 100.0), rect(110.0, 0.0, 100.0, 200.0), rect(220.0, 0.0, 100.0, 50.0), rect(220.0, 60.0, 100.0, 100.0)]);
        assert_eq!((v[4], v[5].h, h), (rect(0.0, 110.0, 100.0, 250.0), 35.0, 370.0));
        // More of them move none of the others.
        assert_eq!(wall(shapes[..4].iter().copied(), 3, 320.0, 10.0).0, v[..4]);
        assert_eq!([beside(&v, 0, 1, 0), beside(&v, 1, 1, 0), beside(&v, 3, -1, 0), beside(&v, 2, 0, 1), beside(&v, 4, 0, -1)], [1, 3, 1, 3, 0]);
        assert_eq!([beside(&v, 0, -1, 0), beside(&v, 0, 0, -1), beside(&v, 2, 1, 0), beside(&[], 0, 1, 0)], [0, 0, 2, 0]);
        assert_eq!(wall([].into_iter(), 3, 320.0, 10.0), (vec![], 0.0));
    }
    #[test]
    fn gifs_come_from_giphy_and_nowhere_else() {
        let one = |id: &str, host: &str| {
            format!(r#"{{"id":"{id}","url":"https://giphy.com/gifs/{id}","title":"Happy Cat GIF by Someone","images":{{"fixed_width_still":{{"url":"https://{host}/a_s.gif","width":"200","height":"300"}},"original":{{"url":"https://{host}/a.gif"}}}}}}"#)
        };
        let json = format!(r#"{{"pagination":{{"offset":50,"count":4,"total_count":90}},"data":[{},{},{},{}]}}"#, one("abc1", "media1.giphy.com"), one("abc2", "evil.com"), one("abc3", "evilgiphy.com"), one("..x", "media1.giphy.com"));
        let (v, more) = gifs(&json);
        assert_eq!((v.len(), v[0].shape, more), (1, 1.5, Some(54)));
        assert_eq!(gifs(&json.replace("90", "54")).1, None);
        assert_eq!((v[0].title.as_str(), v[0].file.as_str(), v[0].page.as_str()), ("Happy Cat", "https://media1.giphy.com/a.gif", "https://giphy.com/gifs/abc1"));
        assert_eq!((gifs(""), gifs(r#"{"data":{}}"#)), ((vec![], None), (vec![], None)));
        assert!(gifs_url("k", "a b&c", 0).ends_with("&q=a%20b%26c") && gifs_url("k", "", 50).contains("/trending?api_key=k&limit=50&offset=50&"));
    }
    #[test]
    fn picks_a_london() {
        let t = towns(
            r#"{"results":[{"name":"London","admin1":"England","country":"United Kingdom","latitude":51.5,"longitude":-0.1},{"name":"London","admin1":"Ontario","country":"Canada","latitude":42.9,"longitude":-81.2}]}"#,
        );
        assert_eq!(t[1].region, "Ontario, Canada");
        assert!(towns("{}").is_empty() && towns("x").is_empty());
    }
    #[test]
    fn reads_weather() {
        let w = weather(
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":5.1,"apparent_temperature":2.0,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1},
          "hourly":{"time":["2026-12-24T10:00","2026-12-24T11:00","2026-12-24T12:00"],"temperature_2m":[4,5,6],"weather_code":[3,61,0],"precipitation_probability":[1,2,3]},
          "daily":{"time":["2026-12-24"],"temperature_2m_min":[1],"temperature_2m_max":[7],"weather_code":[95],"sunrise":["2026-12-24T07:43"],"sunset":["2026-12-24T15:31"],"uv_index_max":[0.8]}}"#,
        )
        .unwrap();
        assert_eq!((w.sky, w.hours.len(), w.hours[0].0, w.days[0].3), (Sky::Rain, 2, 11, Sky::Storm));
        assert_eq!((w.sun, w.uv), (Some((463, 931)), Some(0.8)));
        assert!(weather("{}").is_none());
    }
    #[test]
    fn reads_contributions() {
        let h = r#"<td data-date="2026-12-24" id="d-0-1" data-level="3" role="x"></td><td data-date="2026-12-23" id="d-0-0" data-level="0"></td>
          <tool-tip id="t1" for="d-0-1" x>13 contributions on December 24th.</tool-tip><tool-tip for="d-0-0">No contributions on December 23rd.</tool-tip>"#;
        assert_eq!(contributions(h), [(Date::new(2026, 12, 23), 0, 0), (Date::new(2026, 12, 24), 3, 13)]);
    }
    #[test]
    fn reads_steam() {
        assert_eq!(vdf("\"AppState\"\n{\n\t\"appid\"\t\t\"322170\"\n\t\"name\"\t\t\"Geometry Dash\"\n}", "name"), ["Geometry Dash"]);
    }
}
