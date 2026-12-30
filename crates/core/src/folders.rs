//! Folders on the bar: several apps behind one icon.
use crate::tasks::Task;
use serde::{Deserialize, Serialize};

/// Begins what stands for a folder among the ids of apps.
pub const SIGN: &str = "folder:";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub id: u32,
    pub name: String,
    pub apps: Vec<String>,
}
impl Folder {
    pub fn key(&self) -> String {
        format!("{SIGN}{}", self.id)
    }
}

pub fn find<'a>(all: &'a [Folder], key: &str) -> Option<&'a Folder> {
    let id: u32 = key.strip_prefix(SIGN)?.parse().ok()?;
    all.iter().find(|f| f.id == id)
}
/// The folder this app is in.
pub fn of<'a>(all: &'a [Folder], app: &str) -> Option<&'a Folder> {
    all.iter().find(|f| f.apps.iter().any(|a| a == app))
}
/// One app is in one folder at most, and one alone needs none.
pub fn repair(all: &mut Vec<Folder>) {
    let mut seen = std::collections::HashSet::new();
    for f in all.iter_mut() {
        f.apps.retain(|a| !a.starts_with(SIGN) && !a.is_empty() && seen.insert(a.clone()));
        f.name = f.name.chars().take(30).collect();
    }
    all.retain(|f| f.apps.len() > 1);
    for i in 0..all.len() {
        if all[i].id == 0 || all[..i].iter().any(|f| f.id == all[i].id) {
            all[i].id = all.iter().map(|f| f.id).max().unwrap_or(0) + 1;
        }
    }
}
/// `what` was let go on `on`. Two folders stay two.
pub fn put(all: &mut Vec<Folder>, what: &str, on: &str) -> bool {
    let at = |all: &[Folder], k: &str| all.iter().position(|f| f.key() == k);
    if what == on {
        return false;
    }
    let (app, into) = match (at(all, what), at(all, on)) {
        (Some(_), Some(_)) => return false,
        (None, Some(i)) => (what, i),
        (Some(i), None) => (on, i),
        (None, None) => {
            all.push(Folder { id: all.iter().map(|f| f.id).max().unwrap_or(0) + 1, name: String::new(), apps: vec![on.into()] });
            (what, all.len() - 1)
        }
    };
    let id = all[into].id;
    all.iter_mut().for_each(|f| f.apps.retain(|a| a != app));
    if let Some(f) = all.iter_mut().find(|f| f.id == id) {
        f.apps.push(app.into());
    }
    repair(all);
    true
}
pub fn take_out(all: &mut Vec<Folder>, app: &str) {
    all.iter_mut().for_each(|f| f.apps.retain(|a| a != app));
    repair(all);
}

/// The buttons of the bar with those in folders behind one. It is where the first of them would be.
pub fn fold(tasks: Vec<Task>, all: &[Folder]) -> Vec<Task> {
    let mut out: Vec<Task> = vec![];
    for t in tasks {
        let Some(f) = of(all, &t.id) else {
            out.push(t);
            continue;
        };
        let key = f.key();
        match out.iter_mut().find(|o| o.id == key) {
            Some(o) => {
                o.windows.extend(t.windows);
                o.pinned |= t.pinned;
            }
            None => out.push(Task { id: key, ..t }),
        }
    }
    out
}
/// Move a button, or all that is in a folder, to where another one is.
pub fn rearrange(order: &mut Vec<String>, all: &[Folder], what: &str, to: &str) {
    let in_it = |k: &str, id: &String| find(all, k).map_or(id == k, |f| f.apps.contains(id));
    let first = |o: &[String], k: &str| o.iter().position(|id| in_it(k, id));
    let (Some(a), Some(b)) = (first(order, what), first(order, to)) else { return };
    if a == b {
        return;
    }
    let (block, mut rest): (Vec<_>, Vec<_>) = std::mem::take(order).into_iter().partition(|id| in_it(what, id));
    let at = if a < b { rest.iter().rposition(|id| in_it(to, id)).map_or(rest.len(), |i| i + 1) } else { first(&rest, to).unwrap_or(0) };
    rest.splice(at..at, block);
    *order = rest;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(id: &str, w: &[isize]) -> Task {
        Task { id: id.into(), windows: w.to_vec(), pinned: true }
    }
    fn ids(v: &[Task]) -> String {
        v.iter().map(|t| t.id.as_str()).collect::<Vec<_>>().join(" ")
    }
    fn s(v: &str) -> Vec<String> {
        v.split(' ').map(String::from).collect()
    }
    #[test]
    fn apps_go_into_a_folder_and_out_again() {
        let mut f = vec![];
        assert!(put(&mut f, "b", "d") && f[0].apps == ["d", "b"]);
        assert!(put(&mut f, "e", "folder:1") && f[0].apps.len() == 3);
        // The folder dropped on an app takes it in.
        assert!(put(&mut f, "folder:1", "a") && f[0].apps.len() == 4);
        assert!(!put(&mut f, "a", "a"));
        assert!(put(&mut f, "x", "y") && !put(&mut f, "folder:1", "folder:2"));
        assert!(put(&mut f, "x", "folder:1"), "from one into the other");
        assert_eq!((f.len(), of(&f, "x").unwrap().id, of(&f, "y")), (1, 1, None), "one alone needs no folder");
        for a in ["a", "b", "d", "e"] {
            take_out(&mut f, a);
        }
        assert!(f.is_empty());
    }
    #[test]
    fn the_bar_shows_one_icon_for_them() {
        let mut f = vec![];
        put(&mut f, "b", "d");
        let v = fold(vec![t("a", &[1]), t("b", &[2]), t("c", &[]), t("d", &[3, 4])], &f);
        assert_eq!((ids(&v).as_str(), v[1].windows.as_slice()), ("a folder:1 c", &[2, 3, 4][..]));
        assert_eq!(ids(&fold(vec![t("a", &[]), t("c", &[])], &f)), "a c", "with none of them there is no folder either");
    }
    #[test]
    fn a_folder_is_moved_with_all_that_is_in_it() {
        let mut f = vec![];
        put(&mut f, "b", "d");
        let mut o = s("a b c d e");
        rearrange(&mut o, &f, "folder:1", "e");
        assert_eq!(o, s("a c e b d"));
        rearrange(&mut o, &f, "folder:1", "a");
        assert_eq!(o, s("b d a c e"));
        rearrange(&mut o, &f, "e", "folder:1");
        assert_eq!(o, s("e b d a c"));
        rearrange(&mut o, &f, "e", "folder:1");
        assert_eq!(o, s("b d e a c"));
        rearrange(&mut o, &[], "a", "b");
        assert_eq!(o, s("a b d e c"));
    }
}
