//! Styled switched off: everything belongs to Windows again. All that stays is an icon by the clock that switches it on.
use crate::win::{self, Call};
use styled_core::i18n::tr;
use styled_core::APP;
use styled_platform::util::hwnd;
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const ICON: u32 = WM_APP + 1;
const TRY: usize = 1;
const ON: usize = 1;
const QUIT: usize = 2;

thread_local! {
    static CREATED: Cell<u32> = const { Cell::new(0) };
    static ANSWER: Cell<Option<bool>> = const { Cell::new(None) };
}

fn data(h: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() }
}
/// Put the icon by the clock. Explorer may not be ready for it, so it is tried until it works.
fn show(h: HWND) {
    unsafe {
        let mut d = data(h);
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        d.uCallbackMessage = ICON;
        // The first icon of this file, which a build without the resource compiler lacks.
        d.hIcon = GetModuleHandleW(None).and_then(|m| LoadIconW(Some(m.into()), PCWSTR(1 as _))).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
        let tip = tr("Styled is off. Click to turn it on");
        for (to, c) in d.szTip.iter_mut().zip(tip.encode_utf16().take(127)) {
            *to = c;
        }
        let there = Shell_NotifyIconW(NIM_ADD, &d).as_bool() || Shell_NotifyIconW(NIM_MODIFY, &d).as_bool();
        if there {
            let _ = KillTimer(Some(h), TRY);
        } else {
            SetTimer(Some(h), TRY, 2000, None);
        }
    }
}
fn answer(on: bool) {
    ANSWER.set(Some(on));
    unsafe { PostQuitMessage(0) };
}
fn menu(h: HWND) {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        for (n, t) in [(ON, tr("Turn on Styled")), (QUIT, tr("Quit"))] {
            let _ = AppendMenuW(m, MF_STRING, n, &HSTRING::from(t));
        }
        let _ = SetMenuDefaultItem(m, ON as u32, 0);
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // Or it would stay open when somebody clicks elsewhere.
        let _ = SetForegroundWindow(h);
        let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, h, None).0 as usize;
        let _ = DestroyMenu(m);
        match n {
            ON => answer(true),
            QUIT => answer(false),
            _ => {}
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        ICON => match l.0 as u32 {
            WM_LBUTTONUP => answer(true),
            WM_RBUTTONUP | WM_CONTEXTMENU => menu(h),
            _ => {}
        },
        WM_TIMER if w.0 == TRY => show(h),
        _ if m == win::call_message() && m != 0 => answer(w.0 != Call::Quit as usize),
        _ if m == CREATED.get() && m != 0 => show(h),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

/// Wait until Styled is wanted again. `false`: it is to end instead.
pub fn wait() -> Result<bool> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        ANSWER.set(None);
        // Under the name of the usual one, so that another instance finds it and can speak to it.
        let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: win::HOST, ..Default::default() };
        if RegisterClassW(&c) == 0 {
            return Err(Error::from_thread());
        }
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, win::HOST, &win::home(), WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None)?;
        for m in [win::call_message(), CREATED.get()] {
            let _ = ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, None);
        }
        show(h);
        styled_platform::util::give_back();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(h));
        win::destroy(h.0 as isize);
        // The name is needed again right away.
        let _ = UnregisterClassW(win::HOST, Some(hi.into()));
        debug_assert!(!IsWindow(Some(hwnd(h.0 as isize))).as_bool(), "{APP}");
        Ok(ANSWER.take().unwrap_or(false))
    }
}
