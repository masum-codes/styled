//! What a file explorer asks of Windows: what is in a folder, what is pinned, and everything that is done to files.
//! Files are only ever copied, moved and deleted by Windows itself, with its own questions and its Recycle Bin.
use crate::going::{self, Answer, Ask, Kind, Work};
use crate::util::take;
use crate::Post;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Stands for the Recycle Bin where a path is expected.
pub const BIN: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";
const QUICK: &str = "shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub folder: bool,
    /// What Windows calls files like this.
    pub kind: String,
    pub size: u64,
    /// When it was changed, in UTC seconds; in the Recycle Bin when it was deleted.
    pub when: i64,
    /// Shown only because the user wants to see such files.
    pub hidden: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Sort {
    #[default]
    Name,
    Date,
    Type,
    Size,
}

fn wide(s: &str) -> HSTRING {
    HSTRING::from(s)
}
pub(crate) fn item(path: &str) -> Result<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&wide(path), None) }
}
/// 1601 and steps of 100 ns, as seconds since 1970.
pub(crate) fn seconds(t: u64) -> i64 {
    t as i64 / 10_000_000 - 11_644_473_600
}
fn numbers(a: &str, b: &str) -> std::cmp::Ordering {
    unsafe { StrCmpLogicalW(&wide(a), &wide(b)) }.cmp(&0)
}

/// Folders first, whatever the order; what is the same otherwise goes by its name.
pub fn arrange(v: &mut [Item], by: Sort, down: bool) {
    v.sort_by(|a, b| {
        let turn = |o: std::cmp::Ordering| if down { o.reverse() } else { o };
        let own = match by {
            Sort::Name => std::cmp::Ordering::Equal,
            Sort::Date => a.when.cmp(&b.when),
            Sort::Type => a.kind.to_lowercase().cmp(&b.kind.to_lowercase()),
            Sort::Size => a.size.cmp(&b.size),
        };
        b.folder.cmp(&a.folder).then(turn(own)).then_with(|| if by == Sort::Name { turn(numbers(&a.name, &b.name)) } else { numbers(&a.name, &b.name) })
    });
}

const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
fn wants(name: &str) -> u32 {
    crate::util::reg_u32(windows::Win32::System::Registry::HKEY_CURRENT_USER, ADVANCED, name).unwrap_or(0)
}

/// What is hidden: 0 as Windows is set, 1 stays hidden, 2 is shown, whatever it is.
pub static SECRET: AtomicU32 = AtomicU32::new(0);
/// Whether hidden files are shown, and those of the system.
pub fn sees() -> (bool, bool) {
    match SECRET.load(SeqCst) {
        1 => (false, false),
        2 => (true, true),
        _ => (wants("Hidden") == 1, wants("ShowSuperHidden") == 1),
    }
}

/// The name as it is shown: without the ending where Windows is set to leave it out.
fn shown(name: &str, folder: bool, no_ends: bool) -> String {
    let p = Path::new(name);
    let end = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !folder && (matches!(end.as_str(), "lnk" | "url") || no_ends && !end.is_empty()) {
        return p.file_stem().map_or(name.into(), |s| s.to_string_lossy().into_owned());
    }
    name.into()
}
fn kind_of(name: &str, folder: bool, known: &mut HashMap<String, String>) -> String {
    let end = if folder { "/".into() } else { Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() };
    known
        .entry(end.clone())
        .or_insert_with(|| unsafe {
            let mut i = SHFILEINFOW::default();
            let (name, like) = if folder { ("folder".into(), FILE_ATTRIBUTE_DIRECTORY) } else { (format!("x.{end}"), FILE_ATTRIBUTE_NORMAL) };
            SHGetFileInfoW(&wide(&name), like, Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES);
            crate::util::text(&i.szTypeName)
        })
        .clone()
}

fn made(path: &Path, m: &std::fs::Metadata, no_ends: bool, known: &mut HashMap<String, String>) -> Item {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = m.file_attributes() & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    Item {
        kind: kind_of(&name, folder, known),
        name: shown(&name, folder, no_ends),
        path: path.to_string_lossy().into_owned(),
        folder,
        size: if folder { 0 } else { m.len() },
        when: seconds(m.last_write_time()),
        hidden: m.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0 != 0,
    }
}

/// What is in a folder. The desktop is two of them: the user's own, and the one of everybody.
pub fn list(path: &str) -> std::result::Result<Vec<Item>, String> {
    if path == BIN {
        return Ok(bin());
    }
    let ((hidden, system), no_ends) = (sees(), wants("HideFileExt") == 1);
    if crate::drives::is_shell(path) {
        return crate::drives::list(path).map(|v| v.into_iter().filter(|i| hidden || !i.hidden).collect()).map_err(|e| e.message());
    }
    let mut known = HashMap::new();
    let mut out = vec![];
    let mut dirs = vec![path.to_string()];
    if known_folder(&FOLDERID_Desktop).is_some_and(|d| same(&d, path)) {
        dirs.extend(known_folder(&FOLDERID_PublicDesktop));
    }
    for (i, d) in dirs.iter().enumerate() {
        let all = match std::fs::read_dir(d) {
            Ok(a) => a,
            Err(e) if i == 0 => return Err(e.to_string()),
            Err(_) => continue,
        };
        for f in all.flatten() {
            let Ok(m) = f.metadata() else { continue };
            let a = m.file_attributes();
            let secret = a & FILE_ATTRIBUTE_HIDDEN.0 != 0;
            if secret && (!hidden || a & FILE_ATTRIBUTE_SYSTEM.0 != 0 && !system) {
                continue;
            }
            out.push(made(&f.path(), &m, no_ends, &mut known));
        }
    }
    Ok(out)
}
/// One file, as a folder would list it.
pub fn one(path: &str) -> Option<Item> {
    let p = Path::new(path);
    Some(made(p, &std::fs::metadata(p).ok()?, wants("HideFileExt") == 1, &mut HashMap::new()))
}

pub fn same(a: &str, b: &str) -> bool {
    let t = |s: &str| s.trim_end_matches('\\').to_lowercase();
    t(a) == t(b)
}
/// The folder something is in; `None` for a disk.
pub fn parent(path: &str) -> Option<String> {
    if path.starts_with("::") {
        return crate::drives::above(path);
    }
    let p = Path::new(path).parent()?.to_string_lossy().into_owned();
    // `\\server\share` is as far as it goes.
    (!p.is_empty() && p != "\\\\").then_some(p)
}
pub fn known_folder(id: &GUID) -> Option<String> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(take) }
}
/// What Windows calls a place, in its language.
pub fn title(path: &str) -> String {
    let own = || Path::new(path).file_name().map_or(path.to_string(), |n| n.to_string_lossy().into_owned());
    item(path).and_then(|i| unsafe { i.GetDisplayName(SIGDN_NORMALDISPLAY) }).map(take).ok().filter(|t| !t.is_empty()).unwrap_or_else(own)
}
/// The way to a place, as names and paths.
pub fn trail(path: &str) -> Vec<(String, String)> {
    let mut out = vec![(title(path), path.to_string())];
    let mut at = path.to_string();
    while let Some(p) = parent(&at) {
        out.push((title(&p), p.clone()));
        at = p;
    }
    out.reverse();
    // The user's own folders are at home: nobody needs the way there.
    let home = known_folder(&FOLDERID_Profile);
    if let Some(i) = home.and_then(|h| out.iter().position(|o| same(&o.1, &h))).filter(|i| i + 1 < out.len()) {
        out.drain(..=i);
    }
    out
}
/// The folders everybody has, if Windows will not say what is pinned.
fn usual() -> Vec<(String, String)> {
    [FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos].iter().filter_map(known_folder).map(|p| (title(&p), p)).collect()
}
/// A path written by hand, with `%names%` in it or in quotes.
pub fn typed(s: &str) -> Option<String> {
    if crate::drives::is_shell(s) {
        return Some(s.into());
    }
    let s = s.trim().trim_matches('"').replace('/', "\\");
    let mut b = [0u16; 2048];
    let n = unsafe { windows::Win32::System::Environment::ExpandEnvironmentStringsW(&wide(&s), Some(&mut b)) };
    let s = if n > 0 { crate::util::text(&b) } else { s };
    let s = if s.len() == 2 && s.ends_with(':') { s + "\\" } else { s };
    (!s.is_empty() && Path::new(&s).is_absolute() && Path::new(&s).exists()).then_some(s)
}

// Quick access. It is the one of Windows, so both explorers show the same.

unsafe fn quick() -> Result<Vec<IShellItem>> {
    unsafe {
        let all: IEnumShellItems = item(QUICK)?.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let mut one = [None];
            if all.Next(&mut one, None).is_err() {
                break;
            }
            let [Some(i)] = one else { break };
            out.push(i);
        }
        Ok(out)
    }
}
fn property(name: PCWSTR) -> Result<PROPERTYKEY> {
    let mut k = PROPERTYKEY::default();
    unsafe { PSGetPropertyKeyFromName(name, &mut k)? };
    Ok(k)
}
/// The folders pinned to Quick access, with their names.
pub fn pins() -> Vec<(String, String)> {
    let read = || -> Result<Vec<(String, String)>> {
        let key = property(w!("System.Home.IsPinned"))?;
        Ok(unsafe { quick()? }
            .into_iter()
            .filter(|i| i.cast::<IShellItem2>().and_then(|i| unsafe { i.GetBool(&key) }).is_ok_and(|b| b.as_bool()))
            .filter_map(|i| unsafe { Some((take(i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?), take(i.GetDisplayName(SIGDN_FILESYSPATH).ok()?))) })
            .collect())
    };
    read().unwrap_or_else(|_| usual())
}
unsafe fn verb(i: &IShellItem, a: PCSTR, w: PCWSTR) -> Result<()> {
    unsafe {
        let m: IContextMenu = i.BindToHandler(None, &BHID_SFUIObject)?;
        let pop = CreatePopupMenu()?;
        let done = m.QueryContextMenu(pop, 0, 1, 0x7fff, CMF_NORMAL).ok().and_then(|_| {
            let c = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: 0x4000 | SEE_MASK_NOASYNC, lpVerb: a, lpVerbW: w, nShow: SW_SHOWNORMAL.0, ..Default::default() };
            m.InvokeCommand(&c as *const _ as *const CMINVOKECOMMANDINFO)
        });
        let _ = DestroyMenu(pop);
        done
    }
}
/// Pin a folder to Quick access, or take it off. Loads what other programs add to menus, so it belongs into a process
/// of its own.
pub fn pin(path: &str, on: bool) -> bool {
    let there = || pins().iter().any(|p| same(&p.1, path));
    if there() == on {
        return true;
    }
    unsafe {
        let _ = if on {
            item(path).and_then(|i| verb(&i, s!("pintohome"), w!("pintohome")))
        } else {
            quick().and_then(|v| {
                let i = v.into_iter().find(|i| i.GetDisplayName(SIGDN_FILESYSPATH).is_ok_and(|p| same(&take(p), path)));
                verb(&i.ok_or_else(|| Error::from(E_FAIL))?, s!("unpinfromhome"), w!("unpinfromhome"))
            })
        };
        // It is written a moment later.
        for _ in 0..30 {
            if there() == on {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    false
}

// The Recycle Bin.

/// Something in the Recycle Bin: `note` is the small file in which Windows wrote down where `file` was.
struct Thrown {
    note: std::path::PathBuf,
    file: String,
    was: String,
    size: u64,
    when: i64,
}
/// Version, size, time and path, as Windows has written them since Vista.
fn read_note(b: &[u8]) -> Option<(u64, i64, String)> {
    let n = |at: usize| Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?));
    // Up to Windows 8 the path has a fixed length, later it is written before it.
    let from = match n(0)? {
        1 => 24,
        2 => 28,
        _ => return None,
    };
    let path: Vec<u16> = b.get(from..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    let path = String::from_utf16_lossy(&path);
    (!path.is_empty()).then_some((n(8)?, seconds(n(16)?), path))
}
/// Windows' own list of these is empty at times although they are there, so they are read from the disks.
fn thrown() -> Vec<Thrown> {
    let mut out = vec![];
    for d in crate::drives::local() {
        // One folder for every user; those of others do not open.
        for f in std::fs::read_dir(format!(r"{d}$Recycle.Bin")).into_iter().flatten().flatten() {
            for note in std::fs::read_dir(f.path()).into_iter().flatten().flatten() {
                let name = note.file_name().to_string_lossy().into_owned();
                let Some(end) = name.strip_prefix("$I") else { continue };
                let file = f.path().join(format!("$R{end}"));
                if let Some((size, when, was)) = std::fs::read(note.path()).ok().filter(|_| file.exists()).and_then(|b| read_note(&b)) {
                    out.push(Thrown { note: note.path(), file: file.to_string_lossy().into_owned(), was, size, when });
                }
            }
        }
    }
    out
}
fn bin() -> Vec<Item> {
    let item = |t: Thrown| {
        let folder = Path::new(&t.file).is_dir();
        Item { name: last(&t.was), folder, size: if folder { 0 } else { t.size }, when: t.when, kind: one(&t.file).map(|i| i.kind).unwrap_or_default(), hidden: false, path: t.file }
    };
    thrown().into_iter().map(item).collect()
}
fn last(path: &str) -> String {
    Path::new(path).file_name().map_or(path.into(), |n| n.to_string_lossy().into_owned())
}
/// Forget where those were that are not in the bin any more.
fn forget(notes: &[Thrown]) {
    for t in notes.iter().filter(|t| !Path::new(&t.file).exists()) {
        let _ = std::fs::remove_file(&t.note);
    }
    bin_changed();
}
/// Windows asks whether that is meant before anything goes.
pub fn empty_bin() {
    let _ = unsafe { SHEmptyRecycleBinW(None, None, 0) };
    bin_changed();
}
/// Windows shows its Recycle Bin from memory: it has to be told, or things stay there that are gone.
fn bin_changed() {
    unsafe {
        let mut id = std::ptr::null_mut();
        if SHParseDisplayName(&wide(BIN), None, &mut id, 0, None).is_ok() {
            SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_IDLIST, Some(id as _), None);
            SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_IDLIST, Some(id as _), None);
            ILFree(Some(id));
        }
        for d in thrown_places() {
            SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, Some(wide(&d).as_ptr() as _), None);
        }
        update_bin_icon();
    }
}
// Windows has this, but its descriptions leave it out.
windows_core::link!("shell32.dll" "system" "SHUpdateRecycleBinIcon" fn update_bin_icon());
/// The folders of this user, one on each disk.
fn thrown_places() -> Vec<String> {
    let all = crate::drives::local().into_iter().flat_map(|d| std::fs::read_dir(format!(r"{d}$Recycle.Bin")).into_iter().flatten().flatten());
    all.filter(|f| std::fs::read_dir(f.path()).is_ok()).map(|f| f.path().to_string_lossy().into_owned()).collect()
}
unsafe fn restore(op: &IFileOperation, all: &[Thrown]) -> Result<()> {
    unsafe {
        for t in all {
            let to = parent(&t.was).ok_or_else(|| Error::from(E_FAIL))?;
            let _ = std::fs::create_dir_all(&to);
            op.MoveItem(&item(&t.file)?, &item(&to)?, &wide(&last(&t.was)), None)?;
        }
        op.PerformOperations()
    }
}

// Doing something to files.

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Copy(Vec<String>, String),
    Move(Vec<String>, String),
    /// `true`: for good, after Windows has asked.
    Delete(Vec<String>, bool),
    Rename(String, String),
    /// A new folder in this one, with this name.
    New(String, String),
    /// What is in the clipboard goes into this folder.
    Paste(String),
    Restore(Vec<String>),
    EmptyBin,
}

/// How much is still being done; this process must not end before.
static BUSY: AtomicUsize = AtomicUsize::new(0);
pub fn busy() -> bool {
    BUSY.load(SeqCst) > 0
}
/// On a thread of its own that may show windows.
pub fn apart(name: &str, f: impl FnOnce() + Send + 'static) {
    BUSY.fetch_add(1, SeqCst);
    let r = std::thread::Builder::new().name(name.into()).spawn(move || {
        unsafe {
            let _ = OleInitialize(None);
        }
        f();
        unsafe { OleUninitialize() };
        BUSY.fetch_sub(1, SeqCst);
    });
    if r.is_err() {
        BUSY.fetch_sub(1, SeqCst);
    }
}

unsafe fn id_of(path: &str) -> *mut ITEMIDLIST {
    unsafe {
        if !path.starts_with("::") {
            return ILCreateFromPathW(&wide(path));
        }
        let mut id = std::ptr::null_mut();
        let _ = SHParseDisplayName(&wide(path), None, &mut id, 0, None);
        id
    }
}
fn many(paths: &[String]) -> Result<IShellItemArray> {
    unsafe {
        let ids: Vec<_> = paths.iter().map(|p| id_of(p) as *const ITEMIDLIST).filter(|p| !p.is_null()).collect();
        if ids.is_empty() {
            return Err(E_FAIL.into());
        }
        let all = SHCreateShellItemArrayFromIDLists(&ids);
        ids.iter().for_each(|p| ILFree(Some(*p)));
        all
    }
}
/// The same object Windows' own explorer hands to other programs.
pub fn load(paths: &[String]) -> Result<IDataObject> {
    unsafe { many(paths)?.BindToHandler(None, &BHID_DataObject) }
}

/// Do it now, which may take as long as it takes. `owner` is the window its questions belong to.
pub fn work(job: Job, owner: isize) -> Result<()> {
    unsafe {
        let owner = crate::util::hwnd(owner);
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        if !owner.is_invalid() {
            op.SetOwnerWindow(owner)?;
        }
        let base = FOF_ALLOWUNDO | FOF_NOCONFIRMMKDIR | FOFX_ADDUNDORECORD;
        op.SetOperationFlags(base)?;
        match job {
            Job::Copy(paths, to) => {
                return carry(&op, base, &paths, &to, false).map(|_| ());
            }
            Job::Move(paths, to) => {
                return carry(&op, base, &paths, &to, true).map(|_| ());
            }
            // Whoever asks for good has asked the user already: Windows does not always do that.
            Job::Delete(paths, forever) => {
                op.SetOperationFlags(if forever { FOF_NOCONFIRMMKDIR | FOF_NOCONFIRMATION } else { base | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOFX_RECYCLEONDELETE })?;
                op.DeleteItems(&many(&paths)?)?;
                let gone: Vec<Thrown> = if paths.iter().any(|p| p.contains(r"\$Recycle.Bin\")) { thrown().into_iter().filter(|t| paths.iter().any(|p| same(p, &t.file))).collect() } else { vec![] };
                let done = going::perform(&op, Kind::Delete);
                forget(&gone);
                return done;
            }
            Job::Rename(path, name) => op.RenameItem(&item(&path)?, &wide(&name), None)?,
            Job::New(folder, name) => {
                op.SetOperationFlags(base | FOF_RENAMEONCOLLISION)?;
                op.NewItem(&item(&folder)?, FILE_ATTRIBUTE_DIRECTORY.0, &wide(&name), None, None)?;
            }
            Job::Paste(to) => return paste(&op, base, &to, owner),
            Job::Restore(paths) => {
                op.SetOperationFlags(base | FOF_RENAMEONCOLLISION)?;
                let all: Vec<Thrown> = thrown().into_iter().filter(|t| paths.iter().any(|p| same(p, &t.file))).collect();
                let done = restore(&op, &all);
                forget(&all);
                return done;
            }
            Job::EmptyBin => {
                let done = SHEmptyRecycleBinW(Some(owner), None, 0);
                bin_changed();
                return done;
            }
        }
        op.PerformOperations()
    }
}

fn drop_effect() -> u16 {
    unsafe { RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) as u16 }
}
fn effect_format() -> FORMATETC {
    FORMATETC { cfFormat: drop_effect(), ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}
/// Whether what is in the clipboard was cut.
fn was_cut(d: &IDataObject) -> bool {
    unsafe {
        let Ok(mut m) = d.GetData(&effect_format()) else { return false };
        let mut cut = false;
        if m.tymed == TYMED_HGLOBAL.0 as u32 {
            let p = GlobalLock(m.u.hGlobal) as *const u32;
            if !p.is_null() {
                cut = *p & DROPEFFECT_MOVE.0 != 0 && *p & DROPEFFECT_COPY.0 == 0;
                let _ = GlobalUnlock(m.u.hGlobal);
            }
        }
        ReleaseStgMedium(&mut m);
        cut
    }
}
/// The files in it, if they are files of a disk.
pub fn paths_in(d: &IDataObject) -> Vec<String> {
    unsafe {
        let f = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let Ok(mut m) = d.GetData(&f) else { return vec![] };
        let v = crate::clipboard::dropped(HDROP(m.u.hGlobal.0));
        ReleaseStgMedium(&mut m);
        v
    }
}
/// What there is to carry, once it is known what is there already: files and folders, each with the folder it goes into.
#[derive(Default, Debug, PartialEq)]
struct Load {
    free: Vec<(String, String)>,
    /// These would take the place of others.
    clash: Vec<(String, String)>,
    /// Folders that are on both sides. What is in them is above.
    merged: Vec<String>,
}
fn beside(path: &str, folder: &str) -> Option<std::path::PathBuf> {
    Some(Path::new(folder).join(Path::new(path).file_name()?))
}
fn look_ahead(paths: &[String], to: &str, all: &mut Load) {
    for p in paths {
        let there = beside(p, to).and_then(|t| Some((std::fs::symlink_metadata(&t).ok()?, t)));
        match there {
            None => all.free.push((p.clone(), to.into())),
            // Into itself: that is for Windows to refuse.
            Some((_, t)) if same(&t.to_string_lossy(), p) => all.free.push((p.clone(), to.into())),
            Some((m, t)) if m.is_dir() && std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) => {
                all.merged.push(p.clone());
                let inside: Vec<String> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.path().to_string_lossy().into_owned()).collect();
                look_ahead(&inside, &t.to_string_lossy(), all);
            }
            Some(_) => all.clash.push((p.clone(), to.into())),
        }
    }
}
fn question(all: &Load, paths: &[String], to: &str) -> Ask {
    let first = all.clash.first().cloned().or(all.merged.first().map(|p| (p.clone(), paths.iter().any(|x| x == p).then(|| to.to_string()).unwrap_or_default()))).unwrap_or_default();
    let old = beside(&first.0, &first.1).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let about = |p: &str| std::fs::metadata(p).map(|m| (if m.is_dir() { 0 } else { m.len() }, seconds(m.last_write_time()))).unwrap_or_default();
    let name = Path::new(&first.0).file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ask { files: all.clash.len() as u64, folders: all.merged.len() as u64, name, new_is: about(&first.0), old_is: about(&old), new: first.0, old }
}
/// Copy or move files into a folder. Whether all of it was done.
unsafe fn carry(op: &IFileOperation, base: FILEOPERATION_FLAGS, paths: &[String], to: &str, cut: bool) -> Result<bool> {
    unsafe {
        let work = Work::new(if cut { Kind::Move } else { Kind::Copy });
        let from = paths.first().and_then(|p| parent(p)).map(|p| title(&p)).unwrap_or_default();
        // Beside itself a copy gets another name, without a question.
        if paths.iter().all(|p| parent(p).is_some_and(|d| same(&d, to))) {
            if cut {
                return Ok(true);
            }
            op.SetOperationFlags(base | FOF_RENAMEONCOLLISION)?;
            op.CopyItems(&many(paths)?, &item(to)?)?;
            return work.perform(op);
        }
        let mut all = Load::default();
        if Path::new(to).is_absolute() && paths.iter().all(|p| Path::new(p).is_absolute()) {
            look_ahead(paths, to, &mut all);
        }
        let answer = if all.clash.is_empty() && all.merged.is_empty() { None } else { work.ask(question(&all, paths, to), from, title(to)) };
        sorted_out(op, base, paths, to, cut, all, answer, &work)
    }
}
#[allow(clippy::too_many_arguments)]
unsafe fn sorted_out(op: &IFileOperation, base: FILEOPERATION_FLAGS, paths: &[String], to: &str, cut: bool, all: Load, answer: Option<Answer>, work: &Work) -> Result<bool> {
    unsafe {
        let put = |paths: &[String], to: &str| {
            let (all, to) = (many(paths)?, item(to)?);
            if cut { op.MoveItems(&all, &to) } else { op.CopyItems(&all, &to) }
        };
        let (flags, mut list) = match answer {
            // Nothing is in the way, or Windows has to ask.
            None => {
                put(paths, to)?;
                return work.perform(op);
            }
            Some(Answer::Stop) => return Ok(false),
            // Whole folders, each with another name.
            Some(Answer::Both) if all.clash.is_empty() => {
                op.SetOperationFlags(base | FOF_RENAMEONCOLLISION)?;
                put(paths, to)?;
                return work.perform(op);
            }
            Some(Answer::Skip) => (base, all.free),
            Some(a) => (base | if a == Answer::Both { FOF_RENAMEONCOLLISION } else { FOF_NOCONFIRMATION }, all.free.into_iter().chain(all.clash).collect()),
        };
        op.SetOperationFlags(flags)?;
        list.sort_by(|a, b| a.1.cmp(&b.1));
        for one in list.chunk_by(|a, b| a.1 == b.1) {
            put(&one.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), &one[0].1)?;
        }
        let whole = list.is_empty() || work.perform(op)?;
        if cut && whole {
            // The inner ones come later in the list. What was left out keeps its folder.
            all.merged.iter().rev().for_each(|d| {
                let _ = std::fs::remove_dir(d);
            });
        }
        Ok(whole)
    }
}
unsafe fn paste(op: &IFileOperation, base: FILEOPERATION_FLAGS, to: &str, owner: HWND) -> Result<()> {
    unsafe {
        let d = OleGetClipboard()?;
        let (cut, paths) = (was_cut(&d), paths_in(&d));
        if paths.is_empty() {
            // Not files of a disk, but something a program would make into files.
            return crate::context::put(&item(to)?, false, owner);
        }
        if carry(op, base, &paths, to, cut)? && cut {
            // Cut once, pasted once.
            let _ = OleSetClipboard(None);
        }
        Ok(())
    }
}
/// Put files into the clipboard, to be copied or moved when they are pasted. Needs a thread with `OleInitialize`.
pub fn clip(paths: &[String], cut: bool) -> Result<()> {
    unsafe {
        let d = load(paths)?;
        let g = GlobalAlloc(GMEM_MOVEABLE, 4)?;
        let p = GlobalLock(g) as *mut u32;
        if p.is_null() {
            return Err(E_OUTOFMEMORY.into());
        }
        *p = if cut { DROPEFFECT_MOVE.0 } else { DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0 };
        let _ = GlobalUnlock(g);
        d.SetData(&effect_format(), &STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, ..Default::default() }, true)?;
        OleSetClipboard(&d)?;
        // It stays when this window is closed.
        OleFlushClipboard()
    }
}
pub fn can_paste() -> bool {
    crate::context::can_paste()
}

/// Drag files out of `owner`, until they are let go. The picture under the pointer is made by Windows.
pub fn drag(owner: isize, paths: &[String]) -> Result<()> {
    unsafe { SHDoDragDrop(Some(crate::util::hwnd(owner)), &load(paths)?, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK).map(|_| ()) }
}
/// What takes things that are dropped on a folder: it knows best whether they are copied or moved.
pub fn target(path: &str) -> Result<IDropTarget> {
    unsafe { item(path)?.BindToHandler(None, &BHID_SFUIObject) }
}
/// Whether these lie in this folder already, or are it.
pub fn at_home(d: &IDataObject, folder: &str) -> bool {
    let v = paths_in(d);
    !v.is_empty() && v.iter().all(|p| same(p, folder) || parent(p).is_some_and(|x| same(&x, folder)))
}

/// Let the user choose a folder. Needs a thread that may show windows.
pub fn choose_folder(owner: isize, title: &str) -> Option<String> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        d.SetTitle(&wide(title)).ok()?;
        d.Show(Some(crate::util::hwnd(owner))).ok()?;
        d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(take)
    }
}

/// Tells when something in a folder changes, until another one is watched.
#[derive(Clone, Default)]
pub struct Watch(Arc<AtomicU32>);
impl Watch {
    /// Let go of the folder.
    pub fn off(&self) {
        self.0.fetch_add(1, SeqCst);
    }
    pub fn on(&self, path: &str, post: Post<()>) {
        let (now, turn) = (self.0.fetch_add(1, SeqCst) + 1, self.0.clone());
        if path == BIN || !Path::new(path).is_absolute() {
            return;
        }
        // Whoever watches a stick holds on to it, and then it cannot be taken out: there it is looked at again and again.
        if crate::drives::comes_and_goes(path) {
            let path = path.to_string();
            crate::util::thread("folder", move || {
                let look = || {
                    let mut h = std::hash::DefaultHasher::new();
                    for f in std::fs::read_dir(&path).ok()?.flatten() {
                        let m = f.metadata().ok();
                        (f.file_name(), m.as_ref().map(|m| (m.len(), m.last_write_time(), m.file_attributes()))).hash(&mut h);
                    }
                    Some(h.finish())
                };
                let mut last = look();
                for n in 1u32.. {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    if turn.load(SeqCst) != now {
                        return;
                    }
                    if n % 5 == 0 {
                        let next = look();
                        if next != last {
                            last = next;
                            post(());
                        }
                    }
                }
            });
            return;
        }
        let path = wide(path);
        crate::util::thread("folder", move || unsafe {
            let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES;
            let Ok(h) = FindFirstChangeNotificationW(&path, false, what) else { return };
            while turn.load(SeqCst) == now {
                if WaitForSingleObject(h, 400) != WAIT_OBJECT_0 {
                    continue;
                }
                // Many at once are one change.
                std::thread::sleep(std::time::Duration::from_millis(120));
                if turn.load(SeqCst) != now || FindNextChangeNotification(h).is_err() {
                    break;
                }
                post(());
            }
            let _ = FindCloseChangeNotification(h);
        });
    }
}

/// How far a search has got.
pub enum Hunt {
    /// All that was found so far, and whether that is the end.
    Found(Vec<Item>, bool),
    /// The folder it is looking in now.
    In(String),
}
/// More than this nobody looks through.
pub const MOST: usize = 5000;

/// Says whether a name has all these words in it.
pub fn fits(query: &str) -> impl Fn(&str) -> bool + Sync {
    let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
    move |name| {
        let low = name.to_lowercase();
        words.iter().all(|w| low.contains(w.as_str()))
    }
}
/// The best ones first: those that begin with it, and of these the ones that are easiest to reach.
fn ranked(mut v: Vec<Item>, query: &str) -> Vec<Item> {
    let q = query.trim().to_lowercase();
    v.sort_by_cached_key(|i| {
        let low = i.name.to_lowercase();
        let stem = low.rsplit_once('.').map_or(low.as_str(), |s| s.0);
        let how = if low == q || stem == q { 0 } else if low.starts_with(&q) { 1 } else { 2 };
        (how, i.path.matches('\\').count(), low)
    });
    v
}
/// Look for names with all these words in them, in these folders and everything below, hidden or not.
pub fn search(roots: &[String], query: &str, go: &dyn Fn() -> bool, tell: &dyn Fn(Hunt)) {
    use std::path::PathBuf;
    use std::sync::{atomic::AtomicBool, Condvar, Mutex, MutexGuard, PoisonError};
    fn held<'a, T>(e: PoisonError<MutexGuard<'a, T>>) -> MutexGuard<'a, T> {
        e.into_inner()
    }
    if query.trim().is_empty() {
        return tell(Hunt::Found(vec![], true));
    }
    let fits = fits(query);
    // The bin and phones are looked through as they are listed.
    if let Some(r) = roots.first().filter(|r| r.starts_with("::")) {
        let v = list(r).unwrap_or_default().into_iter().filter(|i| fits(&i.name)).collect();
        if go() {
            tell(Hunt::Found(v, true));
        }
        return;
    }
    let no_ends = wants("HideFileExt") == 1;
    struct Line {
        next: std::collections::VecDeque<PathBuf>,
        /// Folders somebody is in right now, which may lead to more.
        open: usize,
    }
    let tops: Vec<PathBuf> = roots.iter().map(PathBuf::from).collect();
    let line = Mutex::new(Line { next: tops.iter().cloned().collect(), open: 0 });
    let (more, stop) = (Condvar::new(), AtomicBool::new(false));
    let (out, at) = (Mutex::new(Vec::<Item>::new()), Mutex::new(String::new()));
    let walk = || {
        let mut known = HashMap::new();
        loop {
            let mut l = line.lock().unwrap_or_else(held);
            let d = loop {
                if stop.load(SeqCst) || l.next.is_empty() && l.open == 0 {
                    more.notify_all();
                    return;
                }
                if let Some(d) = l.next.pop_front() {
                    break d;
                }
                l = more.wait(l).unwrap_or_else(held);
            };
            l.open += 1;
            drop(l);
            if let Ok(mut a) = at.try_lock() {
                *a = d.to_string_lossy().into_owned();
            }
            let (mut below, mut found) = (vec![], vec![]);
            for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                if stop.load(SeqCst) {
                    break;
                }
                let Ok(m) = f.metadata() else { continue };
                let name = f.file_name();
                let name = name.to_string_lossy();
                // What was thrown away has a place of its own.
                if name.eq_ignore_ascii_case("$Recycle.Bin") {
                    continue;
                }
                if fits(&name) {
                    found.push(made(&f.path(), &m, no_ends, &mut known));
                }
                // Links to other places could lead round in circles, and what has a turn of its own has it only once.
                if m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 && !tops.contains(&f.path()) {
                    below.push(f.path());
                }
            }
            if !found.is_empty() {
                let mut o = out.lock().unwrap_or_else(held);
                o.extend(found);
                if o.len() >= MOST {
                    o.truncate(MOST);
                    stop.store(true, SeqCst);
                }
            }
            let mut l = line.lock().unwrap_or_else(held);
            l.next.extend(below);
            l.open -= 1;
            more.notify_all();
        }
    };
    std::thread::scope(|s| {
        let all: Vec<_> = (0..6).map(|_| s.spawn(walk)).collect();
        let (mut told, mut place, mut wait) = (0, String::new(), 25);
        while !all.iter().all(|t| t.is_finished()) {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            if !go() {
                stop.store(true, SeqCst);
                more.notify_all();
                continue;
            }
            let v = Some(out.lock().unwrap_or_else(held)).filter(|o| o.len() > told).map(|o| o.clone());
            // The more there is, the longer it takes to show.
            wait = if told > 1000 { 400 } else { 110 };
            if let Some(v) = v {
                told = v.len();
                tell(Hunt::Found(ranked(v, query), false));
            }
            let now = at.lock().unwrap_or_else(held).clone();
            if now != place {
                place = now.clone();
                tell(Hunt::In(now));
            }
        }
    });
    if go() {
        tell(Hunt::Found(ranked(out.into_inner().unwrap_or_else(|e| e.into_inner()), query), true));
    }
}

// Properties.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shortcut {
    pub target: String,
    pub args: String,
    pub start_in: String,
    pub note: String,
    /// 1 normal, 3 maximised, 7 minimised.
    pub window: i32,
    pub keys: String,
    /// The same as Windows keeps it: the key, and above it what is held with it.
    pub key: u16,
    /// It starts as administrator.
    pub admin: bool,
    /// It leads to something that has no path, such as an app of the store.
    pub fixed: bool,
}
/// Everything the window with the properties shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props {
    pub paths: Vec<String>,
    pub name: String,
    pub kind: String,
    pub place: String,
    pub folder: bool,
    pub size: u64,
    pub made: i64,
    pub changed: i64,
    pub opened: i64,
    pub opens_with: String,
    pub read_only: bool,
    pub hidden: bool,
    /// It came from the internet and Windows holds it back.
    pub blocked: bool,
    pub link: Option<Shortcut>,
    pub url: Option<String>,
    /// Name and value; a heading has no value.
    pub details: Vec<(String, String)>,
    /// What a program says it is.
    pub about: String,
    pub on_disk: u64,
    pub archive: bool,
    pub indexed: bool,
    /// Kept small by Windows; `None` where that is not possible.
    pub packed: Option<bool>,
    /// It is a whole drive.
    pub drive: Option<crate::drives::Drive>,
    /// The program, and how it is to run.
    pub compat: Option<(String, crate::compat::Compat)>,
    pub compat_for_all: bool,
    pub owner: String,
    pub rights: Vec<crate::compat::Right>,
}

fn open_link(path: &str, change: bool) -> Result<IShellLinkW> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.cast::<IPersistFile>()?.Load(&wide(path), if change { STGM_READWRITE } else { STGM_READ })?;
        Ok(l)
    }
}
pub fn keys_of(k: u16) -> String {
    let (key, with) = (k & 0xff, k >> 8);
    if key == 0 {
        return String::new();
    }
    let mut out: Vec<String> = [(2, "Ctrl"), (1, "Shift"), (4, "Alt")].iter().filter(|m| with & m.0 != 0).map(|m| m.1.into()).collect();
    out.push(match key as u8 {
        c @ (b'0'..=b'9' | b'A'..=b'Z') => (c as char).into(),
        f @ 0x70..=0x87 => format!("F{}", f - 0x6f),
        n => format!("{n:#x}"),
    });
    out.join(" + ")
}
const AS_ADMIN: u32 = SLDF_RUNAS_USER.0 as u32;
fn shortcut(path: &str) -> Result<Shortcut> {
    unsafe {
        let l = open_link(path, false)?;
        let text = |f: &dyn Fn(&mut [u16]) -> Result<()>| {
            let mut b = [0u16; 2048];
            f(&mut b).map(|_| crate::util::text(&b)).unwrap_or_default()
        };
        let target = text(&|b| l.GetPath(b, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32));
        Ok(Shortcut {
            fixed: target.is_empty(),
            target,
            args: text(&|b| l.GetArguments(b)),
            start_in: text(&|b| l.GetWorkingDirectory(b)),
            note: text(&|b| l.GetDescription(b)),
            window: l.GetShowCmd().map_or(1, |c| c.0),
            keys: l.GetHotkey().map(keys_of).unwrap_or_default(),
            key: l.GetHotkey().unwrap_or(0),
            admin: l.cast::<IShellLinkDataList>().and_then(|d| d.GetFlags()).is_ok_and(|f| f & AS_ADMIN != 0),
        })
    }
}
/// The folder a shortcut leads to.
pub fn shortcut_to(path: &str) -> Option<String> {
    typed(&shortcut(path).ok()?.target)
}
pub fn leads_to(path: &str) -> Option<String> {
    let l = Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")).then(|| shortcut(path).ok()).flatten()?;
    typed(&l.target).filter(|t| Path::new(t).is_dir())
}
const URL: PCWSTR = w!("InternetShortcut");
fn address(path: &str) -> String {
    let mut b = [0u16; 4096];
    unsafe { windows::Win32::System::WindowsProgramming::GetPrivateProfileStringW(URL, w!("URL"), None, Some(&mut b), &wide(path)) };
    crate::util::text(&b)
}
fn mark(path: &str) -> HSTRING {
    wide(&format!("{path}:Zone.Identifier"))
}
fn program_for(path: &str) -> String {
    let Some(end) = Path::new(path).extension() else { return String::new() };
    let (mut b, mut n) = ([0u16; 512], 512u32);
    let ok = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, &wide(&format!(".{}", end.to_string_lossy())), None, Some(PWSTR(b.as_mut_ptr())), &mut n) };
    if ok.is_ok() { crate::util::text(&b) } else { String::new() }
}
fn details(path: &str) -> Result<Vec<(String, String)>> {
    unsafe {
        let i: IShellItem2 = item(path)?.cast()?;
        let all: IPropertyDescriptionList = i.GetPropertyDescriptionList(&property(w!("System.PropList.FullDetails"))?)?;
        let (mut out, mut heading) = (vec![], None);
        for n in 0..all.GetCount()? {
            let Ok(d) = all.GetAt::<IPropertyDescription>(n) else { continue };
            let mut key = PROPERTYKEY::default();
            if d.GetPropertyKey(&mut key).is_err() {
                continue;
            }
            let label = d.GetDisplayName().map(take).unwrap_or_default();
            if d.GetCanonicalName().map(take).is_ok_and(|n| n.starts_with("System.PropGroup.")) {
                heading = Some(label);
                continue;
            }
            let Ok(v) = i.GetProperty(&key) else { continue };
            if v.is_empty() {
                continue;
            }
            let Ok(text) = PSFormatForDisplayAlloc(&key, &v, PDFF_DEFAULT).map(take) else { continue };
            // Marks for the direction of writing, which are not to be seen.
            let text: String = text.chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}')).collect();
            if text.trim().is_empty() || label.is_empty() {
                continue;
            }
            if let Some(h) = heading.take() {
                out.push((h, String::new()));
            }
            out.push((label, text));
        }
        Ok(out)
    }
}
/// How much a file takes of its disk, in whole pieces of that disk.
fn on_disk(path: &str, m: &std::fs::Metadata) -> u64 {
    unsafe {
        let mut high = 0;
        let low = GetCompressedFileSizeW(&wide(path), Some(&mut high));
        let n = if low == u32::MAX { m.len() } else { (high as u64) << 32 | low as u64 };
        let (mut a, mut b) = (0, 0);
        let mut root = [0u16; 512];
        if GetVolumePathNameW(&wide(path), &mut root).is_ok() && GetDiskFreeSpaceW(PCWSTR(root.as_ptr()), Some(&mut a), Some(&mut b), None, None).is_ok() {
            return n.next_multiple_of((a as u64 * b as u64).max(1));
        }
        n
    }
}
/// Whether this disk can keep files small.
fn packs(path: &str) -> bool {
    let (mut root, mut can) = ([0u16; 512], 0u32);
    unsafe { GetVolumePathNameW(&wide(path), &mut root).is_ok() && GetVolumeInformationW(PCWSTR(root.as_ptr()), None, None, None, Some(&mut can), None).is_ok() && can & 0x10 != 0 }
}
fn pack(path: &str, on: bool) -> Result<()> {
    use std::os::windows::io::AsRawHandle;
    let io = |e: std::io::Error| Error::from(HRESULT::from_win32(e.raw_os_error().unwrap_or(5) as u32));
    let f = std::fs::OpenOptions::new().read(true).write(true).open(path).map_err(io)?;
    let (how, mut n) = (on as u16, 0);
    unsafe { windows::Win32::System::IO::DeviceIoControl(HANDLE(f.as_raw_handle()), windows::Win32::System::Ioctl::FSCTL_SET_COMPRESSION, Some(&how as *const _ as _), 2, None, 0, Some(&mut n), None) }
}
/// Everything about these but how large folders are, which takes time.
pub fn props(paths: &[String]) -> Option<Props> {
    let first = paths.first()?;
    let metas: Vec<_> = paths.iter().filter_map(|p| std::fs::metadata(p).ok()).collect();
    let m = metas.first()?;
    let folder = m.is_dir();
    let end = Path::new(first).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (kind, alone) = (one(first)?.kind, paths.len() == 1);
    if let Some(d) = crate::drives::drive(first).filter(|_| alone) {
        let mut b = [0u16; 64];
        unsafe {
            let _ = GetVolumeInformationW(&wide(first), Some(&mut b), None, None, None, None);
        }
        let (owner, rights) = crate::compat::rights(first);
        return Some(Props { name: crate::util::text(&b), kind: d.kind.clone(), folder: true, indexed: true, drive: Some(d), owner, rights, paths: paths.to_vec(), ..Default::default() });
    }
    let all = |bit: u32| metas.iter().all(|m| m.file_attributes() & bit != 0);
    let link = (alone && end == "lnk").then(|| shortcut(first).ok()).flatten();
    // The settings of a shortcut are those of its program.
    let program = Some(link.as_ref().map_or(first.clone(), |l| typed(&l.target).unwrap_or_default())).filter(|p| alone && !folder && crate::compat::fits(p));
    let (owner, rights) = if alone { crate::compat::rights(first) } else { Default::default() };
    Some(Props {
        about: if alone && matches!(end.as_str(), "exe" | "dll" | "scr") { crate::wins::describe(first) } else { String::new() },
        on_disk: paths.iter().zip(&metas).filter(|(_, m)| !m.is_dir()).map(|(p, m)| on_disk(p, m)).sum(),
        archive: all(FILE_ATTRIBUTE_ARCHIVE.0),
        indexed: !all(FILE_ATTRIBUTE_NOT_CONTENT_INDEXED.0),
        packed: (!folder && packs(first)).then(|| all(FILE_ATTRIBUTE_COMPRESSED.0)),
        drive: None,
        compat_for_all: program.as_ref().is_some_and(|p| crate::compat::for_all(p)),
        compat: program.map(|p| (p.clone(), crate::compat::read(&p))),
        owner,
        rights,
        name: if alone { Path::new(first).file_name().map_or(first.clone(), |n| n.to_string_lossy().into_owned()) } else { String::new() },
        kind: if paths.iter().all(|p| one(p).is_some_and(|i| i.kind == kind)) { kind } else { String::new() },
        place: parent(first).unwrap_or_default(),
        folder,
        size: metas.iter().filter(|m| !m.is_dir()).map(|m| m.len()).sum(),
        made: seconds(m.creation_time()),
        changed: seconds(m.last_write_time()),
        opened: seconds(m.last_access_time()),
        opens_with: if alone && !folder && !matches!(end.as_str(), "lnk" | "url" | "exe") { program_for(first) } else { String::new() },
        read_only: !folder && all(FILE_ATTRIBUTE_READONLY.0),
        hidden: all(FILE_ATTRIBUTE_HIDDEN.0),
        blocked: alone && !folder && unsafe { GetFileAttributesW(&mark(first)) } != INVALID_FILE_ATTRIBUTES && std::fs::read_to_string(format!("{first}:Zone.Identifier")).is_ok_and(|t| t.contains("ZoneId=3") || t.contains("ZoneId=4")),
        link,
        url: (alone && end == "url").then(|| address(first)),
        details: if alone { details(first).unwrap_or_default() } else { vec![] },
        paths: paths.to_vec(),
    })
}
/// How much is in a folder. `None` inside for one that does not open or only leads elsewhere, `None` when it is to stop.
fn heavy(path: &str, go: &impl Fn() -> bool) -> Option<Option<u64>> {
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) || std::fs::read_dir(path).is_err() {
        return Some(None);
    }
    let (mut n, mut line) = (0, vec![std::path::PathBuf::from(path)]);
    while let Some(d) = line.pop() {
        if !go() {
            return None;
        }
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(m) = f.metadata() else { continue };
            // What is only in the cloud stays there, and links are not followed.
            if !m.is_dir() {
                n += m.len();
            } else if m.file_attributes() & FILE_ATTRIBUTE_RECALL_ON_OPEN.0 == 0 {
                line.push(f.path());
            }
        }
    }
    Some(Some(n))
}
/// How much is in each of these folders, told one by one as it is known; nothing more at the end.
pub fn weigh_each(paths: &[String], go: impl Fn() -> bool + Sync, tell: impl Fn(Option<(String, Option<u64>)>) + Sync) {
    use windows::Win32::System::Threading::*;
    let next = std::sync::atomic::AtomicUsize::new(0);
    // A large one must not keep the others waiting.
    std::thread::scope(|s| {
        for _ in 0..paths.len().min(4) {
            s.spawn(|| {
                unsafe {
                    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
                }
                while let Some(p) = paths.get(next.fetch_add(1, SeqCst)) {
                    let Some(n) = heavy(p, &go) else { return };
                    tell(Some((p.clone(), n)));
                }
            });
        }
    });
    if go() {
        tell(None);
    }
}
/// Bytes, files and folders in all of these together. `tell` gets how far it has got.
pub fn weigh(paths: &[String], go: &dyn Fn() -> bool, tell: &dyn Fn((u64, u64, u64), bool)) {
    let mut n = (0u64, 0u64, 0u64);
    let mut line: Vec<std::path::PathBuf> = vec![];
    for p in paths {
        match std::fs::metadata(p) {
            Ok(m) if m.is_dir() => line.push(p.into()),
            Ok(m) => (n.0, n.1) = (n.0 + m.len(), n.1 + 1),
            Err(_) => {}
        }
    }
    let mut told = std::time::Instant::now();
    while let Some(d) = line.pop() {
        if !go() {
            return;
        }
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(m) = f.metadata() else { continue };
            if m.is_dir() {
                n.2 += 1;
                if m.file_attributes() & FILE_ATTRIBUTE_RECALL_ON_OPEN.0 == 0 {
                    line.push(f.path());
                }
            } else {
                (n.0, n.1) = (n.0 + m.len(), n.1 + 1);
            }
        }
        if told.elapsed().as_millis() > 150 {
            told = std::time::Instant::now();
            tell(n, false);
        }
    }
    tell(n, true);
}

fn with_bit(path: &str, bit: FILE_FLAGS_AND_ATTRIBUTES, on: bool) -> Result<()> {
    unsafe {
        let now = GetFileAttributesW(&wide(path));
        if now == INVALID_FILE_ATTRIBUTES {
            return Err(Error::from_thread());
        }
        let new = if on { now | bit.0 } else { now & !bit.0 };
        if new == now { Ok(()) } else { SetFileAttributesW(&wide(path), FILE_FLAGS_AND_ATTRIBUTES(new)) }
    }
}
/// Write down what is different now. The name comes last, because everything else goes by the path.
pub fn change(old: &Props, new: &Props, owner: isize) -> Result<Vec<String>> {
    for p in &old.paths {
        // Something that may not be written to cannot be changed in other ways either.
        if old.read_only && !new.read_only {
            with_bit(p, FILE_ATTRIBUTE_READONLY, false)?;
        }
        if old.hidden != new.hidden {
            with_bit(p, FILE_ATTRIBUTE_HIDDEN, new.hidden)?;
        }
        if old.archive != new.archive {
            with_bit(p, FILE_ATTRIBUTE_ARCHIVE, new.archive)?;
        }
        if old.indexed != new.indexed {
            with_bit(p, FILE_ATTRIBUTE_NOT_CONTENT_INDEXED, !new.indexed)?;
        }
        if let Some(on) = new.packed.filter(|_| old.packed != new.packed) {
            pack(p, on)?;
        }
    }
    let Some(path) = old.paths.first() else { return Ok(vec![]) };
    if let Some((p, c)) = new.compat.as_ref().filter(|_| old.compat != new.compat) {
        crate::compat::write(p, c)?;
    }
    if old.drive.is_some() {
        if old.name != new.name {
            unsafe {
                SetVolumeLabelW(&wide(path), &wide(new.name.trim()))?;
                SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(wide(path).as_ptr() as _), None);
            }
        }
        return Ok(old.paths.clone());
    }
    unsafe {
        if let (Some(a), Some(b)) = (&old.link, &new.link) {
            if a != b {
                let l = open_link(path, true)?;
                if a.target != b.target && !b.fixed {
                    l.SetPath(&wide(b.target.trim().trim_matches('"')))?;
                }
                if a.args != b.args {
                    l.SetArguments(&wide(&b.args))?;
                }
                if a.start_in != b.start_in {
                    l.SetWorkingDirectory(&wide(b.start_in.trim().trim_matches('"')))?;
                }
                if a.note != b.note {
                    l.SetDescription(&wide(&b.note))?;
                }
                if a.window != b.window {
                    l.SetShowCmd(SHOW_WINDOW_CMD(b.window))?;
                }
                if a.key != b.key {
                    l.SetHotkey(b.key)?;
                }
                if a.admin != b.admin {
                    let d: IShellLinkDataList = l.cast()?;
                    let f = d.GetFlags()?;
                    d.SetFlags(if b.admin { f | AS_ADMIN } else { f & !AS_ADMIN })?;
                }
                l.cast::<IPersistFile>()?.Save(&wide(path), true)?;
            }
        }
        if let (Some(a), Some(b)) = (&old.url, &new.url) {
            if a != b {
                windows::Win32::System::WindowsProgramming::WritePrivateProfileStringW(URL, w!("URL"), &wide(b.trim()), &wide(path))?;
            }
        }
        if old.blocked && !new.blocked {
            DeleteFileW(&mark(path))?;
        }
    }
    if new.read_only && !old.read_only {
        old.paths.iter().try_for_each(|p| with_bit(p, FILE_ATTRIBUTE_READONLY, true))?;
    }
    let mut paths = old.paths.clone();
    let name = new.name.trim();
    if old.name != new.name && !name.is_empty() && paths.len() == 1 {
        work(Job::Rename(path.clone(), name.into()), owner)?;
        let to = Path::new(path).with_file_name(name);
        if to.exists() {
            paths[0] = to.to_string_lossy().into_owned();
        }
    }
    unsafe { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(wide(&paths[0]).as_ptr() as _), None) };
    Ok(paths)
}
/// Let another picture be chosen for a shortcut, in the window Windows has for that.
pub fn change_icon(path: &str, owner: isize) -> Result<bool> {
    unsafe {
        let web = path.to_lowercase().ends_with(".url");
        let (mut b, mut n) = ([0u16; 1024], 0i32);
        let link = if web { None } else { Some(open_link(path, true)?) };
        match &link {
            Some(l) => l.GetIconLocation(&mut b, &mut n)?,
            None => {
                windows::Win32::System::WindowsProgramming::GetPrivateProfileStringW(URL, w!("IconFile"), None, Some(&mut b), &wide(path));
                n = windows::Win32::System::WindowsProgramming::GetPrivateProfileIntW(URL, w!("IconIndex"), 0, &wide(path)) as i32;
            }
        }
        if b[0] == 0 {
            let from = link.as_ref().map(|_| shortcut(path).map(|s| s.target).unwrap_or_default()).filter(|t| !t.is_empty()).unwrap_or(r"%SystemRoot%\System32\imageres.dll".into());
            for (to, c) in b.iter_mut().zip(from.encode_utf16().take(1000)) {
                *to = c;
            }
        }
        if PickIconDlg(Some(crate::util::hwnd(owner)), &mut b, Some(&mut n)) == 0 {
            return Ok(false);
        }
        let file = wide(&crate::util::text(&b));
        match &link {
            Some(l) => {
                l.SetIconLocation(&file, n)?;
                l.cast::<IPersistFile>()?.Save(&wide(path), true)?;
            }
            None => {
                use windows::Win32::System::WindowsProgramming::WritePrivateProfileStringW as put;
                put(URL, w!("IconFile"), &file, &wide(path))?;
                put(URL, w!("IconIndex"), &wide(&n.to_string()), &wide(path))?;
            }
        }
        SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(wide(path).as_ptr() as _), None);
        Ok(true)
    }
}
/// Let the user choose what opens files like this.
pub fn choose_program(path: &str, owner: isize) {
    let (file, none) = (wide(path), HSTRING::new());
    let i = OPENASINFO { pcszFile: PCWSTR(file.as_ptr()), pcszClass: PCWSTR(none.as_ptr()), oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_REGISTER_EXT };
    unsafe {
        let _ = SHOpenWithDialog(Some(crate::util::hwnd(owner)), &i);
    }
}
/// The window of Windows, with rights, signatures and what other programs add.
pub fn windows_props(path: &str, page: &str) -> bool {
    if path.starts_with("::") {
        return item(path).and_then(|i| unsafe { verb(&i, s!("properties"), w!("properties")) }).is_ok();
    }
    unsafe { SHObjectProperties(None, SHOP_FILEPATH, &wide(path), &wide(page)).as_bool() }
}
/// Open something that has no path, like a picture on a phone.
pub fn open_there(path: &str) -> bool {
    item(path).and_then(|i| unsafe { verb(&i, s!("open"), w!("open")) }).is_ok()
}
/// Files that Windows' own window is told about must stay while it is open.
pub fn has_windows(but: &[isize]) -> bool {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let (but, any) = &mut *(l.0 as *mut (Vec<isize>, bool));
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            *any |= pid == std::process::id() && IsWindowVisible(h).as_bool() && !but.contains(&(h.0 as isize));
        }
        true.into()
    }
    let mut all = (but.to_vec(), false);
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
    }
    all.1
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_there_already_is_sorted_out() {
        let d = std::env::temp_dir().join(format!("styled-carry-{}", std::process::id()));
        let at = |n: &str| d.join(n).to_string_lossy().into_owned();
        let write = |n: &str, t: &str| {
            std::fs::create_dir_all(d.join(n).parent().unwrap()).unwrap();
            std::fs::write(d.join(n), t).unwrap();
        };
        let read = |n: &str| std::fs::read_to_string(d.join(n)).unwrap_or("-".into());
        let made = |t: &str| {
            for (f, s) in [("a\\one.txt", "new"), ("a\\two.txt", "new"), ("a\\in\\three.txt", "new"), ("four.txt", "new"), ("five.txt", "new")] {
                write(&format!("{t}\\from\\{f}"), s);
            }
            write(&format!("{t}\\to\\a\\one.txt"), "old");
            write(&format!("{t}\\to\\four.txt"), "old");
            (vec![at(&format!("{t}\\from\\a")), at(&format!("{t}\\from\\four.txt")), at(&format!("{t}\\from\\five.txt"))], at(&format!("{t}\\to")))
        };
        let run = |t: &str, cut: bool, a: Answer| unsafe {
            let (paths, to) = made(t);
            let mut all = Load::default();
            look_ahead(&paths, &to, &mut all);
            assert_eq!((all.free.len(), all.clash.len(), all.merged.len()), (3, 2, 1), "{all:?}");
            let q = question(&all, &paths, &to);
            assert_eq!((q.files, q.folders, q.new_is.0, q.old_is.0), (2, 1, 3, 3));
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).unwrap();
            sorted_out(&op, FOF_NOCONFIRMMKDIR | FOF_SILENT | FOF_NOERRORUI, &paths, &to, cut, all, Some(a), &Work::new(Kind::Copy)).unwrap()
        };
        unsafe {
            let _ = OleInitialize(None);
        }
        assert!(run("r", false, Answer::Replace));
        assert_eq!([read("r\\to\\a\\one.txt"), read("r\\to\\a\\two.txt"), read("r\\to\\a\\in\\three.txt"), read("r\\to\\four.txt"), read("r\\to\\five.txt")], ["new"; 5]);
        assert_eq!(read("r\\from\\a\\one.txt"), "new");
        assert!(run("s", true, Answer::Skip));
        assert_eq!([read("s\\to\\a\\one.txt"), read("s\\to\\four.txt")], ["old"; 2]);
        assert_eq!([read("s\\to\\a\\two.txt"), read("s\\to\\five.txt"), read("s\\from\\a\\one.txt"), read("s\\from\\four.txt")], ["new"; 4]);
        assert_eq!([read("s\\from\\a\\two.txt"), read("s\\from\\five.txt")], ["-"; 2]);
        assert!(run("m", true, Answer::Replace));
        assert!(!d.join("m\\from\\a").exists());
        assert!(run("b", false, Answer::Both));
        assert_eq!(read("b\\to\\four.txt"), "old");
        assert_eq!((std::fs::read_dir(d.join("b\\to")).unwrap().count(), std::fs::read_dir(d.join("b\\to\\a")).unwrap().count()), (4, 4));
        assert!(!run("x", true, Answer::Stop));
        assert_eq!((read("x\\to\\four.txt"), read("x\\from\\five.txt")), ("old".into(), "new".into()));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn folders_are_weighed() {
        let d = std::env::temp_dir().join(format!("styled-weigh-{}", std::process::id()));
        std::fs::create_dir_all(d.join(r"a\b")).unwrap();
        std::fs::create_dir_all(d.join("empty")).unwrap();
        std::fs::write(d.join(r"a\one"), [0; 300]).unwrap();
        std::fs::write(d.join(r"a\b\two"), [0; 45]).unwrap();
        let at = |n: &str| d.join(n).to_string_lossy().into_owned();
        let (got, ends) = (std::sync::Mutex::new(HashMap::new()), AtomicU32::new(0));
        weigh_each(&[at("a"), at("empty"), at("nothing")], || true, |s| match s {
            Some((p, n)) => {
                got.lock().unwrap().insert(p, n);
            }
            None => {
                ends.fetch_add(1, SeqCst);
            }
        });
        weigh_each(&[at("a")], || false, |_| panic!("it was to stop"));
        std::fs::remove_dir_all(&d).unwrap();
        let got = got.into_inner().unwrap();
        assert_eq!((got[&at("a")], got[&at("empty")], got[&at("nothing")], ends.load(SeqCst)), (Some(345), Some(0), None, 1));
    }

    #[test]
    fn the_notes_of_the_bin_are_read() {
        let mut b = vec![];
        for n in [2u64, 77, 116_444_736_000_000_000] {
            b.extend(n.to_le_bytes());
        }
        let path: Vec<u16> = "C:\\ż.txt\0".encode_utf16().collect();
        b.extend((path.len() as u32).to_le_bytes());
        b.extend(path.iter().flat_map(|c| c.to_le_bytes()));
        assert_eq!(read_note(&b), Some((77, 0, "C:\\ż.txt".into())));
        assert_eq!(read_note(&b[..20]), None);
        assert_eq!(read_note(&[9; 40]), None);
    }
    #[test]
    fn what_is_thrown_away_comes_back() {
        // A thread of its own, because this needs COM.
        std::thread::spawn(|| {
            let _ = unsafe { OleInitialize(None) };
            let dir = std::env::temp_dir().join(format!("styled-bin-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join(format!("styled bin {}.txt", std::process::id()));
            let path = file.to_string_lossy().into_owned();
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            let find = || bin().into_iter().find(|i| i.name == name);
            std::fs::write(&file, "x").unwrap();
            work(Job::Delete(vec![path.clone()], false), 0).unwrap();
            let i = find().expect("it is in the bin");
            assert!(!file.exists() && i.size == 1 && i.when > 0);
            work(Job::Restore(vec![i.path]), 0).unwrap();
            assert!(file.exists() && find().is_none());
            // And for good.
            work(Job::Delete(vec![path], false), 0).unwrap();
            let i = find().unwrap();
            let count = || unsafe {
                let mut n = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
                SHQueryRecycleBinW(&wide(&i.path[..3]), &mut n).map(|_| n.i64NumItems).unwrap()
            };
            let was = count();
            work(Job::Delete(vec![i.path.clone()], true), 0).unwrap();
            // Windows does not have it any more either.
            assert!(find().is_none() && count() < was && !Path::new(&i.path).exists());
            let _ = std::fs::remove_dir_all(&dir);
        })
        .join()
        .unwrap();
    }
    /// Alone in a process, with a clipboard of its own: that of the user stays as it is.
    #[test]
    #[ignore]
    fn files_go_through_the_clipboard() {
        use windows::Win32::System::StationsAndDesktops::*;
        std::thread::spawn(|| unsafe {
            let s = CreateWindowStationW(None, 0, 0x37f, None).unwrap();
            SetProcessWindowStation(s).unwrap();
            let d = CreateDesktopW(w!("clip"), None, None, Default::default(), 0x1ff, None).unwrap();
            SetThreadDesktop(d).unwrap();
            OleInitialize(None).unwrap();
            let dir = std::env::temp_dir().join(format!("styled-clip-{}", std::process::id()));
            let (a, b) = (dir.join("a"), dir.join("b"));
            std::fs::create_dir_all(&a).unwrap();
            std::fs::create_dir_all(&b).unwrap();
            std::fs::write(a.join("one.txt"), "1").unwrap();
            let text = |p: &Path| p.to_string_lossy().into_owned();
            assert!(!can_paste());
            clip(&[text(&a.join("one.txt"))], false).unwrap();
            assert!(can_paste());
            work(Job::Paste(text(&b)), 0).unwrap();
            assert!(a.join("one.txt").exists() && b.join("one.txt").exists());
            // Beside itself it gets another name.
            work(Job::Paste(text(&a)), 0).unwrap();
            assert_eq!(std::fs::read_dir(&a).unwrap().count(), 2);
            std::fs::remove_file(b.join("one.txt")).unwrap();
            clip(&[text(&a.join("one.txt"))], true).unwrap();
            work(Job::Paste(text(&b)), 0).unwrap();
            assert!(!a.join("one.txt").exists() && b.join("one.txt").exists());
            let _ = std::fs::remove_dir_all(&dir);
        })
        .join()
        .unwrap();
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("styled-folder-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn ole<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
        std::thread::spawn(move || {
            unsafe { OleInitialize(None).unwrap() };
            f()
        })
        .join()
        .unwrap()
    }

    #[test]
    fn folders_come_first_and_numbers_count() {
        let i = |name: &str, folder, size| Item { name: name.into(), folder, size, ..Default::default() };
        let mut v = vec![i("b10", false, 1), i("b9", false, 5), i("z", true, 0), i("a", true, 0)];
        let names = |v: &[Item]| v.iter().map(|i| i.name.clone()).collect::<Vec<_>>().join(" ");
        arrange(&mut v, Sort::Name, false);
        assert_eq!(names(&v), "a z b9 b10");
        arrange(&mut v, Sort::Name, true);
        assert_eq!(names(&v), "z a b10 b9");
        arrange(&mut v, Sort::Size, true);
        assert_eq!(names(&v), "a z b9 b10");
    }
    #[test]
    fn ways_and_names() {
        assert_eq!(parent(r"C:\a\b"), Some(r"C:\a".into()));
        assert_eq!(parent(r"C:\"), None);
        assert_eq!(parent(BIN), None);
        assert!(same(r"C:\A\", r"c:\a"));
        assert_eq!(shown("a.txt", false, false), "a.txt");
        assert_eq!(shown("a.txt", false, true), "a");
        assert_eq!(shown("Game.lnk", false, false), "Game");
        assert_eq!(shown("my.folder", true, true), "my.folder");
        assert_eq!(keys_of(0x0641), "Ctrl + Alt + A");
        assert_eq!(typed("C:"), Some("C:\\".into()));
        assert_eq!(typed(r"C:\no such thing at all"), None);
        assert!(typed(r#""%SystemRoot%""#).is_some());
    }
    #[test]
    fn files_are_made_named_copied_moved_and_found() {
        ole(|| {
            let d = folder("work");
            let p = |n: &str| d.join(n).to_string_lossy().into_owned();
            let here = d.to_string_lossy().into_owned();
            work(Job::New(here.clone(), "In".into()), 0).unwrap();
            assert!(Path::new(&p("In")).is_dir());
            std::fs::write(p("one.txt"), "1").unwrap();
            work(Job::Copy(vec![p("one.txt")], here.clone()), 0).unwrap();
            assert_eq!(list(&here).unwrap().len(), 3, "beside itself a copy has another name");
            work(Job::Move(vec![p("one.txt")], p("In")), 0).unwrap();
            assert!(!Path::new(&p("one.txt")).exists() && d.join("In").join("one.txt").exists());
            let inner = d.join("In").join("one.txt").to_string_lossy().into_owned();
            work(Job::Rename(inner, "two.txt".into()), 0).unwrap();
            let found = std::cell::RefCell::new(vec![]);
            let find = |roots: &[String], q: &str| {
                search(roots, q, &|| true, &|h| {
                    if let Hunt::Found(v, _) = h {
                        *found.borrow_mut() = v;
                    }
                })
            };
            find(std::slice::from_ref(&here), "TWO");
            assert_eq!(found.borrow().len(), 1);
            assert_eq!(found.borrow()[0].name.trim_end_matches(".txt"), "two");
            // Hidden ones are found as well, and every folder that fits.
            with_bit(&p("In"), FILE_ATTRIBUTE_HIDDEN, true).unwrap();
            find(std::slice::from_ref(&here), "in");
            assert!(found.borrow().iter().any(|i| i.hidden && i.folder), "{:?}", found.borrow());
            find(std::slice::from_ref(&here), "nothing like it");
            assert!(found.borrow().is_empty());
            SECRET.store(1, SeqCst);
            let few = list(&here).unwrap().len();
            SECRET.store(2, SeqCst);
            assert_eq!(list(&here).unwrap().len(), few + 1);
            SECRET.store(0, SeqCst);
            let weight = std::cell::Cell::new((0, 0, 0));
            weigh(&[here], &|| true, &|n, _| weight.set(n));
            assert_eq!(weight.get(), (2, 2, 1));
            std::fs::remove_dir_all(&d).unwrap();
        });
    }
    #[test]
    fn a_shortcut_gets_keys_and_an_administrator() {
        ole(|| unsafe {
            let d = folder("link");
            let p = d.join("a.lnk").to_string_lossy().into_owned();
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            l.SetPath(&wide(r"C:\Windows\notepad.exe")).unwrap();
            l.cast::<IPersistFile>().unwrap().Save(&wide(&p), true).unwrap();
            let old = props(std::slice::from_ref(&p)).unwrap();
            let link = old.link.clone().unwrap();
            assert!(!link.admin && link.key == 0 && old.compat.as_ref().is_some_and(|c| c.0.to_lowercase().ends_with("notepad.exe")));
            let new = Props { link: Some(Shortcut { admin: true, key: 0x0642, ..link }), archive: !old.archive, indexed: !old.indexed, ..old.clone() };
            change(&old, &new, 0).unwrap();
            let back = props(&[p]).unwrap();
            let l = back.link.unwrap();
            assert_eq!((l.admin, l.keys.as_str(), back.indexed), (true, "Ctrl + Alt + B", new.indexed));
            std::fs::remove_dir_all(&d).unwrap();
        });
    }
    #[test]
    fn a_file_is_kept_small() {
        ole(|| {
            let d = folder("pack");
            let p = d.join("long.txt").to_string_lossy().into_owned();
            std::fs::write(&p, "a".repeat(400_000)).unwrap();
            let old = props(std::slice::from_ref(&p)).unwrap();
            assert!(old.on_disk >= old.size);
            if old.packed == Some(false) {
                change(&old, &Props { packed: Some(true), ..old.clone() }, 0).unwrap();
                let new = props(&[p]).unwrap();
                assert!(new.packed == Some(true) && new.on_disk < old.on_disk && new.size == old.size);
            }
            std::fs::remove_dir_all(&d).unwrap();
        });
    }
    #[test]
    fn a_drive_has_properties_too() {
        ole(|| {
            let p = props(&[r"C:\".into()]).unwrap();
            assert!(p.drive.is_some_and(|d| d.total > 0) && p.compat.is_none() && !p.kind.is_empty());
        });
    }
    #[test]
    fn a_web_link_is_read_and_changed() {
        ole(|| {
            let d = folder("props");
            let p = d.join("Game.url").to_string_lossy().into_owned();
            std::fs::write(&p, "[InternetShortcut]\r\nURL=steam://rungameid/1\r\n").unwrap();
            let old = props(&[p.clone()]).unwrap();
            assert_eq!(old.url.as_deref(), Some("steam://rungameid/1"));
            assert!(!old.read_only && !old.blocked && old.link.is_none());
            let new = Props { url: Some("steam://rungameid/2".into()), name: "Other.url".into(), read_only: true, ..old.clone() };
            let now = change(&old, &new, 0).unwrap();
            let back = props(&now).unwrap();
            assert_eq!((back.url.as_deref(), back.name.as_str(), back.read_only), (Some("steam://rungameid/2"), "Other.url", true));
            change(&back, &Props { read_only: false, ..back.clone() }, 0).unwrap();
            std::fs::remove_dir_all(&d).unwrap();
        });
    }
}
