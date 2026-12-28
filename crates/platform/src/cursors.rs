//! The cursors of Windows. They are only replaced for as long as nobody asks for them to be read again: what the user
//! has chosen in Windows stays written where it is, and is back with one call.
use std::path::Path;
use styled_core::cursors::Role;
use windows::core::HSTRING;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What Windows calls them.
fn id(r: Role) -> u32 {
    match r {
        Role::Normal | Role::Grab => 32512,
        Role::Text => 32513,
        Role::Loading => 32514,
        Role::Precision => 32515,
        Role::Alternate => 32516,
        Role::Pen => 32631,
        Role::Corner => 32642,
        Role::OtherCorner => 32643,
        Role::Across => 32644,
        Role::UpDown => 32645,
        Role::Move => 32646,
        Role::No => 32648,
        Role::Link => 32649,
        Role::Working => 32650,
        Role::Help => 32651,
        Role::Place => 32671,
        Role::Person => 32672,
    }
}

/// Show this file in place of that cursor.
pub fn put(r: Role, file: &Path) -> bool {
    unsafe {
        // As large as it is in the file.
        let Ok(h) = LoadImageW(None, &HSTRING::from(file), IMAGE_CURSOR, 0, 0, LR_LOADFROMFILE) else { return false };
        let h = HCURSOR(h.0);
        // Windows takes it over, unless it refuses.
        let done = SetSystemCursor(h, SYSTEM_CURSOR_ID(id(r))).is_ok();
        if !done {
            let _ = DestroyCursor(h);
        }
        done
    }
}
/// Those the user has chosen in Windows.
pub fn give_back() {
    let _ = unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
}
/// How large the picture of a cursor is right now.
pub fn size(r: Role) -> Option<i32> {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let h = LoadCursorW(None, windows::core::PCWSTR(id(r) as usize as *const u16)).ok()?;
        let (mut i, mut b) = (ICONINFO::default(), BITMAP::default());
        GetIconInfo(HICON(h.0), &mut i).ok()?;
        let of = if i.hbmColor.is_invalid() { i.hbmMask } else { i.hbmColor };
        GetObjectW(of.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _));
        let _ = DeleteObject(i.hbmMask.into());
        let _ = DeleteObject(i.hbmColor.into());
        Some(b.bmWidth)
    }
}