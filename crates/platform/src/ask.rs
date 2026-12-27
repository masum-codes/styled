//! Asking Windows: its own database about the machine, and an administrator's permission.
use styled_core::i18n::tr;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::*;
use windows::Win32::System::Wmi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

pub type Done = std::result::Result<(), String>;

/// The fields of everything that fits, as texts. What has no value is empty.
pub fn wmi(space: &str, query: &str, fields: &[&str]) -> Vec<Vec<String>> {
    fn all(space: &str, query: &str, fields: &[&str]) -> Result<Vec<Vec<String>>> {
        let mut out = vec![];
        let none = BSTR::new();
        unsafe {
            let l: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let s = l.ConnectServer(&BSTR::from(space), &none, &none, &none, 0, &none, None)?;
            CoSetProxyBlanket(&s, 10, 0, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
            let e = s.ExecQuery(&BSTR::from("WQL"), &BSTR::from(query), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)?;
            loop {
                let (mut one, mut n) = ([None], 0);
                // Nothing asked for here is worth waiting longer for.
                if e.Next(15_000, &mut one, &mut n).is_err() || n == 0 {
                    break;
                }
                let Some(o) = one[0].take() else { break };
                out.push(
                    fields
                        .iter()
                        .map(|f| {
                            let mut v = VARIANT::default();
                            let _ = o.Get(&HSTRING::from(*f), 0, &mut v, None, None);
                            if v.is_empty() || v.vt() == VT_NULL { String::new() } else { VariantToStringAlloc(&v).map(crate::util::take).unwrap_or_default() }
                        })
                        .collect(),
                );
            }
        }
        Ok(out)
    }
    all(space, query, fields).unwrap_or_default()
}

/// Whether this may stand between quotes in a command: nothing in it ends them or starts something else.
pub fn plain(s: &str) -> bool {
    !s.is_empty() && s.len() < 1800 && !s.ends_with('\\') && !s.chars().any(|c| c.is_control() || "\"&|<>^%!`$".contains(c))
}
fn system(exe: &str) -> String {
    let mut b = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut b)) } as usize;
    format!("{}\\{exe}", String::from_utf16_lossy(&b[..n.min(259)]))
}
/// Have a tool of Windows do something only an administrator may. Windows asks the user first.
pub fn admin(exe: &str, args: &str) -> Done {
    // No test shall ask anybody for anything.
    if cfg!(test) {
        return Err(format!("{exe} {args}"));
    }
    let (file, args) = (HSTRING::from(system(exe)), HSTRING::from(args));
    unsafe {
        let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, lpVerb: w!("runas"), lpFile: PCWSTR(file.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
        if let Err(e) = ShellExecuteExW(&mut i) {
            return Err(if e.code() == ERROR_CANCELLED.to_hresult() { tr("Nothing was changed, for Windows was not allowed to").into() } else { e.message() });
        }
        if i.hProcess.is_invalid() {
            return Ok(());
        }
        // Features of Windows take their minutes.
        let end = WaitForSingleObject(i.hProcess, 15 * 60_000);
        let mut code = 0;
        let _ = GetExitCodeProcess(i.hProcess, &mut code);
        let _ = CloseHandle(i.hProcess);
        match code {
            0 => Ok(()),
            // Done, but it wants a restart.
            3010 => Err(tr("It takes effect after a restart").into()),
            _ if end == WAIT_TIMEOUT => Ok(()),
            _ => Err(tr("That did not work").into()),
        }
    }
}
/// Several commands with one question.
pub fn admins(all: &[String]) -> Done {
    admin("cmd.exe", &format!("/d /c \"{}\"", all.join(" && ")))
}
/// A value of the whole PC.
pub fn machine(path: &str, name: &str, kind: &str, value: &str) -> Done {
    admin("reg.exe", &format!("add \"HKLM\\{path}\" /v \"{name}\" /t {kind} /d \"{value}\" /f"))
}
#[test]
fn nothing_gets_out_of_its_quotes() {
    assert!(plain("Ethernet 2") && plain("Połączenie lokalne* 3") && plain("@FirewallAPI.dll,-32752"));
    for s in ["", "a\" & calc", "a|b", "%PATH%", "ends\\", "$(x)", "a\nb"] {
        assert!(!plain(s), "{s}");
    }
}
