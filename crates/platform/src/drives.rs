//! Everything files can be on: disks, sticks, cards, network drives and phones, as "This PC" of Windows shows them.
use crate::folder::{item, Item};
use crate::util::{take, text};
use windows::core::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::SystemServices::*;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    /// `D:\`, or what Windows calls a phone.
    pub path: String,
    pub name: String,
    pub kind: String,
    /// How it is formatted.
    pub format: String,
    pub free: u64,
    pub total: u64,
    /// A phone or a camera: it has no letter.
    pub device: bool,
}

const REMOVABLE: u32 = 2;
const REMOTE: u32 = 4;
/// Letters with what Windows says they are.
fn letters() -> Vec<(String, u32)> {
    let mask = unsafe { GetLogicalDrives() };
    let all = (0..26u8).filter(|i| mask & (1 << i) != 0).map(|i| format!("{}:\\", (b'A' + i) as char));
    let kind = |p: String| {
        let k = unsafe { GetDriveTypeW(&HSTRING::from(&p)) };
        (p, k)
    };
    all.map(kind).filter(|d| d.1 > 1).collect()
}
/// Whether this is on something that can be pulled out.
pub fn comes_and_goes(path: &str) -> bool {
    path.get(..3).is_some_and(|p| unsafe { GetDriveTypeW(&HSTRING::from(p)) } == REMOVABLE)
}
/// Whether what is deleted here is gone at once: sticks, other computers and phones have no Recycle Bin.
pub fn has_no_bin(path: &str) -> bool {
    path.starts_with("::") || path.starts_with(r"\\") || path.get(..3).is_some_and(|p| matches!(unsafe { GetDriveTypeW(&HSTRING::from(p)) }, REMOVABLE | REMOTE))
}
/// Those that may have a Recycle Bin.
pub(crate) fn local() -> Vec<String> {
    letters().into_iter().filter(|d| d.1 != REMOTE).map(|d| d.0).collect()
}
/// One of them, read now. `None` for one that is not there.
pub fn drive(path: &str) -> Option<Drive> {
    let kind = letters().into_iter().find(|d| d.0.eq_ignore_ascii_case(path))?.1;
    let root = HSTRING::from(path);
    let (mut free, mut total, mut format) = (0u64, 0u64, [0u16; 32]);
    let mut i = SHFILEINFOW::default();
    unsafe {
        let there = GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).is_ok();
        // A reader for cards without a card; Windows leaves those out as well.
        if !there && kind == REMOVABLE {
            return None;
        }
        let _ = GetVolumeInformationW(&root, None, None, None, None, Some(&mut format));
        SHGetFileInfoW(&root, FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_DISPLAYNAME);
    }
    let name = text(&i.szDisplayName);
    Some(Drive { name: if name.is_empty() { path.into() } else { name }, path: path.into(), kind: text(&i.szTypeName), format: text(&format), free, total, device: false })
}
pub fn drives() -> Vec<Drive> {
    letters().into_iter().filter_map(|d| drive(&d.0)).collect()
}
/// Phones, cameras and players that are plugged in.
pub fn devices() -> Vec<Drive> {
    let one = |i: IShellItem| unsafe {
        let is = i.GetAttributes(SFGAO_FOLDER | SFGAO_FILESYSTEM).ok()?;
        let path = take(i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok()?);
        if !is.contains(SFGAO_FOLDER) || is.contains(SFGAO_FILESYSTEM) || !path.contains(r"\\?\") {
            return None;
        }
        let kind = i.cast::<IShellItem2>().and_then(|i| i.GetString(&PKEY_ItemTypeText)).map(take).unwrap_or_default();
        Some(Drive { name: take(i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?), path, kind, device: true, ..Default::default() })
    };
    inside("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}").unwrap_or_default().into_iter().filter_map(one).collect()
}

/// Whether this is a place only the shell knows, such as a folder on a phone.
pub fn is_shell(path: &str) -> bool {
    path.starts_with("::") && path != crate::folder::BIN
}
/// Whether this is a phone or a camera itself, not something on it.
pub(crate) fn is_device(path: &str) -> bool {
    path.starts_with("::") && path.find(r"\\?\").is_some_and(|i| !path[i + 4..].contains('\\'))
}
/// The folder around something on a phone; `None` for the phone itself.
pub(crate) fn above(path: &str) -> Option<String> {
    let from = path.find(r"\\?\")? + 4;
    path[from..].rfind('\\').map(|i| path[..from + i].to_string())
}
fn inside(path: &str) -> Result<Vec<IShellItem>> {
    unsafe {
        let all: IEnumShellItems = item(path)?.BindToHandler(None, &BHID_EnumItems)?;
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
/// What is in a folder that has no path.
pub(crate) fn list(path: &str) -> Result<Vec<Item>> {
    let one = |i: IShellItem| unsafe {
        let is = i.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM | SFGAO_HIDDEN).unwrap_or_default();
        let more = i.cast::<IShellItem2>().ok();
        // An archive is both; a folder is only the one.
        let folder = is.contains(SFGAO_FOLDER) && !is.contains(SFGAO_STREAM);
        let when = more.as_ref().and_then(|m| m.GetFileTime(&PKEY_DateModified).ok()).map_or(0, |t| crate::folder::seconds((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64));
        Some(Item {
            name: take(i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?),
            path: take(i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok()?),
            folder,
            kind: more.as_ref().and_then(|m| m.GetString(&PKEY_ItemTypeText).ok()).map(take).unwrap_or_default(),
            size: more.as_ref().filter(|_| !folder).and_then(|m| m.GetUInt64(&PKEY_Size).ok()).unwrap_or(0),
            when,
            hidden: is.contains(SFGAO_HIDDEN),
        })
    };
    Ok(inside(path)?.into_iter().filter_map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_phone_is_told_from_what_is_on_it() {
        let phone = r"::{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\\?\usb#vid_1&pid_2#3#{4}";
        assert!(is_device(phone));
        for other in [&format!(r"{phone}\SID-{{10001,,1}}"), r"C:\", r"\\?\C:\a"] {
            assert!(!is_device(other), "{other}");
        }
    }

    #[test]
    fn every_letter_is_there() {
        let v = drives();
        let c = v.iter().find(|d| d.path == r"C:\").expect("Windows is on one");
        assert!(c.total > c.free && c.free > 0 && !c.name.is_empty() && !c.format.is_empty());
        // Sticks count too, unlike in the widget for disks.
        assert!(v.len() >= crate::stats::disks().len());
        for (p, _) in letters() {
            assert_eq!(drive(&p).is_some(), v.iter().any(|d| d.path == p));
        }
    }
    #[test]
    fn the_way_up_on_a_phone() {
        let phone = r"::{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\\?\usb#vid_1&pid_2#3#{4}";
        assert_eq!(above(phone), None);
        assert_eq!(above(&format!(r"{phone}\SID-{{1,,2}}\{{5}}")), Some(format!(r"{phone}\SID-{{1,,2}}")));
        assert!(has_no_bin(phone) && has_no_bin(r"\\server\share") && !has_no_bin(r"C:\Windows"));
        assert!(is_shell(phone) && !is_shell(r"C:\") && !is_shell(crate::folder::BIN));
    }
}
