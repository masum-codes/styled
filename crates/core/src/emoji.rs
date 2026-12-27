//! Emojis, symbols and kaomoji to choose from: their names, what else people call them, and moving
//! about in them. The lists have only what the fonts of Windows can draw.
use crate::search::fold;
use std::sync::OnceLock;

#[derive(Debug, PartialEq)]
pub struct Emoji {
    pub text: &'static str,
    pub name: &'static str,
    more: &'static str,
}
/// A section of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    Emoji,
    Symbols,
    Kaomoji,
}
/// Some of them under a heading, which may be empty.
pub type Group = (&'static str, Vec<&'static Emoji>);
/// How many of those used last are offered again.
pub const USED: usize = 32;

type Parts = Vec<(&'static str, Vec<Emoji>)>;
fn all(set: Set) -> &'static Parts {
    static ALL: [OnceLock<Parts>; 3] = [const { OnceLock::new() }; 3];
    ALL[set as usize].get_or_init(|| {
        let mut v = Parts::new();
        let text = match set {
            Set::Emoji => include_str!("emoji.txt"),
            Set::Symbols => include_str!("symbols.txt"),
            Set::Kaomoji => include_str!("kaomoji.txt"),
        };
        for l in text.lines() {
            if let Some(name) = l.strip_prefix("# ") {
                v.push((name, vec![]));
            } else if let (Some((_, g)), Some((text, words))) = (v.last_mut(), l.split_once('\t')) {
                let (name, more) = words.split_once('\t').unwrap_or((words, ""));
                g.push(Emoji { text, name, more });
            }
        }
        v
    })
}

/// How well one word of a search fits; less is better.
fn fit(e: &Emoji, q: &str) -> Option<u8> {
    let of = |s: &str| s.split([' ', '-']).filter_map(|w| w.starts_with(q).then_some(if w == q { 0 } else { 2 })).min();
    let (name, more) = (of(e.name), of(e.more));
    if e.name == q {
        return Some(0);
    }
    name.into_iter().chain(more).min().map(|n| n + 1).or_else(|| (e.text == q).then_some(0))
}
/// What a search finds, the best first; without one everything, and before it what was used last.
pub fn find(set: Set, query: &str, used: &[String]) -> Vec<Group> {
    let query: String = query.chars().map(fold).collect();
    let words: Vec<&str> = query.split_whitespace().collect();
    let each = || all(set).iter().flat_map(|g| &g.1);
    if words.is_empty() {
        let last: Vec<_> = used.iter().filter_map(|u| each().find(|e| e.text == u)).take(USED).collect();
        let first = (!last.is_empty()).then_some(("Recent", last));
        return first.into_iter().chain(all(set).iter().map(|g| (g.0, g.1.iter().collect()))).collect();
    }
    let mut hits: Vec<(u8, &Emoji)> = each().filter_map(|e| Some((words.iter().map(|w| fit(e, w)).sum::<Option<u8>>()?, e))).collect();
    hits.sort_by_key(|h| h.0);
    if hits.is_empty() {
        return vec![];
    }
    vec![("", hits.into_iter().map(|h| h.1).collect())]
}
/// Remember that it was used.
pub fn note(used: &mut Vec<String>, text: &str) {
    used.retain(|u| u != text);
    used.insert(0, text.into());
    // All sections share the list.
    used.truncate(USED * 3);
}
/// Every emoji, to be drawn in advance.
pub fn faces() -> Vec<&'static str> {
    all(Set::Emoji).iter().flat_map(|g| &g.1).map(|e| e.text).collect()
}
pub fn nth(groups: &[Group], n: usize) -> Option<&'static Emoji> {
    groups.iter().flat_map(|g| &g.1).nth(n).copied()
}
pub fn count(groups: &[Group]) -> usize {
    groups.iter().map(|g| g.1.len()).sum()
}
/// Go so many rows down, or up; each group begins a new one.
pub fn step(groups: &[Group], cols: usize, at: usize, by: isize) -> usize {
    let mut rows = vec![];
    let mut from = 0;
    for g in groups {
        rows.extend((0..g.1.len()).step_by(cols).map(|k| (from + k, cols.min(g.1.len() - k))));
        from += g.1.len();
    }
    let Some(i) = rows.iter().rposition(|r| r.0 <= at) else { return 0 };
    let to = i.saturating_add_signed(by).min(rows.len() - 1);
    if to == i { at } else { rows[to].0 + (at - rows[i].0).min(rows[to].1 - 1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_is_there_once_and_has_a_name() {
        for (set, groups, least) in [(Set::Emoji, 10, 1000), (Set::Symbols, 9, 500), (Set::Kaomoji, 9, 100)] {
            let v = find(set, "", &[]);
            assert!(v.len() == groups && count(&v) > least, "{}", count(&v));
            for g in &v {
                assert!(!g.1.is_empty() && crate::i18n::known(g.0), "{}", g.0);
            }
            let mut seen = std::collections::HashSet::new();
            for e in v.iter().flat_map(|g| &g.1) {
                assert!(!e.name.is_empty() && !e.text.trim().is_empty() && seen.insert(e.text), "{e:?}");
            }
        }
    }
    #[test]
    fn each_section_searches_only_itself() {
        let first = |s, q| nth(&find(s, q, &[]), 0).map(|e| e.text);
        assert_eq!(first(Set::Symbols, "euro"), Some("€"));
        assert_eq!(first(Set::Symbols, "taka"), Some("৳"));
        assert_eq!(first(Set::Symbols, "infinity"), Some("∞"));
        assert_eq!(first(Set::Kaomoji, "shrug"), Some("¯\\_(ツ)_/¯"));
        assert!(find(Set::Emoji, "euro banknote kaomoji", &[]).is_empty() && find(Set::Kaomoji, "euro", &[]).is_empty());
        // What was used last shows only where it belongs.
        let used = ["🔥".to_string(), "€".to_string()];
        assert_eq!(find(Set::Symbols, "", &used)[0].1.iter().map(|e| e.text).collect::<Vec<_>>(), ["€"]);
        assert_ne!(find(Set::Kaomoji, "", &used)[0].0, "Recent");
    }
    #[test]
    fn people_find_them_by_what_they_mean() {
        let first = |q| nth(&find(Set::Emoji, q, &[]), 0).map(|e| e.text);
        let has = |q, t| find(Set::Emoji, q, &[]).iter().any(|g| g.1.iter().any(|e| e.text == t));
        assert!(has("laugh", "😂") && has("cry", "😭") && has("LOVE", "❤️") && has("thumbs", "👍") && has("red hea", "❤️") && !has("red hea", "👍"));
        assert_eq!(first("fire"), Some("🔥"));
        assert_eq!(first("🔥"), Some("🔥"));
        assert!(find(Set::Emoji, "qqqq", &[]).is_empty());
    }
    #[test]
    fn those_used_last_come_first() {
        let mut used = vec![];
        for t in ["🔥", "😂", "🔥", "unknown"] {
            note(&mut used, t);
        }
        let v = find(Set::Emoji, "", &used);
        assert_eq!((v[0].0, v[0].1.iter().map(|e| e.text).collect::<Vec<_>>()), ("Recent", vec!["🔥", "😂"]));
        (0..199).for_each(|n| note(&mut used, &n.to_string()));
        assert_eq!(used.len(), USED * 3);
    }
    #[test]
    fn rows_end_with_their_group() {
        let e = &all(Set::Emoji)[0].1;
        // Two rows of 4 and 1, then one of 3.
        let v: Vec<Group> = vec![("a", e[..5].iter().collect()), ("b", e[..3].iter().collect())];
        let go = |at, by| step(&v, 4, at, by);
        assert_eq!([go(0, 1), go(3, 1), go(4, 1), go(7, -1), go(7, -2)], [4, 4, 5, 4, 2]);
        assert_eq!([go(2, -1), go(6, 1), go(1, 9)], [2, 6, 6]);
        assert_eq!(step(&[], 4, 0, 1), 0);
    }
}