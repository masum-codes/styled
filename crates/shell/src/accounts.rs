//! Limits of a whole account, wherever it is used: in a browser, an app, on a phone or in a terminal.
//! The makers' own programs, Claude Code and Codex, are asked for them. They do the signing in as well,
//! so Styled never sees a password or a token.
use crate::jobs::{Link, Msg};
use styled_core::usage::{self, Plan};
use styled_platform::util::{data_dir, now, open, thread, to_local};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maker {
    Claude,
    Codex,
    Antigravity,
}
impl Maker {
    /// The program that knows the account, for people.
    pub fn program(self) -> &'static str {
        match self {
            Maker::Claude => "Claude Code",
            Maker::Codex => "Codex",
            Maker::Antigravity => "Antigravity CLI",
        }
    }
    pub fn site(self) -> &'static str {
        match self {
            Maker::Claude => "https://claude.com/product/claude-code",
            Maker::Codex => "https://developers.openai.com/codex/cli",
            Maker::Antigravity => "https://antigravity.google/docs/cli",
        }
    }
    /// What the app with the same account is called in the list of apps; the first one is what gets installed.
    pub fn apps(self) -> &'static [&'static str] {
        match self {
            Maker::Claude => &["Claude"],
            Maker::Codex => &["ChatGPT", "Codex"],
            Maker::Antigravity => &["Antigravity", "Antigravity IDE"],
        }
    }
    /// The app for the installer of Windows, and the page to get it from if that fails.
    fn app_package(self) -> (&'static str, &'static str) {
        match self {
            Maker::Claude => ("Anthropic.Claude", "https://claude.com/download"),
            Maker::Codex => ("OpenAI.ChatGPT", "https://chatgpt.com/download"),
            Maker::Antigravity => ("Google.Antigravity", "https://antigravity.google/download"),
        }
    }
    /// What the installer of Windows calls the program. The makers publish there themselves, and it checks what it fetches.
    fn package(self) -> &'static str {
        match self {
            Maker::Claude => "Anthropic.ClaudeCode",
            Maker::Codex => "OpenAI.Codex",
            Maker::Antigravity => "Google.AntigravityCLI",
        }
    }
}
/// How far one gets with an account.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Access {
    /// Not asked yet.
    #[default]
    Unknown,
    /// Its program is not on this computer.
    Missing,
    /// Windows is installing its program.
    Coming,
    SignedOut,
    /// Signed in, but there were no numbers this time.
    Silent,
    Open,
}

struct Kept {
    at: Instant,
    access: Access,
    plan: Option<Plan>,
}
/// What was said last. Whoever asks holds on to it, so that a program is never started twice at a time.
static KEPT: [Mutex<Option<Kept>>; 3] = [const { Mutex::new(None) }; 3];
/// Whose program is being installed.
static COMING: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
const PATIENCE: Duration = Duration::from_secs(40);

/// May take seconds. What was said less than `age` ago is not asked again.
pub fn read(m: Maker, age: Duration) -> (Access, Option<Plan>) {
    if COMING[m as usize].load(SeqCst) {
        return (Access::Coming, None);
    }
    let mut kept = KEPT[m as usize].lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = kept.as_ref().filter(|k| k.at.elapsed() < age) {
        return (k.access, k.plan.clone());
    }
    let (access, plan) = match find(m) {
        None => (Access::Missing, None),
        Some(exe) => match m {
            Maker::Claude => claude(&exe),
            Maker::Codex => codex(&exe),
            Maker::Antigravity => antigravity(&exe),
        },
    };
    // A bad moment does not make the last numbers wrong; they carry their own time.
    let plan = plan.or_else(|| kept.take().and_then(|k| k.plan).filter(|_| access == Access::Silent));
    *kept = Some(Kept { at: Instant::now(), access, plan: plan.clone() });
    (access, plan)
}


/// What was said last, however long ago that was. Nobody is asked.
pub fn last(m: Maker) -> (Access, Option<Plan>) {
    if COMING[m as usize].load(SeqCst) {
        return (Access::Coming, None);
    }
    let kept = KEPT[m as usize].lock().unwrap_or_else(|e| e.into_inner());
    kept.as_ref().map_or((Access::Unknown, None), |k| (k.access, k.plan.clone()))
}

/// Is there a program to ask?
pub fn here(m: Maker) -> bool {
    find(m).is_some()
}
pub fn coming(m: Maker) -> bool {
    COMING[m as usize].load(SeqCst)
}

/// Do whatever it takes to get at the limits: add the program that tells them, and let it sign in unless it shares
/// the account of its app already.
pub fn connect(m: Maker, link: &Link) {
    let link = link.clone();
    thread("connect", move || {
        if !here(m) {
            if !install(m, m.package(), &link) || !here(m) {
                open(m.site());
                return;
            }
            link.send(Msg::SignedIn);
        }
        let signed_out = read(m, Duration::ZERO).0 == Access::SignedOut;
        if let Some(Ok(mut p)) = find(m).filter(|_| signed_out).map(|exe| log_in(m, &exe)) {
            let _ = p.wait();
            forget(m);
        }
        link.send(Msg::SignedIn);
    });
}
/// Get the app itself. The user signs in there.
pub fn install_app(m: Maker, link: &Link) {
    let link = link.clone();
    thread("install", move || {
        let (package, page) = m.app_package();
        if !install(m, package, &link) {
            open(page);
        }
    });
}
/// Have Windows install something, unseen. It accepts nothing in the user's name: if there is a question, it fails.
fn install(m: Maker, package: &str, link: &Link) -> bool {
    let Some(winget) = on_path("winget", &paths()) else { return false };
    if COMING[m as usize].swap(true, SeqCst) {
        return true;
    }
    link.send(Msg::SignedIn);
    let mut c = command(&winget);
    c.args(["install", "--id", package, "--exact", "--source", "winget", "--silent", "--disable-interactivity"]);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0);
    let done = c.status().is_ok_and(|s| s.success());
    COMING[m as usize].store(false, SeqCst);
    forget(m);
    link.send(Msg::SignedIn);
    done
}
/// It opens the browser. Its own window has nothing to say unless that fails, so it waits on the taskbar.
fn log_in(m: Maker, exe: &Path) -> std::io::Result<Child> {
    let args = if m == Maker::Claude { "auth login" } else { "login" };
    let line = format!(r#"/d /c start "{}" /min /wait cmd.exe /d /s /c ""{}" {args}""#, m.program(), exe.display());
    command(Path::new("cmd.exe")).raw_arg(line).creation_flags(CREATE_NO_WINDOW.0).spawn()
}/// Ask anew next time.
fn forget(m: Maker) {
    *KEPT[m as usize].lock().unwrap_or_else(|e| e.into_inner()) = None;
}
pub fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    // Styled may have been started from a session of such a program, and a key would mean another account.
    for (k, _) in std::env::vars_os() {
        let name = k.to_string_lossy().to_uppercase();
        let session = name.starts_with("CLAUDE_CODE_") && !["CLAUDE_CODE_OAUTH_TOKEN", "CLAUDE_CODE_GIT_BASH_PATH"].contains(&name.as_str());
        if session || name == "CLAUDECODE" || name.starts_with("ANTHROPIC_") {
            c.env_remove(k);
        }
    }
    // Not in a folder that has instructions or settings of its own.
    let _ = std::fs::create_dir_all(data_dir());
    c.current_dir(data_dir());
    c
}

fn var(v: &str) -> PathBuf {
    std::env::var_os(v).map(PathBuf::from).unwrap_or_default()
}
fn paths() -> Vec<PathBuf> {
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default()
}
fn on_path(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter().filter(|d| d.is_absolute()).flat_map(|d| [d.join(format!("{name}.exe")), d.join(format!("{name}.cmd"))]).find(|p| p.is_file())
}
pub fn find(m: Maker) -> Option<PathBuf> {
    let name = match m {
        Maker::Claude => "claude",
        Maker::Codex => "codex",
        Maker::Antigravity => "agy",
    };
    let mut dirs = paths();
    // A program installed since Styled was started is not in its PATH yet.
    dirs.extend([var("USERPROFILE").join(r".local\bin"), var("APPDATA").join("npm"), var("LOCALAPPDATA").join(r"Microsoft\WinGet\Links")]);
    if m == Maker::Codex {
        dirs.push(var("LOCALAPPDATA").join(r"Programs\OpenAI\Codex\bin"));
    }
    if m == Maker::Antigravity {
        dirs.push(var("LOCALAPPDATA").join(r"agy\bin"));
    }
    on_path(name, &dirs).or_else(|| fetched(&var("LOCALAPPDATA").join(r"Microsoft\WinGet\Packages"), m)).or_else(|| {
        // The Claude app brings Claude Code along, in a folder for each version.
        let mut all = vec![];
        if m == Maker::Claude {
            within(&var("LOCALAPPDATA").join("Claude-Data"), 5, &mut all);
            within(&var("APPDATA").join(r"Claude\claude-code"), 3, &mut all);
        }
        all.into_iter().max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
    })
}
/// What the installer of Windows put into a folder of its own. Codex keeps the long name it was published under.
fn fetched(packages: &Path, m: Maker) -> Option<PathBuf> {
    let start = format!("{}_", m.package());
    let dir = std::fs::read_dir(packages).ok()?.flatten().find(|e| e.file_name().to_string_lossy().starts_with(&start))?.path();
    let names: &[&str] = match m {
        Maker::Claude => &["claude"],
        Maker::Codex => &["codex", "codex-x86_64-pc-windows-msvc", "codex-aarch64-pc-windows-msvc"],
        Maker::Antigravity => &["agy", "cli_windows_x64", "cli_windows_arm64"],
    };
    names.iter().find_map(|n| on_path(n, std::slice::from_ref(&dir)))
}/// Every `claude.exe` below `claude-code` in this folder, not deeper than that.
fn within(dir: &Path, deep: u32, out: &mut Vec<PathBuf>) {
    let ours = dir.components().any(|c| c.as_os_str() == "claude-code");
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            // Beside it is all else the app keeps, which is a lot.
            let way = ours || dir.ends_with("Claude-Data") || p.ends_with("claude-code");
            if deep > 0 && way {
                within(&p, deep - 1, out);
            }
        } else if ours && p.ends_with("claude.exe") {
            out.push(p);
        }
    }
}

/// Wait for a program, but not forever.
fn ended(p: &mut Child, time: Duration) -> bool {
    let since = Instant::now();
    while since.elapsed() < time {
        if !matches!(p.try_wait(), Ok(None)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let _ = p.kill();
    let _ = p.wait();
    false
}
pub fn said(exe: &Path, args: &[&str]) -> Option<String> {
    let mut p = command(exe).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    let mut out = p.stdout.take()?;
    let (tx, rx) = channel();
    // It could fill the pipe and wait for somebody to read.
    thread("answer", move || {
        let mut b = vec![];
        let _ = out.read_to_end(&mut b);
        let _ = tx.send(String::from_utf8_lossy(&b).into_owned());
    });
    ended(&mut p, PATIENCE).then(|| rx.recv_timeout(Duration::from_secs(2)).ok()).flatten()
}

/// The command `/usage` costs nothing: it is answered without a model.
fn claude(exe: &Path) -> (Access, Option<Plan>) {
    let args = ["-p", "/usage", "--output-format", "json", "--no-session-persistence", "--safe-mode"];
    let at = now();
    if let Some(p) = said(exe, &args).and_then(|t| usage::claude_says(&t, at, to_local(at) - at)) {
        return (Access::Open, Some(p));
    }
    let out = said(exe, &["auth", "status"]).is_some_and(|t| usage::signed_out(&t));
    (if out { Access::SignedOut } else { Access::Silent }, None)
}

/// Google lets other programs run this one, but does not want it asked all the time. So this happens only while somebody
/// looks at the limits; see `jobs::limits`.
fn antigravity(exe: &Path) -> (Access, Option<Plan>) {
    let status = command(exe).args(["login", "--status"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn();
    let code = status.ok().and_then(|mut p| ended(&mut p, PATIENCE).then(|| p.wait().ok()?.code()).flatten());
    if code == Some(1) {
        return (Access::SignedOut, None);
    }
    let Some(text) = said(exe, &["usage", "--json"]) else { return (Access::Silent, None) };
    let plan = usage::antigravity_says(&text, now());
    // Kept on this computer only, so that somebody can find out what it means.
    let odd = data_dir().join("antigravity-answer.txt");
    match &plan {
        Some(_) => drop(std::fs::remove_file(odd)),
        None => drop(std::fs::write(odd, text)),
    }
    (if plan.is_some() { Access::Open } else { Access::Silent }, plan)
}

/// Codex answers questions on its standard input, one JSON object per line.
fn codex(exe: &Path) -> (Access, Option<Plan>) {
    let silent = (Access::Silent, None);
    let Ok(mut p) = command(exe).arg("app-server").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn() else { return silent };
    let (Some(mut to), Some(from)) = (p.stdin.take(), p.stdout.take()) else { return silent };
    let (tx, rx) = channel();
    thread("answer", move || {
        for l in BufReader::new(from).lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    let mut ask = |v: serde_json::Value| writeln!(to, "{v}").and_then(|_| to.flush()).is_ok();
    let mut got = silent;
    let since = Instant::now();
    if ask(serde_json::json!({"method": "initialize", "id": 0, "params": {"clientInfo": {"name": "styled", "title": "Styled", "version": env!("CARGO_PKG_VERSION")}}})) {
        while let Ok(l) = rx.recv_timeout(PATIENCE.saturating_sub(since.elapsed())) {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) else { continue };
            // Requests of its own have a method; answers have none.
            if v.get("method").is_some() {
                continue;
            }
            match v.get("id").and_then(|i| i.as_i64()) {
                Some(0) => {
                    if !ask(serde_json::json!({"method": "initialized", "params": {}})) || !ask(serde_json::json!({"method": "account/read", "id": 1, "params": {"refreshToken": false}})) {
                        break;
                    }
                }
                Some(1) => {
                    if v.pointer("/result/account").is_some_and(|a| a.is_null()) {
                        got.0 = Access::SignedOut;
                        break;
                    }
                    if !ask(serde_json::json!({"method": "account/rateLimits/read", "id": 2})) {
                        break;
                    }
                }
                Some(2) => {
                    if let Some(plan) = usage::codex_says(&v, now()) {
                        got = (Access::Open, Some(plan));
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    // It ends when nobody can ask it anything any more.
    drop(to);
    ended(&mut p, Duration::from_secs(3));
    got
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Stand-ins, so that neither program has to be here.
    fn program(name: &str, script: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("styled-accounts-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.ps1"), script).unwrap();
        let cmd = dir.join("p.cmd");
        std::fs::write(&cmd, "@powershell -NoProfile -ExecutionPolicy Bypass -File \"%~dp0p.ps1\" %*\r\n").unwrap();
        cmd
    }
    fn gone(p: &Path) {
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }
    #[test]
    fn asks_codex() {
        let answer = |account: &str| {
            format!(
                r#"while ($l = [Console]::In.ReadLine()) {{ $m = $l | ConvertFrom-Json
                '{{"method":"some/news","params":{{}}}}'
                if ($m.method -eq 'initialize') {{ '{{"id":0,"result":{{}}}}' }}
                if ($m.method -eq 'account/read') {{ '{{"id":1,"result":{{"account":{account},"requiresOpenaiAuth":true}}}}' }}
                if ($m.method -eq 'account/rateLimits/read') {{ '{{"id":2,"result":{{"rateLimits":{{"primary":{{"usedPercent":25,"windowDurationMins":300,"resetsAt":1730947200}},"secondary":null}}}}}}' }} }}"#
            )
        };
        let p = program("in", &answer(r#"{"type":"chatgpt"}"#));
        let (access, plan) = codex(&p);
        assert_eq!((access, plan.unwrap().windows[0].used), (Access::Open, 25.0));
        gone(&p);
        let p = program("out", &answer("null"));
        assert_eq!(codex(&p), (Access::SignedOut, None));
        gone(&p);
    }
    #[test]
    fn asks_claude() {
        let p = program("claude", r#"if ($args[0] -eq 'auth') { '{"loggedIn": false}' } else { '{"result":"Usage: 0 input"}' }"#);
        assert_eq!(claude(&p), (Access::SignedOut, None));
        gone(&p);
        assert_eq!(claude(Path::new(r"C:\nowhere\claude.exe")), (Access::Silent, None));
    }
    #[test]
    fn asks_antigravity() {
        let p = program("agy-out", "exit 1");
        assert_eq!(antigravity(&p), (Access::SignedOut, None));
        gone(&p);
        let p = program("agy-in", r#"if ($args[0] -eq 'usage') { '{"quota":{"gemini-weekly":{"remaining_fraction":0.9,"reset_in_seconds":60}}}' }"#);
        let (access, plan) = antigravity(&p);
        assert_eq!((access, plan.unwrap().windows.len()), (Access::Open, 1));
        gone(&p);
    }
    #[test]
    fn finds_what_windows_fetched() {
        let root = std::env::temp_dir().join(format!("styled-fetched-{}", std::process::id()));
        assert_eq!(fetched(&root, Maker::Codex), None);
        let dir = root.join("OpenAI.Codex_Microsoft.Winget.Source_8wekyb3d8bbwe");
        for d in [dir.clone(), root.join("OpenAI.CodexOther_x")] {
            std::fs::create_dir_all(d).unwrap();
        }
        let exe = dir.join("codex-x86_64-pc-windows-msvc.exe");
        std::fs::write(&exe, "").unwrap();
        assert_eq!((fetched(&root, Maker::Codex), fetched(&root, Maker::Claude)), (Some(exe), None));
        std::fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn finds_the_program_that_an_app_brings_along() {
        let root = std::env::temp_dir().join(format!("styled-find-{}", std::process::id())).join("Claude-Data");
        for d in [r"claude_x\claude-code\2.1.0\abc", r"claude_x\Cache\claude.exe-not"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let exe = root.join(r"claude_x\claude-code\2.1.0\abc\claude.exe");
        std::fs::write(&exe, "").unwrap();
        std::fs::write(root.join(r"claude_x\claude.exe"), "").unwrap();
        let mut all = vec![];
        within(&root, 5, &mut all);
        assert_eq!(all, [exe], "the app itself is another program");
        std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
    }
}
