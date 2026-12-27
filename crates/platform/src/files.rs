//! Finding files through the index Windows already keeps. Nothing is indexed here.
use windows::core::*;
use windows::Storage::Search::*;
use windows::Storage::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub folder: bool,
}

/// Files and folders under the user's profile whose name contains every word of `query`.
pub fn search(query: &str, max: usize) -> Result<Vec<Hit>> {
    let Some((home, names)) = home().zip(names(query)) else { return Ok(vec![]) };
    find(&home, &names, max)
}
/// The same everywhere else, for those who let Windows index more than their own folders. A disk it does not index has
/// nothing to say, and says so at once.
pub fn elsewhere(query: &str, max: usize) -> Vec<Hit> {
    let Some((home, names)) = home().zip(names(query)) else { return vec![] };
    let filter = format!("{names} AND NOT System.ItemPathDisplay:~<\"{home}\\\"");
    let mut out = vec![];
    for disk in crate::stats::fixed() {
        if out.len() < max {
            out.extend(find(&format!("{disk}:\\"), &filter, max - out.len()).unwrap_or_default());
        }
    }
    out
}

/// Look into the folders themselves, the upper ones first: for whatever is not in the index. Adds to `hits` and tells
/// `found` now and then, until there are enough, nothing is left, `go` says no or it takes too long.
pub fn walk(query: &str, max: usize, hits: &mut Vec<Hit>, go: &dyn Fn() -> bool, found: impl Fn(&[Hit])) {
    let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
    if words.is_empty() {
        return;
    }
    let mut roots: Vec<std::path::PathBuf> = home().map(Into::into).into_iter().collect();
    roots.extend(crate::stats::fixed().into_iter().map(|d| format!("{d}:\\").into()));
    look_into(roots, &words, max, hits, go, found, std::time::Duration::from_secs(5));
}
fn look_into(roots: Vec<std::path::PathBuf>, words: &[String], max: usize, hits: &mut Vec<Hit>, go: &dyn Fn() -> bool, found: impl Fn(&[Hit]), time: std::time::Duration) {
    use std::os::windows::fs::MetadataExt;
    const NOT_THERE: [&str; 9] = ["windows", "program files", "program files (x86)", "programdata", "appdata", "node_modules", "system volume information", "recovery", "__pycache__"];
    const HIDDEN_SYSTEM_LINK: u32 = 0x2 | 0x4 | 0x400;
    let start = std::time::Instant::now();
    let mut told = (hits.len(), start);
    let skip = roots.first().cloned();
    let mut seen_home = false;
    let mut line: std::collections::VecDeque<_> = roots.into();
    while let Some(dir) = line.pop_front() {
        if !go() || start.elapsed() > time {
            break;
        }
        // It is on one of the disks too, but once is enough.
        if Some(&dir) == skip.as_ref() && std::mem::replace(&mut seen_home, true) {
            continue;
        }
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(m) = f.metadata() else { continue };
            let name = f.file_name().to_string_lossy().into_owned();
            let low = name.to_lowercase();
            if m.file_attributes() & HIDDEN_SYSTEM_LINK != 0 || low.starts_with(['.', '$']) {
                continue;
            }
            let path = f.path();
            if words.iter().all(|w| low.contains(w.as_str())) {
                let p = path.to_string_lossy().into_owned();
                if !hits.iter().any(|h| h.path.eq_ignore_ascii_case(&p)) {
                    hits.push(Hit { name, path: p, folder: m.is_dir() });
                    if hits.len() >= max {
                        return found(hits);
                    }
                }
            }
            if m.is_dir() && !NOT_THERE.contains(&low.as_str()) {
                line.push_back(path);
            }
        }
        if hits.len() > told.0 && told.1.elapsed().as_millis() > 250 {
            told = (hits.len(), std::time::Instant::now());
            found(hits);
        }
    }
    if hits.len() > told.0 && go() {
        found(hits);
    }
}

/// What programs keep for themselves, and shortcuts to apps, which are found as apps.
const OF_NO_USE: [&str; 2] = [r"\AppData\", r"\Start Menu\"];

fn home() -> Option<String> {
    std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty())
}
/// The question to the index: every word somewhere in the name.
fn names(query: &str) -> Option<String> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':'], "")).filter(|w| !w.is_empty()).collect();
    (!words.is_empty()).then(|| words.iter().map(|w| format!("System.FileName:~=\"{w}\"")).collect::<Vec<_>>().join(" AND "))
}
fn find(dir: &str, filter: &str, max: usize) -> Result<Vec<Hit>> {
    let o = QueryOptions::new()?;
    o.SetFolderDepth(FolderDepth::Deep)?;
    o.SetIndexerOption(IndexerOption::OnlyUseIndexer)?;
    o.SetUserSearchFilter(&HSTRING::from(filter))?;
    let sort = o.SortOrder()?;
    sort.Clear()?;
    sort.Append(&SortEntry { PropertyName: h!("System.DateModified").clone(), AscendingOrder: false })?;
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir))?.join()?;
    let items = dir.CreateItemQueryWithOptions(&o)?.GetItemsAsync(0, max as u32)?.join()?;
    Ok(items
        .into_iter()
        .filter_map(|i| Some(Hit { name: i.Name().ok()?.to_string(), path: i.Path().ok()?.to_string(), folder: i.IsOfType(StorageItemTypes::Folder).unwrap_or(false) }))
        .filter(|h| !h.path.is_empty() && !OF_NO_USE.iter().any(|p| h.path.contains(p)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_what_is_not_indexed() {
        let root = std::env::temp_dir().join(format!("styled-walk-{}", std::process::id()));
        let deep = root.join("one").join("Holiday Plans");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(root.join("node_modules").join("holiday")).unwrap();
        std::fs::write(deep.join("the holiday list.txt"), "x").unwrap();
        let look = |q: &str, max, go: bool| {
            let mut v = vec![];
            let words: Vec<String> = q.split_whitespace().map(|w| w.to_string()).collect();
            look_into(vec![root.clone()], &words, max, &mut v, &|| go, |_| {}, std::time::Duration::from_secs(5));
            v.into_iter().map(|h| (h.name, h.folder)).collect::<Vec<_>>()
        };
        assert_eq!(look("holiday", 8, true), [("Holiday Plans".into(), true), ("the holiday list.txt".into(), false)]);
        assert_eq!(look("list holiday", 8, true).len(), 1);
        assert_eq!(look("holiday", 1, true).len(), 1);
        assert!(look("holiday", 8, false).is_empty(), "something else is typed");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
