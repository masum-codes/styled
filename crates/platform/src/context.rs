//! The menu Windows has for files, folders and the desktop: all of it, with what other programs add.
//!
//! Other programs add to it with code of theirs that runs where the menu is made. So it is made in a small process of
//! its own, `serve`, that may break without anybody noticing: the next question starts another one.
use crate::image::Pixels;
use crate::Post;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{SFGAO_DROPTARGET, SFGAO_FLAGS, SFGAO_FOLDER, SFGAO_STREAM};
use windows::Win32::System::Variant::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The option that makes this program the one that asks Windows.
pub const SERVE: &str = "--menus";

/// Where the right button was used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Click {
    pub x: i32,
    pub y: i32,
    /// The window the desktop or the folder is in; 0 for a click on ourselves.
    pub root: isize,
    /// The view of files in it, or the tree of folders.
    pub view: isize,
    pub tree: bool,
    /// By the keyboard: it is about what is chosen, and the point is only a place for the menu.
    pub keys: bool,
    /// A frame was drawn around files. It is about these too, but the menu opens where the button was let go.
    #[serde(default)]
    pub framed: bool,
    /// With Shift there is more to choose from.
    pub shift: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u32,
    pub label: String,
    /// What Windows calls it, whatever the language: `copy`, `delete`.
    pub verb: String,
    pub off: bool,
    pub checked: bool,
    /// One of several, of which one is chosen.
    pub radio: bool,
    /// Only a line between others.
    pub line: bool,
    /// The number of the menu behind it.
    pub more: Option<u32>,
    pub pic: Option<Pic>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pic {
    pub w: u32,
    pub h: u32,
    pub bgra: String,
}
impl Pic {
    fn new(p: &Pixels) -> Pic {
        Pic { w: p.w, h: p.h, bgra: p.bgra.iter().map(|b| format!("{b:02x}")).collect() }
    }
    pub fn pixels(&self) -> Option<Pixels> {
        let b: Vec<u8> = self.bgra.as_bytes().chunks(2).map_while(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
        (b.len() == (self.w * self.h * 4) as usize && !b.is_empty()).then_some(Pixels { w: self.w, h: self.h, bgra: b })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
enum Ask {
    Menu(u32, Click),
    /// For these files, or for the empty place in this folder; what is shown there belongs to who asks.
    Paths(u32, Click, String, Vec<String>),
    Run(u32, u32),
}
/// Part of the menu with this number; `None` if there is no menu.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Answer {
    pub menu: u32,
    /// 0 is the menu itself, others are behind its entries.
    pub part: u32,
    pub entries: Option<Vec<Entry>>,
    /// Only Windows has a menu for what is there, like the headings of columns.
    pub leave: bool,
    /// Where the menu belongs, if it was asked for by the keyboard.
    pub at: Option<(i32, i32)>,
}

struct Helper {
    child: std::process::Child,
    to: std::process::ChildStdin,
}
static HELPER: Mutex<Option<Helper>> = Mutex::new(None);

fn start(post: &Post<Answer>) -> Option<Helper> {
    use std::os::windows::process::CommandExt;
    let mut child = std::process::Command::new(std::env::current_exe().ok()?)
        .arg(SERVE)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .ok()?;
    let (to, from) = (child.stdin.take()?, child.stdout.take()?);
    let post = post.clone();
    crate::util::thread("menus", move || {
        for l in BufReader::new(from).lines().map_while(|l| l.ok()) {
            if let Ok(a) = serde_json::from_str::<Answer>(&l) {
                post(a);
            }
        }
    });
    Some(Helper { child, to })
}
/// Have the helper ready, because it takes a moment to start.
pub fn ready(post: &Post<Answer>) -> bool {
    let mut h = HELPER.lock().unwrap_or_else(|e| e.into_inner());
    if h.as_mut().is_none_or(|h| h.child.try_wait().map_or(true, |s| s.is_some())) {
        *h = start(post);
    }
    h.is_some()
}
/// End it. Whatever windows it has open close as well.
pub fn stop() {
    if let Some(mut h) = HELPER.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = h.child.kill();
        let _ = h.child.wait();
    }
}
fn say(a: &Ask) -> bool {
    let mut h = HELPER.lock().unwrap_or_else(|e| e.into_inner());
    let Some(h) = h.as_mut() else { return false };
    // Its windows may come to the front.
    unsafe {
        let _ = AllowSetForegroundWindow(h.child.id());
    }
    serde_json::to_string(a).is_ok_and(|s| writeln!(h.to, "{s}").and_then(|_| h.to.flush()).is_ok())
}
/// Ask for the menu there. Answers come through `post`: the menu, then what is behind its entries.
pub fn ask(post: &Post<Answer>, menu: u32, c: Click) -> bool {
    ready(post) && say(&Ask::Menu(menu, c))
}
/// The same for files that we show ourselves, or for the place between them if there are none.
pub fn ask_paths(post: &Post<Answer>, menu: u32, c: Click, folder: &str, paths: &[String]) -> bool {
    ready(post) && say(&Ask::Paths(menu, c, folder.into(), paths.to_vec()))
}
/// Is something begun with this that goes on by itself, like the copying of files?
fn starts(entry: u32) -> bool {
    entry < OURS || matches!(entry, PASTE | LINK)
}
/// Do what this entry says.
pub fn run(post: &Post<Answer>, menu: u32, entry: u32) -> bool {
    let ok = say(&Ask::Run(menu, entry));
    if starts(entry) {
        // What it has begun may take as long as it likes, windows and all; it ends by itself. The next
        // question goes to another.
        drop(HELPER.lock().unwrap_or_else(|e| e.into_inner()).take());
        ready(post);
    }
    ok
}

// What follows happens in the helper.

/// Numbers from here on are ours; Windows gives lower ones.
const OURS: u32 = 0x8000;
const FIRST: u32 = 1;
const VIEWS: u32 = OURS + 0x100;
const SORTS: u32 = OURS + 0x200;
const REFRESH: u32 = OURS + 1;
const RENAME: u32 = OURS + 2;
const AUTO: u32 = OURS + 3;
const GRID: u32 = OURS + 4;
const ICONS: u32 = OURS + 5;
const PASTE: u32 = OURS + 6;
const LINK: u32 = OURS + 7;
/// Those of the second menu start here.
const SECOND: u32 = 0x4000;
const PART_VIEW: u32 = OURS;
const PART_SORT: u32 = OURS + 1;
const PART_GROUP: u32 = OURS + 2;
const GROUPS: u32 = OURS + 0x300;
/// Of the views, those of a folder start here.
const MODE: u32 = VIEWS + 0x10;
const UP: u32 = SORTS + 8;
const DOWN: u32 = SORTS + 9;

fn key(guid: u128, pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(guid), pid }
}
fn sorts() -> [(&'static str, PROPERTYKEY); 4] {
    const STORAGE: u128 = 0xb725f130_47ef_101a_a5f1_02608c9eebac;
    [("Name", key(STORAGE, 10)), ("Size", key(STORAGE, 12)), ("Item type", key(STORAGE, 4)), ("Date modified", key(STORAGE, 14))]
}
/// Choose only this one and let its name be written.
const EDIT: u32 = (SVSI_EDIT.0 | SVSI_DESELECTOTHERS.0 | SVSI_ENSUREVISIBLE.0 | SVSI_FOCUSED.0) as u32;
/// Name and size of the pictures.
const LOOKS: [(&str, i32); 3] = [("Large icons", 96), ("Medium icons", 48), ("Small icons", 32)];

/// How a folder can show its files, with the size of the pictures.
const MODES: [(&str, FOLDERVIEWMODE, i32); 8] = [
    ("Extra large icons", FVM_ICON, 256),
    ("Large icons", FVM_ICON, 96),
    ("Medium icons", FVM_ICON, 48),
    ("Small icons", FVM_SMALLICON, 16),
    ("List", FVM_LIST, -1),
    ("Details", FVM_DETAILS, -1),
    ("Tiles", FVM_TILE, -1),
    ("Content", FVM_CONTENT, -1),
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Files and folders, on the desktop or anywhere else.
    Items,
    Desktop,
    /// An empty place in a folder.
    Folder,
    /// Asked for by names. Whoever did adds what belongs to a view.
    Named,
}

/// A menu that is being shown.
struct Made {
    number: u32,
    click: Click,
    kind: Kind,
    /// Not there if it was asked for by names.
    view: Option<IFolderView2>,
    /// The window of folders it is in, and the one folder it is about, which opens there.
    browser: Option<IShellBrowser>,
    folder: Option<IShellItem>,
    /// The files it was asked for by names.
    about: Vec<String>,
    /// Of the desktop, and of the folder behind it, where programs add themselves for all folders.
    menus: Vec<(IContextMenu, HMENU)>,
    /// Menus behind entries, and which of the two they belong to.
    parts: Vec<(usize, HMENU)>,
}
impl Drop for Made {
    fn drop(&mut self) {
        unsafe {
            for m in &self.menus {
                let _ = DestroyMenu(m.1);
            }
        }
    }
}

/// The view of files that is the desktop. It lives in another process.
fn view_of() -> Result<IFolderView2> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let (none, mut h) = (VARIANT::default(), 0);
        let d = all.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &none, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
        let b: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        b.QueryActiveShellView()?.cast()
    }
}

/// The part of File Explorer that this was in. Each of its tabs is one.
fn browser_of(c: &Click) -> Result<IShellBrowser> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        for i in 0..all.Count()? {
            let one = || -> Result<IShellBrowser> { all.Item(&VARIANT::from(i))?.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser) };
            let Ok(b) = one() else { continue };
            if b.GetWindow().is_ok_and(|h| IsChild(h, HWND(c.view as _)).as_bool()) && (c.tree || b.QueryActiveShellView().and_then(|v| v.GetWindow()).is_ok_and(|h| h.0 as isize == c.view)) {
                return Ok(b);
            }
        }
        Err(E_FAIL.into())
    }
}
/// The same thing, but made here, so that its menu runs here as well.
fn near(i: &IShellItem) -> Result<IShellItem> {
    unsafe {
        let p = SHGetIDListFromObject(i)?;
        let i = SHCreateItemFromIDList(p);
        CoTaskMemFree(Some(p as _));
        i
    }
}
/// Can one go into it? Archives are files as well, and other programs may be for those.
fn opens(i: &IShellItem) -> bool {
    let a = unsafe { i.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM) }.unwrap_or_default();
    a & (SFGAO_FOLDER | SFGAO_STREAM) == SFGAO_FOLDER
}
/// What the tree of folders has there.
fn branch(b: &IShellBrowser, c: &Click) -> Result<Option<IShellItem>> {
    unsafe {
        let t: INameSpaceTreeControl = b.cast::<IServiceProvider>()?.QueryService(&INameSpaceTreeControl::IID)?;
        let i = if c.keys {
            t.GetSelectedItems()?.GetItemAt(0)
        } else {
            let mut p = POINT { x: c.x, y: c.y };
            let _ = ScreenToClient(HWND(c.view as _), &mut p);
            t.HitTest(&p)
        };
        i.ok().map(|i| near(&i)).transpose()
    }
}

/// What is at this point of the screen. Our own windows lie over everything and let every click through, but UI Automation
/// may find them all the same. Then the window that would get the click is asked.
pub(crate) fn element(ui: &IUIAutomation, p: POINT) -> Result<IUIAutomationElement> {
    unsafe {
        let e = ui.ElementFromPoint(p)?;
        if !e.CurrentClassName().is_ok_and(|n| n.to_string().starts_with("Styled")) {
            return Ok(e);
        }
        let mut raw = std::ptr::null_mut();
        AccessibleObjectFromWindow(WindowFromPoint(p), OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut raw)?;
        let mut a = IAccessible::from_raw(raw);
        for _ in 0..12 {
            let v = a.accHitTest(p.x, p.y)?;
            let inner = &v.Anonymous.Anonymous;
            if inner.vt == VT_DISPATCH {
                let Some(next) = inner.Anonymous.pdispVal.as_ref().and_then(|d| d.cast::<IAccessible>().ok()) else { break };
                a = next;
            } else {
                let child = if inner.vt == VT_I4 { inner.Anonymous.lVal } else { 0 };
                return ui.ElementFromIAccessible(&a, child);
            }
        }
        ui.ElementFromIAccessible(&a, 0)
    }
}

enum Under {
    Item,
    Nothing,
    /// Something Windows has another menu for, like the headings of columns.
    Else,
}
/// What is there, chosen as a right click chooses it.
fn pick(c: &mut Click, view: &IFolderView2) -> Result<Under> {
    unsafe {
        // Something may have come in between, and nothing there must be touched.
        let p = POINT { x: c.x, y: c.y };
        if c.keys {
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL)?;
            // Nothing is done to a file that nobody sees.
            let hidden = view.GetCurrentFolderFlags().unwrap_or(0) & FWF_NOICONS.0 as u32 != 0;
            let some = !hidden && view.ItemCount(SVGIO_SELECTION).unwrap_or(0) > 0;
            if let (true, Ok(r)) = (some && !c.framed, ui.GetFocusedElement().and_then(|e| e.CurrentBoundingRectangle())) {
                if r.right > r.left && r.bottom - r.top < 400 {
                    (c.x, c.y) = (r.left + ((r.right - r.left) / 2).min(60), r.top + (r.bottom - r.top) * 2 / 3);
                }
            }
            return Ok(if some { Under::Item } else { Under::Nothing });
        }
        // What we have just closed may still be on its way out.
        for _ in 0..40 {
            if GetAncestor(WindowFromPoint(p), GA_ROOT) == HWND(c.root as _) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if GetAncestor(WindowFromPoint(p), GA_ROOT) != GetAncestor(view.cast::<IShellView>()?.GetWindow()?, GA_ROOT) {
            return Err(E_FAIL.into());
        }
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL)?;
        let mut e = element(&ui, p)?;
        let up = ui.ControlViewWalker()?;
        for _ in 0..6 {
            let kind = e.CurrentControlType()?;
            if kind == UIA_HeaderItemControlTypeId || kind == UIA_HeaderControlTypeId || kind == UIA_ScrollBarControlTypeId || kind == UIA_ThumbControlTypeId {
                return Ok(Under::Else);
            }
            if kind == UIA_ListItemControlTypeId || kind == UIA_DataItemControlTypeId {
                let s: IUIAutomationSelectionItemPattern = e.GetCurrentPatternAs(UIA_SelectionItemPatternId)?;
                if !s.CurrentIsSelected()?.as_bool() {
                    s.Select()?;
                }
                return Ok(Under::Item);
            }
            if kind == UIA_ListControlTypeId || kind == UIA_PaneControlTypeId || kind == UIA_WindowControlTypeId {
                break;
            }
            match up.GetParentElement(&e) {
                Ok(p) => e = p,
                Err(_) => break,
            }
        }
        // A desktop without its icons refuses this, and has a menu all the same.
        let _ = view.cast::<IShellView>()?.SelectItem(std::ptr::null(), SVSI_DESELECTOTHERS.0 as u32);
        Ok(Under::Nothing)
    }
}

impl Made {
    /// Everything that needs one is only in menus that have one.
    fn view(&self) -> &IFolderView2 {
        self.view.as_ref().expect("a view")
    }
    fn named(number: u32, click: Click, folder: &str, paths: &[String], owner: HWND) -> Result<Made> {
        unsafe {
            let (menu, more): (IContextMenu, u32) = if paths.is_empty() {
                let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(folder), None)?;
                (i.BindToHandler::<_, IShellFolder>(None, &BHID_SFObject)?.CreateViewObject(owner)?, 0)
            } else {
                let ids: Vec<_> = paths.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p)) as *const Common::ITEMIDLIST).filter(|p| !p.is_null()).collect();
                if ids.is_empty() {
                    return Err(E_FAIL.into());
                }
                let all = SHCreateShellItemArrayFromIDLists(&ids);
                ids.iter().for_each(|p| ILFree(Some(*p)));
                (all?.BindToHandler(None, &BHID_SFUIObject)?, CMF_CANRENAME)
            };
            Made { number, click, kind: Kind::Named, view: None, browser: None, folder: None, about: paths.to_vec(), menus: vec![], parts: vec![] }.fill(vec![menu], more)
        }
    }
    /// `None` for what only Windows has a menu for.
    fn new(number: u32, mut click: Click, owner: HWND) -> Result<Option<Made>> {
        let browser = if crate::rightclick::is_folder(HWND(click.root as _)) { Some(browser_of(&click)?) } else { None };
        let view: IFolderView2 = match &browser {
            Some(b) => unsafe { b.QueryActiveShellView()? }.cast()?,
            None => view_of()?,
        };
        if let (true, Some(b)) = (click.tree, &browser) {
            let Ok(Some(i)) = branch(b, &click) else { return Ok(None) };
            let menu = unsafe { i.BindToHandler(None, &BHID_SFUIObject)? };
            let made = Made { number, click, kind: Kind::Items, view: Some(view), folder: opens(&i).then_some(i), browser, about: vec![], menus: vec![], parts: vec![] };
            return made.fill(vec![menu], 0).map(Some);
        }
        let on = match pick(&mut click, &view)? {
            Under::Item => true,
            Under::Nothing => false,
            Under::Else => return Ok(None),
        };
        Made::of(number, click, view, browser, on, owner).map(Some)
    }
    fn of(number: u32, click: Click, view: IFolderView2, browser: Option<IShellBrowser>, on: bool, owner: HWND) -> Result<Made> {
        unsafe {
            let kind = if on { Kind::Items } else if browser.is_some() { Kind::Folder } else { Kind::Desktop };
            let mut made = Made { number, click, kind, view: Some(view), browser, folder: None, about: vec![], menus: vec![], parts: vec![] };
            let all: Vec<IContextMenu> = match kind {
                Kind::Items => {
                    let chosen: IShellItemArray = made.view().GetSelection(false)?;
                    if chosen.GetCount()? == 1 {
                        made.folder = chosen.GetItemAt(0).and_then(|i| near(&i)).ok().filter(opens);
                    }
                    vec![chosen.BindToHandler(None, &BHID_SFUIObject)?]
                }
                Kind::Folder => {
                    let here = near(&made.view().GetFolder::<IShellItem>()?)?;
                    vec![here.BindToHandler::<_, IShellFolder>(None, &BHID_SFObject)?.CreateViewObject(owner)?]
                }
                Kind::Desktop | Kind::Named => {
                    let first = SHGetDesktopFolder()?.CreateViewObject(owner)?;
                    std::iter::once(first).chain(behind(owner)).collect()
                }
            };
            made.fill(all, if on { CMF_CANRENAME } else { 0 })
        }
    }
    fn fill(mut self, all: Vec<IContextMenu>, more: u32) -> Result<Made> {
        let flags = CMF_NORMAL | CMF_EXPLORE | more | if self.click.shift { CMF_EXTENDEDVERBS } else { 0 };
        for (c, first) in all.into_iter().zip([FIRST, SECOND]) {
            unsafe {
                let pop = CreatePopupMenu()?;
                self.menus.push((c, pop));
                self.menus.last().unwrap().0.QueryContextMenu(pop, 0, first, first + SECOND - 2, flags).ok()?;
            }
        }
        Ok(self)
    }
    /// Which menu a number belongs to, and its number there.
    fn owner(&self, n: u32) -> Option<(&IContextMenu, usize)> {
        let (i, first) = if n >= SECOND { (1, SECOND) } else { (0, FIRST) };
        Some((&self.menus.get(i)?.0, n.checked_sub(first).filter(|_| n < OURS)? as usize))
    }
    fn message(&self, of: usize, m: u32, w: usize, l: isize) {
        let mut r = LRESULT(0);
        unsafe {
            match self.menus.get(of).map(|m| &m.0).map(|c| (c.cast::<IContextMenu3>(), c.cast::<IContextMenu2>())) {
                Some((Ok(c), _)) => {
                    let _ = c.HandleMenuMsg2(m, WPARAM(w), LPARAM(l), Some(&mut r));
                }
                Some((_, Ok(c))) => {
                    let _ = c.HandleMenuMsg(m, WPARAM(w), LPARAM(l));
                }
                _ => {}
            }
        }
    }
    /// Read one of the menus Windows has filled.
    fn read(&mut self, of: usize, m: HMENU) -> Vec<Entry> {
        let mut out: Vec<Entry> = vec![];
        unsafe {
            for i in 0..GetMenuItemCount(Some(m)).max(0) as u32 {
                let mut text = [0u16; 400];
                let mut q = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_STRING | MIIM_SUBMENU | MIIM_BITMAP | MIIM_DATA | MIIM_CHECKMARKS,
                    dwTypeData: PWSTR(text.as_mut_ptr()),
                    cch: 399,
                    ..Default::default()
                };
                if GetMenuItemInfoW(m, i, true, &mut q).is_err() {
                    continue;
                }
                if q.fType.contains(MFT_SEPARATOR) {
                    out.push(Entry { line: true, ..Default::default() });
                    continue;
                }
                let label = clean(&crate::util::text(&text));
                if label.is_empty() {
                    continue;
                }
                let more = (!q.hSubMenu.is_invalid()).then(|| {
                    self.parts.push((of, q.hSubMenu));
                    self.parts.len() as u32
                });
                let bits = [q.hbmpItem, q.hbmpUnchecked].into_iter().find(|b| !b.is_invalid());
                let pic = bits.and_then(|b| if b.0 as isize == -1 { self.painted(of, m, &q) } else if (b.0 as usize) < 16 { None } else { crate::image::from_hbitmap(b) });
                out.push(Entry {
                    id: q.wID,
                    label,
                    verb: if more.is_none() { self.verb(q.wID) } else { String::new() },
                    off: q.fState.contains(MFS_DISABLED),
                    checked: q.fState.contains(MFS_CHECKED),
                    radio: q.fType.contains(MFT_RADIOCHECK),
                    line: false,
                    more,
                    pic: pic.map(|p| Pic::new(&p)),
                });
            }
        }
        tidy(out)
    }
    /// Some programs draw their picture themselves when they are asked to.
    fn painted(&self, of: usize, m: HMENU, q: &MENUITEMINFOW) -> Option<Pixels> {
        unsafe {
            let mut size = MEASUREITEMSTRUCT { CtlType: ODT_MENU, itemID: q.wID, itemData: q.dwItemData, ..Default::default() };
            self.message(of, WM_MEASUREITEM, 0, &mut size as *mut _ as isize);
            let (w, h) = (size.itemWidth.clamp(16, 48) as i32, size.itemHeight.clamp(16, 48) as i32);
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let pic = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
            ReleaseDC(None, screen);
            let pic = pic.ok()?;
            let old = SelectObject(dc, pic.into());
            let mut d = DRAWITEMSTRUCT { CtlType: ODT_MENU, itemID: q.wID, itemAction: ODA_DRAWENTIRE, hwndItem: HWND(m.0), hDC: dc, rcItem: RECT { left: 0, top: 0, right: w, bottom: h }, itemData: q.dwItemData, ..Default::default() };
            self.message(of, WM_DRAWITEM, 0, &mut d as *mut _ as isize);
            let _ = GdiFlush();
            let p = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
            SelectObject(dc, old);
            let _ = DeleteObject(pic.into());
            let _ = DeleteDC(dc);
            p.chunks(4).any(|c| c[3] > 0).then_some(Pixels { w: w as u32, h: h as u32, bgra: p })
        }
    }
    fn verb(&self, n: u32) -> String {
        let mut t = [0u16; 200];
        let ok = self.owner(n).is_some_and(|(c, n)| unsafe { c.GetCommandString(n, GCS_VERBW, None, PSTR(t.as_mut_ptr() as _), 199).is_ok() });
        if ok { crate::util::text(&t).to_lowercase() } else { String::new() }
    }
    /// The menu itself.
    fn whole(&mut self) -> Vec<Entry> {
        let mut found = vec![];
        for i in 0..self.menus.len() {
            let m = self.menus[i].1;
            self.message(i, WM_INITMENUPOPUP, m.0 as usize, 0);
            found.push(self.read(i, m));
        }
        for v in &mut found {
            v.retain(|e| !shares(e) || e.more.is_some_and(|p| !self.part(p).is_empty()));
        }
        let mut found = found.into_iter();
        let (mut v, more) = (found.next().unwrap_or_default(), found.next());
        if self.kind == Kind::Items {
            for e in &mut v {
                // Windows leaves this to the view.
                if e.verb == "rename" {
                    e.id = RENAME;
                }
            }
            return v;
        }
        if self.kind == Kind::Named {
            return v;
        }
        // What the view itself adds to the menu of a place.
        let ours = |id, label: &str, more| Entry { id, label: label.into(), more, ..Default::default() };
        let line = || Entry { line: true, ..Default::default() };
        let off = !can_paste() || self.kind == Kind::Folder && !self.takes();
        let mut all = vec![ours(0, "View", Some(PART_VIEW)), ours(0, "Sort by", Some(PART_SORT))];
        if self.kind == Kind::Folder {
            all.push(ours(0, "Group by", Some(PART_GROUP)));
        }
        all.extend([ours(REFRESH, "Refresh", None), line()]);
        all.extend([Entry { off, ..ours(PASTE, "Paste", None) }, Entry { off, ..ours(LINK, "Paste shortcut", None) }, line()]);
        let own = |e: &Entry| e.line || !v.iter().any(|x| x.label == e.label) && e.verb != "properties" && !shares(e);
        let more: Vec<Entry> = more.into_iter().flatten().filter(own).collect();
        all.extend(more);
        all.push(line());
        all.extend(v);
        tidy(all)
    }
    /// Can files be put into this folder?
    fn takes(&self) -> bool {
        unsafe { self.view().GetFolder::<IShellItem>().and_then(|i| i.GetAttributes(SFGAO_DROPTARGET)) }.is_ok_and(|a| a & SFGAO_DROPTARGET != SFGAO_FLAGS(0))
    }
    fn part(&mut self, n: u32) -> Vec<Entry> {
        let ours = |id, label: &str, checked, radio| Entry { id, label: label.into(), checked, radio, ..Default::default() };
        unsafe {
            match n {
                PART_VIEW if self.kind == Kind::Folder => {
                    let (mut mode, mut size) = (FVM_AUTO, 0);
                    let _ = self.view().GetViewModeAndIconSize(&mut mode, &mut size);
                    let near = |a: i32| (a - size).abs();
                    // Small ones count as pictures of that size.
                    let icons = |m: FOLDERVIEWMODE| m == FVM_ICON || m == FVM_SMALLICON;
                    let best = MODES.iter().filter(|m| icons(m.1)).map(|m| near(m.2)).min();
                    MODES.iter().enumerate().map(|(i, m)| ours(MODE + i as u32, m.0, if icons(mode) { icons(m.1) && best == Some(near(m.2)) } else { m.1 == mode }, true)).collect()
                }
                PART_VIEW => {
                    let (mut mode, mut size) = (FVM_AUTO, 0);
                    let _ = self.view().GetViewModeAndIconSize(&mut mode, &mut size);
                    let flags = self.view().GetCurrentFolderFlags().unwrap_or(0);
                    let is = |f: FOLDERFLAGS| flags & f.0 as u32 != 0;
                    // The nearest size, because the wheel sets others too.
                    let near = |a: i32| (a - size).abs();
                    let now = LOOKS.iter().map(|l| near(l.1)).min();
                    let mut v: Vec<Entry> = LOOKS.iter().enumerate().map(|(i, (name, s))| ours(VIEWS + i as u32, name, now == Some(near(*s)), true)).collect();
                    v.push(Entry { line: true, ..Default::default() });
                    v.push(ours(AUTO, "Auto arrange icons", is(FWF_AUTOARRANGE), false));
                    v.push(ours(GRID, "Align icons to grid", is(FWF_SNAPTOGRID), false));
                    v.push(ours(ICONS, "Show desktop icons", !is(FWF_NOICONS), false));
                    v
                }
                PART_SORT => {
                    let mut now = [SORTCOLUMN::default()];
                    let _ = self.view().GetSortColumns(&mut now);
                    let mut v: Vec<Entry> = sorts().iter().enumerate().map(|(i, (name, k))| ours(SORTS + i as u32, name, now[0].propkey == *k, true)).collect();
                    if self.kind == Kind::Folder {
                        let up = now[0].direction == SORT_ASCENDING;
                        v.extend([Entry { line: true, ..Default::default() }, ours(UP, "Ascending", up, true), ours(DOWN, "Descending", !up, true)]);
                    }
                    v
                }
                PART_GROUP => {
                    let mut now = PROPERTYKEY::default();
                    let _ = self.view().GetGroupBy(&mut now, None);
                    let mut v: Vec<Entry> = sorts().iter().enumerate().map(|(i, (name, k))| ours(GROUPS + 1 + i as u32, name, now == *k, true)).collect();
                    v.extend([Entry { line: true, ..Default::default() }, ours(GROUPS, "None", now == PROPERTYKEY::default(), true)]);
                    v
                }
                _ => {
                    let Some((of, m)) = (n as usize).checked_sub(1).and_then(|n| self.parts.get(n)).copied() else { return vec![] };
                    self.message(of, WM_INITMENUPOPUP, m.0 as usize, 0);
                    self.read(of, m)
                }
            }
        }
    }
    fn run(&self, n: u32, owner: HWND) -> Result<()> {
        unsafe {
            match n {
                REFRESH => self.view().cast::<IShellView>()?.Refresh(),
                RENAME => {
                    let i = self.view().GetSelectedItem(-1)?;
                    self.edit(i)
                }
                PASTE | LINK => {
                    let to = if self.kind == Kind::Folder { near(&self.view().GetFolder::<IShellItem>()?)? } else { desk_folder().ok_or_else(|| Error::from(E_FAIL))? };
                    let path = to.GetDisplayName(SIGDN_FILESYSPATH).map(crate::util::take);
                    match path {
                        Ok(p) if n == PASTE => {
                            let owner = owner.0 as isize;
                            crate::folder::apart("paste", move || {
                                let _ = crate::folder::work(crate::folder::Job::Paste(p), owner);
                            });
                            Ok(())
                        }
                        _ => put(&to, n == LINK, owner),
                    }
                }
                AUTO | GRID | ICONS => {
                    let f = if n == AUTO { FWF_AUTOARRANGE } else if n == GRID { FWF_SNAPTOGRID } else { FWF_NOICONS }.0 as u32;
                    let now = self.view().GetCurrentFolderFlags()?;
                    self.view().SetCurrentFolderFlags(f, !now & f)
                }
                n if (VIEWS..VIEWS + LOOKS.len() as u32).contains(&n) => {
                    self.view().SetViewModeAndIconSize(FVM_ICON, LOOKS[(n - VIEWS) as usize].1)
                }
                n if (MODE..MODE + MODES.len() as u32).contains(&n) => {
                    let m = MODES[(n - MODE) as usize];
                    self.view().SetViewModeAndIconSize(m.1, m.2)
                }
                n if (GROUPS..GROUPS + 5).contains(&n) => {
                    let k = (n - GROUPS).checked_sub(1).map_or(PROPERTYKEY::default(), |i| sorts()[i as usize].1);
                    self.view().SetGroupBy(&k, true)
                }
                UP | DOWN => {
                    let mut now = [SORTCOLUMN::default()];
                    self.view().GetSortColumns(&mut now)?;
                    now[0].direction = if n == UP { SORT_ASCENDING } else { SORT_DESCENDING };
                    self.view().SetSortColumns(&now)
                }
                n if (SORTS..SORTS + 4).contains(&n) => {
                    let k = sorts()[(n - SORTS) as usize].1;
                    let mut now = [SORTCOLUMN::default()];
                    let _ = self.view().GetSortColumns(&mut now);
                    if self.kind == Kind::Folder && now[0].propkey == k {
                        return Ok(());
                    }
                    // The same one again turns it round.
                    let direction = if now[0].propkey == k && now[0].direction == SORT_ASCENDING { SORT_DESCENDING } else { SORT_ASCENDING };
                    self.view().SetSortColumns(&[SORTCOLUMN { propkey: k, direction }])
                }
                n if (FIRST..OURS).contains(&n) => {
                    let Some((menu, verb)) = self.owner(n) else { return Err(E_FAIL.into()) };
                    // A folder opens where it was clicked, not in a window of its own.
                    if let (Some(b), Some(i), "open") = (&self.browser, &self.folder, self.verb(n).as_str()) {
                        let p = SHGetIDListFromObject(i)?;
                        let done = b.BrowseObject(p, SBSP_SAMEBROWSER | SBSP_ABSOLUTE);
                        CoTaskMemFree(Some(p as _));
                        if done.is_ok() {
                            return done;
                        }
                    }
                    if self.kind == Kind::Items && self.verb(n) == "properties" && self.own_props() {
                        return Ok(());
                    }
                    // Where a shortcut leads, in our window rather than in one of Windows.
                    if self.verb(n) == "opencontaining" && self.leads() {
                        return Ok(());
                    }
                    let before = matches!(self.kind, Kind::Desktop | Kind::Folder).then(|| self.names());
                    let c = CMINVOKECOMMANDINFOEX {
                        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
                        fMask: 0x4000 | CMIC_MASK_PTINVOKE | if self.click.shift { CMIC_MASK_SHIFT_DOWN } else { 0 },
                        hwnd: owner,
                        lpVerb: PCSTR(verb as _),
                        lpVerbW: PCWSTR(verb as _),
                        nShow: SW_SHOWNORMAL.0,
                        ptInvoke: POINT { x: self.click.x, y: self.click.y },
                        ..Default::default()
                    };
                    menu.InvokeCommand(&c as *const _ as *const CMINVOKECOMMANDINFO)?;
                    // What was cut or copied stays when this process ends.
                    if ["cut", "copy"].contains(&self.verb(n).as_str()) {
                        let _ = OleFlushClipboard();
                    }
                    if let (Some(before), true) = (before, self.verb(n).is_empty() || self.verb(n).starts_with('.') || self.verb(n) == "newfolder") {
                        self.name_new(&before);
                    }
                    Ok(())
                }
                _ => Ok(()),
            }
        }
    }
    /// The paths of what is chosen.
    fn paths(&self) -> Result<Vec<String>> {
        unsafe {
            let Some(view) = &self.view else { return Ok(self.about.clone()) };
            let all: IShellItemArray = view.GetSelection(false)?;
            (0..all.GetCount()?.min(500)).map(|i| all.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH).map(crate::util::take)).collect()
        }
    }
    /// Our window with the properties, if there is one for what is chosen.
    fn own_props(&self) -> bool {
        PROPS.get().is_some_and(|show| self.paths().is_ok_and(|p| !p.is_empty() && show(&p)))
    }
    fn leads(&self) -> bool {
        let Some(show) = REVEAL.get() else { return false };
        let p = self.paths().unwrap_or_default();
        !p.is_empty() && p.iter().all(|p| crate::folder::shortcut_to(p).is_some_and(|t| show(&t)))
    }
    fn names(&self) -> Vec<String> {
        unsafe { (0..self.view().ItemCount(SVGIO_ALLVIEW).unwrap_or(0).min(3000)).filter_map(|i| self.name(i)).collect() }
    }
    fn name(&self, i: i32) -> Option<String> {
        unsafe {
            let item: IShellItem = self.view().GetItem(i).ok()?;
            let p = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s
        }
    }
    /// Let its name be written. That ends as soon as the keyboard goes elsewhere, and it is only just on its way back
    /// from our menu.
    fn edit(&self, i: i32) -> Result<()> {
        unsafe {
            let shell: IShellView = self.view().cast()?;
            let thread = GetWindowThreadProcessId(shell.GetWindow()?, None);
            let nap = || std::thread::sleep(std::time::Duration::from_millis(20));
            let writes = || {
                let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                let mut n = [0u16; 8];
                GetGUIThreadInfo(thread, &mut g).is_ok() && GetClassNameW(g.hwndFocus, &mut n) == 4 && crate::util::text(&n) == "Edit"
            };
            for _ in 0..40 {
                if GetForegroundWindow() == HWND(self.click.root as _) {
                    break;
                }
                nap();
            }
            for _ in 0..3 {
                self.view().SelectItem(i, EDIT)?;
                for _ in 0..10 {
                    nap();
                    if writes() {
                        return Ok(());
                    }
                }
            }
            Ok(())
        }
    }
    /// Something new gets its name at once, as Windows does it.
    fn name_new(&self, before: &[String]) {
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(60));
            let n = unsafe { self.view().ItemCount(SVGIO_ALLVIEW).unwrap_or(0) };
            if n as usize == before.len() + 1 {
                if let Some(i) = (0..n).find(|i| self.name(*i).is_some_and(|s| !before.contains(&s))) {
                    let _ = self.edit(i);
                }
                return;
            }
        }
    }
}
/// The folder whose files lie on the desktop.
fn desk_folder() -> Option<IShellItem> {
    unsafe {
        // By its path, one step at a time: asked for directly, Windows gives the desktop itself again.
        let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        let path = std::path::PathBuf::from(path.ok()?);
        let up: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path.parent()?), None).ok()?;
        SHCreateItemFromRelativeName(&up, &HSTRING::from(path.file_name()?), None).ok()
    }
}
/// Paste into a folder, as its own menu does it.
pub(crate) fn put(to: &IShellItem, link: bool, owner: HWND) -> Result<()> {
    unsafe {
        let menu: IContextMenu = to.BindToHandler(None, &BHID_SFUIObject)?;
        let pop = CreatePopupMenu()?;
        let done = menu.QueryContextMenu(pop, 0, FIRST, SECOND - 1, CMF_NORMAL).ok().and_then(|_| {
            let (a, w) = if link { (s!("pastelink"), w!("pastelink")) } else { (s!("paste"), w!("paste")) };
            let c = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: 0x4000, hwnd: owner, lpVerb: a, lpVerbW: w, nShow: SW_SHOWNORMAL.0, ..Default::default() };
            menu.InvokeCommand(&c as *const _ as *const CMINVOKECOMMANDINFO)
        });
        let _ = DestroyMenu(pop);
        done
    }
}
/// The menu inside the folder that is the desktop. It is there for what programs add; without it the rest still works.
fn behind(owner: HWND) -> Option<IContextMenu> {
    unsafe {
        let i = desk_folder()?;
        i.BindToHandler::<_, IShellFolder>(None, &BHID_SFObject).ok()?.CreateViewObject(owner).ok()
    }
}
/// "Give access to" is for folders one is in, and Windows does not show it on the desktop.
fn shares(e: &Entry) -> bool {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let name = NAME.get_or_init(|| unsafe {
        let mut t = [0u16; 200];
        match SHLoadIndirectString(w!("@ntshrui.dll,-103"), &mut t, None) {
            Ok(()) => clean(&crate::util::text(&t)),
            Err(_) => String::new(),
        }
    });
    !name.is_empty() && e.label == *name || e.label == "Give access to"
}
pub(crate) fn can_paste() -> bool {
    unsafe {
        [w!("Shell IDList Array"), w!("FileGroupDescriptorW")].into_iter().any(|n| IsClipboardFormatAvailable(RegisterClipboardFormatW(n)).is_ok()) || IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_ok()
    }
}
/// No line at an end, nor two in a row.
pub fn tidy(v: Vec<Entry>) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for e in v {
        if !e.line || out.last().is_some_and(|l| !l.line) {
            out.push(e);
        }
    }
    if out.last().is_some_and(|l| l.line) {
        out.pop();
    }
    out
}
/// `&Copy\tCtrl+C` is `Copy`.
fn clean(s: &str) -> String {
    let s = s.split('\t').next().unwrap_or("");
    let mut out = String::new();
    let mut c = s.chars().peekable();
    while let Some(x) = c.next() {
        // In some languages the key stands behind the name: 名前(&N).
        if x == '(' && c.peek() == Some(&'&') {
            let rest: String = c.clone().take(3).collect();
            if rest.ends_with(')') && rest.chars().count() == 3 {
                c.nth(2);
                continue;
            }
        }
        if x == '&' {
            if c.peek() == Some(&'&') {
                out.push('&');
                c.next();
            }
            continue;
        }
        out.push(x);
    }
    out.trim().trim_end_matches("...").trim_end_matches('…').to_string() + if s.trim().ends_with("...") || s.trim().ends_with('…') { "…" } else { "" }
}

/// The menu of the desktop as it is now, without a click and without touching anything; for pictures of it.
pub fn look() -> Vec<(u32, Vec<Entry>)> {
    let made = unsafe {
        let _ = OleInitialize(None);
        CreateWindowExW(WS_EX_TOOLWINDOW, w!("Static"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None).and_then(|o| Made::of(0, Click::default(), view_of()?, None, false, o))
    };
    let Ok(mut m) = made else { return vec![] };
    let all = m.whole();
    let parts: Vec<u32> = all.iter().filter_map(|e| e.more).collect();
    std::iter::once((0, all)).chain(parts.into_iter().map(|p| (p, m.part(p)))).collect()
}

static PROPS: std::sync::OnceLock<fn(&[String]) -> bool> = std::sync::OnceLock::new();
static REVEAL: std::sync::OnceLock<fn(&str) -> bool> = std::sync::OnceLock::new();
static ENDS: AtomicBool = AtomicBool::new(false);
fn has_windows() -> bool {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == std::process::id() && IsWindowVisible(h).as_bool() {
                *(l.0 as *mut bool) = true;
            }
        }
        true.into()
    }
    let mut any = false;
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut any as *mut bool as isize));
    }
    any
}

/// Answer questions until nobody asks any more. `props` shows the properties of files and `reveal`
/// a file in its folder, or they say that Windows is to do it.
pub fn serve(props: fn(&[String]) -> bool, reveal: fn(&str) -> bool) {
    let _ = PROPS.set(props);
    let _ = REVEAL.set(reveal);
    unsafe {
        let _ = OleInitialize(None);
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let Ok(owner) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("Static"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None) else { return };
        let me = windows::Win32::System::Threading::GetCurrentThreadId();
        let (tx, rx) = std::sync::mpsc::channel::<Ask>();
        let mut m = MSG::default();
        // Makes the list for messages, so that none is lost.
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        std::thread::spawn(move || {
            for l in std::io::stdin().lock().lines().map_while(|l| l.ok()) {
                if let Ok(a) = serde_json::from_str(&l) {
                    let _ = tx.send(a);
                    let _ = PostThreadMessageW(me, WM_APP, WPARAM(0), LPARAM(0));
                }
            }
            // Nothing more to do, unless something is under way.
            ENDS.store(true, Relaxed);
            let _ = PostThreadMessageW(me, WM_APP, WPARAM(0), LPARAM(0));
        });
        let say = |a: Answer| {
            if let Ok(s) = serde_json::to_string(&a) {
                let mut o = std::io::stdout().lock();
                let _ = writeln!(o, "{s}").and_then(|_| o.flush());
            }
        };
        let tell = |menu: u32, part: u32, entries: Vec<Entry>| say(Answer { menu, part, entries: Some(entries), leave: false, at: None });
        // Programs that are asked for the first time are not ready to add themselves, so nobody sees the first menu.
        if let Ok(mut m) = view_of().and_then(|v| Made::of(0, Click::default(), v, None, false, owner)) {
            m.whole();
        }
        let mut made: Option<Made> = None;
        let mut ran: Option<std::time::Instant> = None;
        loop {
            if ENDS.load(Relaxed) {
                // Windows of what was started may still be open here, or about to open.
                if !crate::folder::busy() && ran.is_none_or(|t| t.elapsed().as_secs() >= 10 && !has_windows()) {
                    std::process::exit(0);
                }
                SetTimer(None, 0, 1000, None);
            }
            if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                break;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
            while let Ok(a) = rx.try_recv() {
                match a {
                    Ask::Menu(..) | Ask::Paths(..) => {
                        let (n, c, new) = match a {
                            Ask::Menu(n, c) => (n, c, Made::new(n, c, owner)),
                            Ask::Paths(n, c, folder, paths) => (n, c, Made::named(n, c, &folder, &paths, owner).map(Some)),
                            Ask::Run(..) => continue,
                        };
                        let leave = matches!(new, Ok(None));
                        made = new.ok().flatten();
                        let Some(x) = &mut made else {
                            say(Answer { menu: n, part: 0, entries: None, leave, at: None });
                            continue;
                        };
                        let all = x.whole();
                        let parts: Vec<u32> = all.iter().filter_map(|e| e.more).collect();
                        say(Answer { menu: n, part: 0, entries: Some(all), leave: false, at: c.keys.then_some((x.click.x, x.click.y)) });
                        for p in parts {
                            let v = x.part(p);
                            // Menus behind menus behind menus are there as well, but nobody goes further.
                            let deeper: Vec<u32> = v.iter().filter_map(|e| e.more).collect();
                            tell(n, p, v);
                            for q in deeper {
                                tell(n, q, x.part(q));
                            }
                        }
                    }
                    Ask::Run(n, e) => {
                        if let Some(x) = made.as_ref().filter(|x| x.number == n) {
                            if starts(e) {
                                ran = Some(std::time::Instant::now());
                            }
                            let _ = x.run(e, owner);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels_are_clean() {
        for (a, b) in [("&Copy\tCtrl+C", "Copy"), ("Open wit&h...", "Open with…"), ("名前(&N)", "名前"), ("A && B", "A & B"), ("f(x)", "f(x)")] {
            assert_eq!(clean(a), b);
        }
    }
    /// Shows what Windows has for the desktop, and touches nothing.
    #[test]
    #[ignore]
    fn list_the_desktop() {
        unsafe {
            let _ = OleInitialize(None);
            let owner = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Static"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap();
            let c = Click::default();
            let since = std::time::Instant::now();
            let mut m = Made::of(1, c, view_of().unwrap(), None, false, owner).unwrap();
            let all = m.whole();
            println!("after {:?}", since.elapsed());
            let show = |v: &[Entry], pad: &str| v.iter().for_each(|e| println!("{pad}{} {} [{}] off {} on {} more {:?} pic {:?}", e.id, if e.line { "----" } else { &e.label }, e.verb, e.off, e.checked, e.more, e.pic.as_ref().map(|p| (p.w, p.h))));
            for e in &all {
                show(std::slice::from_ref(e), "");
                if let Some(n) = e.more {
                    show(&m.part(n), "      ");
                }
            }
            println!("all after {:?}", since.elapsed());
        }
    }
    /// A right click on an empty place of the desktop, with the icons and without. Nothing is pressed, and the icons
    /// are as they were in the end.
    #[test]
    #[ignore]
    fn the_empty_desktop_has_a_menu() {
        struct Back(IFolderView2, u32);
        impl Drop for Back {
            fn drop(&mut self) {
                let _ = unsafe { self.0.SetCurrentFolderFlags(FWF_NOICONS.0 as u32, self.1) };
            }
        }
        unsafe {
            let _ = OleInitialize(None);
            let owner = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Static"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap();
            let view = view_of().unwrap();
            let shell = view.cast::<IShellView>().unwrap();
            let h = shell.GetWindow().unwrap();
            let root = GetAncestor(h, GA_ROOT);
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).unwrap();
            let none = FWF_NOICONS.0 as u32;
            let _back = Back(view.clone(), view.GetCurrentFolderFlags().unwrap() & none);
            let mut r = RECT::default();
            GetWindowRect(h, &mut r).unwrap();
            let mut bad = vec![];
            for hidden in [0, none] {
                view.SetCurrentFolderFlags(none, hidden).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(300));
                println!("hidden {}, items {:?}, deselect {:?}", hidden != 0, view.ItemCount(SVGIO_ALLVIEW), shell.SelectItem(std::ptr::null(), SVSI_DESELECTOTHERS.0 as u32));
                let free = (r.top..r.bottom).step_by(40).rev().flat_map(|y| (r.left..r.right).step_by(40).rev().map(move |x| POINT { x, y })).find(|p| GetAncestor(WindowFromPoint(*p), GA_ROOT) == root);
                let Some(p) = free else {
                    bad.push(format!("hidden {}: no place of the desktop is free", hidden != 0));
                    continue;
                };
                let mut n = [0u16; 40];
                let k = GetClassNameW(WindowFromPoint(p), &mut n) as usize;
                println!("  at {p:?} {}, element {:?}", String::from_utf16_lossy(&n[..k]), ui.ElementFromPoint(p).and_then(|e| e.CurrentControlType()));
                let c = Click { x: p.x, y: p.y, root: root.0 as isize, view: h.0 as isize, ..Default::default() };
                for keys in [false, true] {
                    let since = std::time::Instant::now();
                    match Made::new(1, Click { keys, ..c }, owner).map(|m| m.map_or(0, |mut m| m.whole().len())) {
                        Ok(n) if n > 5 => println!("  keys {keys}: fine after {:?}", since.elapsed()),
                        Ok(n) => bad.push(format!("hidden {}, keys {keys}: {n} entries", hidden != 0)),
                        Err(e) => bad.push(format!("hidden {}, keys {keys}: {e:?}", hidden != 0)),
                    }
                }
            }
            assert!(bad.is_empty(), "{bad:#?}");
        }
    }
    #[test]
    fn lines_only_divide() {
        let (l, e) = (|| Entry { line: true, ..Default::default() }, || Entry::default());
        assert_eq!(tidy(vec![l(), e(), l(), l(), e(), l()]), [e(), l(), e()]);
    }
    /// Opens the display settings and a terminal, the one from Windows and the other from a program.
    #[test]
    #[ignore]
    fn entries_do_something() {
        unsafe {
            let _ = OleInitialize(None);
            let owner = CreateWindowExW(WS_EX_TOOLWINDOW, w!("Static"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap();
            let mut m = Made::of(1, Click::default(), view_of().unwrap(), None, false, owner).unwrap();
            let all = m.whole();
            let ids = [all.iter().find(|e| e.verb == "display"), all.iter().find(|e| e.id >= SECOND && e.id < OURS && e.label.contains("Terminal"))];
            for e in ids.into_iter().flatten() {
                println!("{} {}: {:?}", e.id, e.label, m.run(e.id, owner));
            }
            let since = std::time::Instant::now();
            while since.elapsed().as_secs() < 4 {
                let mut g = MSG::default();
                while PeekMessageW(&mut g, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&g);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }
    /// Everything in a window of File Explorer that shows a folder called `menutest`, made for this.
    #[test]
    #[ignore]
    fn a_folder_in_explorer() {
        unsafe {
            let _ = OleInitialize(None);
            let owner = CreateWindowExW(WS_EX_TOOLWINDOW, w!("Static"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap();
            let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).unwrap();
            let name = |b: &IShellBrowser| -> Result<String> {
                let v: IFolderView2 = b.QueryActiveShellView()?.cast()?;
                let p = v.GetFolder::<IShellItem>()?.GetDisplayName(SIGDN_NORMALDISPLAY)?;
                Ok(p.to_string().unwrap_or_default())
            };
            let b = (0..all.Count().unwrap())
                .filter_map(|i| all.Item(&VARIANT::from(i)).ok()?.cast::<IServiceProvider>().ok()?.QueryService::<IShellBrowser>(&SID_STopLevelBrowser).ok())
                .find(|b| name(b).is_ok_and(|n| n == "menutest"))
                .expect("the window");
            let h = b.QueryActiveShellView().unwrap().GetWindow().unwrap();
            let c = Click { root: GetAncestor(h, GA_ROOT).0 as isize, view: h.0 as isize, ..Default::default() };
            let b = browser_of(&c).unwrap();
            let view = || -> IFolderView2 { b.QueryActiveShellView().unwrap().cast().unwrap() };
            let show = |v: &[Entry]| v.iter().map(|e| if e.line { "|".into() } else { format!("{}{}{}[{}]", e.label, if e.off { " (off)" } else { "" }, if e.checked { " *" } else { "" }, e.verb) }).collect::<Vec<_>>().join(", ");
            let turn = || {
                let since = std::time::Instant::now();
                while since.elapsed().as_millis() < 700 {
                    let mut g = MSG::default();
                    while PeekMessageW(&mut g, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&g);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            };
            let since = std::time::Instant::now();
            let mut m = Made::of(1, c, view(), Some(b.clone()), false, owner).unwrap();
            let all = m.whole();
            println!("FOLDER after {:?}: {}", since.elapsed(), show(&all));
            for e in &all {
                if let Some(p) = e.more {
                    println!("  {}: {}", e.label, show(&m.part(p)));
                }
            }
            for i in 0..MODES.len() as u32 {
                let r = m.run(MODE + i, owner);
                let v = m.part(PART_VIEW);
                println!("view {} {r:?} -> {:?}", MODES[i as usize].0, v.iter().find(|e| e.checked).map(|e| &e.label));
            }
            let _ = m.run(MODE + 5, owner);
            for (n, p) in [(SORTS + 1, PART_SORT), (DOWN, PART_SORT), (UP, PART_SORT), (SORTS, PART_SORT), (GROUPS + 3, PART_GROUP), (GROUPS, PART_GROUP)] {
                let r = m.run(n, owner);
                println!("{n:#x} {r:?} -> {:?}", m.part(p).iter().filter(|e| e.checked).map(|e| e.label.clone()).collect::<Vec<_>>());
            }
            let made = |m: &Made| m.names();
            println!("files before {:?}", made(&m));
            let new: Vec<u32> = all.iter().filter_map(|e| e.more).filter(|p| *p < OURS).collect();
            for p in new {
                if let Some(e) = m.part(p).into_iter().find(|e| e.verb == "newfolder") {
                    println!("new folder {:?}", m.run(e.id, owner));
                    turn();
                }
            }
            println!("files after {:?}, chosen {}", made(&m), m.view().ItemCount(SVGIO_SELECTION).unwrap_or(-1));
            m.view().cast::<IShellView>().unwrap().UIActivate(0).ok();
            for what in ["one.txt", "folder"] {
                let v = view();
                let i = (0..v.ItemCount(SVGIO_ALLVIEW).unwrap()).find(|i| m.name(*i).as_deref() == Some(what)).unwrap();
                v.SelectItem(i, (SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0) as u32).unwrap();
                let mut x = Made::of(2, c, v, Some(b.clone()), true, owner).unwrap();
                let all = x.whole();
                println!("{what}: goes in {}: {}", x.folder.is_some(), show(&all));
                if x.folder.is_none() {
                    let has = || {
                        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                        let _ = GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut g);
                        let mut n = [0u16; 40];
                        GetClassNameW(g.hwndFocus, &mut n);
                        crate::util::text(&n)
                    };
                    println!("rename {:?}, writing in {}", x.run(RENAME, owner), has());
                }
                if x.folder.is_some() {
                    let e = all.iter().find(|e| e.verb == "open").unwrap();
                    println!("open {:?}", x.run(e.id, owner));
                    turn();
                    println!("now in {:?}", name(&b));
                }
            }
            let t: Result<INameSpaceTreeControl> = b.cast::<IServiceProvider>().unwrap().QueryService(&INameSpaceTreeControl::IID);
            println!("tree {:?}", t.as_ref().map(|_| ()));
            // The same folder, reached in other ways: do programs add themselves?
            let list = |i: Result<IShellItem>| -> Result<String> {
                let m: IContextMenu = i?.BindToHandler::<_, IShellFolder>(None, &BHID_SFObject)?.CreateViewObject(owner)?;
                let made = Made { number: 0, click: c, kind: Kind::Folder, view: Some(view()), browser: None, folder: None, about: vec![], menus: vec![], parts: vec![] };
                Ok(show(&made.fill(vec![m], 0)?.whole()))
            };
            let here = view().GetFolder::<IShellItem>().unwrap();
            let path = here.GetDisplayName(SIGDN_FILESYSPATH).unwrap().to_string().unwrap();
            println!("by id   {:?}", list(near(&here)));
            println!("by path {:?}", list(SHCreateItemFromParsingName(&HSTRING::from(&path), None)));
            println!("at home {:?}", list(SHCreateItemFromParsingName(&HSTRING::from(std::env::var("USERPROFILE").unwrap()), None)));
            if let Ok(t) = &t {
                println!("chosen {:?} roots {:?}", t.GetSelectedItems().and_then(|s| s.GetCount()), t.GetRootItems().and_then(|s| s.GetCount()));
                unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
                    let mut n = [0u16; 40];
                    unsafe {
                        let k = GetClassNameW(h, &mut n) as usize;
                        if String::from_utf16_lossy(&n[..k]) == "SysTreeView32" {
                            *(l.0 as *mut isize) = h.0 as isize;
                        }
                    }
                    true.into()
                }
                let mut h = 0isize;
                let _ = EnumChildWindows(Some(HWND(c.root as _)), Some(each), LPARAM(&mut h as *mut isize as isize));
                let mut wr = RECT::default();
                let _ = GetWindowRect(HWND(h as _), &mut wr);
                println!("tree window {wr:?}, dpi of it {}", windows::Win32::UI::HiDpi::GetDpiForWindow(HWND(h as _)));
                let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).unwrap();
                let e = ui.ElementFromHandle(HWND(h as _)).unwrap();
                let kids = e.FindAll(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_TreeItemControlTypeId.0)).unwrap()).unwrap();
                println!("tree by uia: {}", kids.Length().unwrap());
                if let Ok(k) = kids.GetElement(1) {
                    let q = k.CurrentBoundingRectangle().unwrap();
                    let mut p = POINT { x: (q.left + q.right) / 2, y: (q.top + q.bottom) / 2 };
                    println!("tree item 1 at {q:?}");
                    let i = t.HitTest(&p);
                    println!("tree hit by screen {:?}", i.and_then(|i| near(&i)).and_then(|i| i.GetDisplayName(SIGDN_NORMALDISPLAY)).map(|p| p.to_string()));
                    let _ = ScreenToClient(HWND(h as _), &mut p);
                    println!("tree hit by client {p:?} {:?}", t.HitTest(&p).and_then(|i| near(&i)).and_then(|i| i.GetDisplayName(SIGDN_NORMALDISPLAY)).map(|p| p.to_string()));
                }
                for (n, k) in [("child", NSTCGNI_CHILD), ("first visible", NSTCGNI_FIRSTVISIBLE)] {
                    println!("tree {n}: {:?}", t.GetNextItem(None, k).and_then(|i| near(&i)).and_then(|i| i.GetDisplayName(SIGDN_NORMALDISPLAY)).map(|p| p.to_string()));
                }
                for y in [30, 60, 90, 150, 220, 300] {
                    let i = t.HitTest(&POINT { x: 90, y });
                    println!("tree at {y}: {:?}", i.and_then(|i| near(&i)).and_then(|i| Ok((i.GetDisplayName(SIGDN_NORMALDISPLAY)?.to_string().unwrap(), opens(&i)))));
                }
            }
            if let Ok(t) = t {
                let i = t.GetSelectedItems().and_then(|s| s.GetItemAt(0)).or_else(|_| t.GetRootItems().and_then(|s| s.GetItemAt(0)));
                println!("in it {:?}", i.and_then(|i| near(&i)).and_then(|i| i.GetDisplayName(SIGDN_NORMALDISPLAY)).map(|p| p.to_string()));
            }
        }
    }
    /// Pastes `one.txt` into `folder`, both in the folder named by `STYLED_PASTE`, with a clipboard of its own.
    #[test]
    #[ignore]
    fn pasting_puts_files_there() {
        use windows::Win32::System::StationsAndDesktops::*;
        unsafe {
            let s = CreateWindowStationW(None, 0, 0x37f, None).unwrap();
            SetProcessWindowStation(s).unwrap();
            let d = CreateDesktopW(w!("paste"), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1ff, None).unwrap();
            SetThreadDesktop(d).unwrap();
            let _ = OleInitialize(None);
            assert!(!can_paste(), "a clipboard of its own is empty");
            let owner = CreateWindowExW(WS_EX_TOOLWINDOW, w!("Static"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap();
            let here = std::path::PathBuf::from(std::env::var("STYLED_PASTE").unwrap());
            let item = |n: &str| SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(here.join(n).as_path()), None).unwrap();
            let data: IDataObject = item("one.txt").BindToHandler(None, &BHID_DataObject).unwrap();
            OleSetClipboard(&data).unwrap();
            assert!(can_paste());
            for link in [false, true] {
                println!("paste, link {link}: {:?}", put(&item("folder"), link, owner));
                let since = std::time::Instant::now();
                while since.elapsed().as_millis() < 1500 {
                    let mut g = MSG::default();
                    while PeekMessageW(&mut g, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&g);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                println!("there now: {:?}", std::fs::read_dir(here.join("folder")).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>());
            }
            let _ = OleSetClipboard(None);
        }
    }
    #[test]
    fn pictures_arrive_as_they_were() {
        let p = Pixels { w: 1, h: 2, bgra: vec![0, 1, 254, 255, 16, 32, 64, 128] };
        assert_eq!(Pic::new(&p).pixels().map(|q| q.bgra), Some(p.bgra));
        assert!(Pic { w: 2, h: 2, bgra: "00".into() }.pixels().is_none());
    }
}
