//! Starting a program at the very moment somebody signs in. What stands in the `Run` key has to wait until the desktop is there
//! and calm; a task of the user's own does not, and needs no administrator.
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;

/// DOMAIN\name, as Windows wants it.
fn user() -> Option<String> {
    use windows::Win32::Security::Authentication::Identity::*;
    let (mut b, mut n) = ([0u16; 512], 512u32);
    let ok = unsafe { GetUserNameExW(NameSamCompatible, Some(PWSTR(b.as_mut_ptr())), &mut n) };
    (ok && n > 0).then(|| crate::util::text(&b))
}

fn plain(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// For this user only, with no rights they do not have anyway. Priority 4 is that of any program; a task would get less.
fn wording(user: &str, exe: &str, args: &str) -> String {
    let (user, exe, args) = (plain(user), plain(exe), plain(args));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>Masum</Author><Description>Starts Styled when you sign in.</Description></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings>
<MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>
<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
<AllowHardTerminate>false</AllowHardTerminate>
<StartWhenAvailable>false</StartWhenAvailable>
<IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
<Enabled>true</Enabled>
<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
<Priority>4</Priority>
</Settings>
<Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>{args}</Arguments></Exec></Actions>
</Task>"#
    )
}

/// On a thread of its own, so that nobody has to have COM ready.
fn with<T: Send + 'static>(f: impl FnOnce(ITaskFolder) -> Result<T> + Send + 'static) -> Result<T> {
    let run = move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        s.Connect(&none, &none, &none, &none)?;
        f(s.GetFolder(&BSTR::from("\\"))?)
    };
    std::thread::spawn(run).join().unwrap_or_else(|_| Err(Error::from(windows::Win32::Foundation::E_FAIL)))
}

pub fn set(name: &str, exe: &str, args: &str) -> Result<()> {
    let user = user().ok_or_else(Error::from_thread)?;
    let (name, text) = (name.to_string(), wording(&user, exe, args));
    with(move |f| unsafe {
        let none = VARIANT::default();
        f.RegisterTask(&BSTR::from(name), &BSTR::from(text), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none).map(|_| ())
    })
}
/// It is there, and nobody has turned it off.
pub fn on(name: &str) -> bool {
    let name = name.to_string();
    with(move |f| unsafe { f.GetTask(&BSTR::from(name))?.Enabled() }).is_ok_and(|e| e.as_bool())
}
pub fn remove(name: &str) {
    let name = name.to_string();
    let _ = with(move |f| unsafe { f.DeleteTask(&BSTR::from(name), 0) });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_cannot_break_out_of_the_wording() {
        let t = wording("PC\\A & <B>", r"C:\a & b\x.exe", "--login");
        assert!(t.contains("PC\\A &amp; &lt;B&gt;") && t.contains(r"<Command>C:\a &amp; b\x.exe</Command>") && !t.contains("& "));
    }
    /// Makes a task that does nothing, and takes it away again.
    #[test]
    #[ignore]
    fn a_task_comes_and_goes() {
        let name = format!("Styled test {}", std::process::id());
        assert!(!on(&name));
        set(&name, r"C:\Windows\System32\cmd.exe", "/c exit").unwrap();
        let since = std::time::Instant::now();
        let there = on(&name);
        println!("asked in {:?}", since.elapsed());
        remove(&name);
        assert!(there && !on(&name));
    }
}
