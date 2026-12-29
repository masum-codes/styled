#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod accounts;
mod acts;
mod app;
mod arrange;
mod before;
mod board;
mod clips;
mod cursor;
mod desk;
mod dictate;
mod drop;
mod explorer;
mod frame;
mod guard;
mod icons;
mod input;
mod install;
mod jobs;
mod layout;
mod overlay;
mod pick;
mod render;
mod runbox;
mod rest;
mod search;
mod setstyle;
mod setup;
mod state;
mod surface;
mod take;
mod tongue;
mod topbar;
mod ui;
mod uia;
mod update;
mod views;
mod looks;
mod mate;
mod wall;
mod win;

use styled_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::*;

const HELP: &str = "styled [option]
  (nothing)     start, or open the settings of the running copy; if another copy is installed,
                ask whether to update or remove it
  --try         start beside the Windows taskbar: nothing is hidden, no keys are taken
  --login       the same as nothing, but if Styled was switched off it stays off; this is how Windows starts it
  --quit        end the running copy
  --files       the file explorer, at a path if one follows
  --properties  the properties of the paths that follow
  --restore     bring the Windows taskbar back
  --install     copy to your programs, with a shortcut
  --uninstall   remove that copy
  --version";

/// How long to wait for Explorer where there is nothing else to do.
const PATIENCE: Duration = Duration::from_secs(2);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", |s| s.as_str());
    let first = arg(0);
    if matches!(first, "--render" | "--help" | "-h" | "/?" | "--version") {
        // A program without a console can still write to the one it was started from.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let end = |r: windows::core::Result<()>| {
        if let Err(e) = r {
            install::failed(&e);
            std::process::exit(1);
        }
    };
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    speak(&config());
    let go = std::env::var_os(install::GO).is_some();
    // Not for the programs that are started from here. There is no other thread yet that could be reading it.
    unsafe { std::env::remove_var(install::GO) };
    let _ = styled_platform::going::SHOW.set(explorer::show_going);
    match first {
        "" if !go && install::asked() => {}
        // Whoever opens it by hand wants to see it, even if it was switched off.
        "" | "--try" | "--login" => {
            if first == "--login" || cfg!(debug_assertions) {
                taskbar::look_early();
            }
            before::take_over(first == "--try");
            run(first == "--try", !go && first != "--login")
        }
        "--render" => {
            if let Err(e) = render::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--guard" => guard::detach(arg(1).parse().unwrap_or(0)),
        "--watch" => guard::watch(arg(1).parse().unwrap_or(0)),
        wall::MOVING => {
            let _ = wall::run(arg(1).parse().unwrap_or(0), arg(2));
        }
        mate::STANDS => mate::run(arg(1).parse().unwrap_or(0), arg(2).parse().unwrap_or(styled_core::config::Mate::USUAL), arg(3), arg(4)),
        taskbar::PLACE => taskbar::place(&args[1..]),
        "--handover" => update::hand_over(arg(1).parse().unwrap_or(0), arg(2), &args[3.min(args.len())..]),
        styled_platform::context::SERVE => styled_platform::context::serve(explorer::show_props, explorer::reveal),
        explorer::FILES | explorer::CHOOSE | explorer::PROPS | explorer::GOING => end(explorer::run(args[1..].to_vec(), first)),
        explorer::PIN => {
            let (tx, rx) = std::sync::mpsc::channel();
            let (path, on) = (arg(2).to_string(), arg(1) == "on");
            styled_platform::folder::apart("pin", move || {
                let _ = tx.send(styled_platform::folder::pin(&path, on));
            });
            let done = rx.recv_timeout(Duration::from_secs(20)).unwrap_or(false);
            std::process::exit(!done as i32)
        }
        "--restore" => {
            cursor::give_back();
            styled_platform::wins::stir_all();
            taskbar::restore()
        }
        "--quit" => {
            // Come back only when it is gone, so that whatever follows can start a new one.
            if let Some(pid) = win::call(win::Call::Quit) {
                guard::ended(pid, Duration::from_secs(10));
            }
        }
        "--install" => end(install::install()),
        "--uninstall" => install::uninstall(),
        #[cfg(debug_assertions)]
        "--setup" => setup::sample(arg(1)),
        "--claude-statusline" => install::claude_line(),
        "--version" => println!("{} {}", styled_core::APP, env!("CARGO_PKG_VERSION")),
        "--help" | "-h" | "/?" => println!("{HELP}"),
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            std::process::exit(2);
        }
    }
}

fn config() -> styled_core::config::Config {
    styled_core::config::Config::load(&app::file("config.toml"))
}
/// In the language of the settings.
pub fn speak(c: &styled_core::config::Config) {
    tongue::speak(c, util::system_look().polish);
}

fn run(trial: bool, by_hand: bool) {
    let since = Instant::now();
    while !guard::alone() {
        // The other copy may be about to end. Then this one takes its place.
        match win::call(win::Call::Show) {
            Some(pid) if !guard::ended(pid, Duration::from_millis(1500)) => return,
            _ if since.elapsed() > Duration::from_secs(5) => return,
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let var = |k: &str| std::env::var(k).ok();
    let screens = var("STYLED_SCREEN").map_or(0, |s| s.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).filter(|n| *n < 32).fold(0, |bits, n| bits | 1 << n));
    if !config().general.on {
        if !trial {
            taskbar::give_back(PATIENCE);
        }
        if !by_hand {
            speak(&config());
            match rest::wait() {
                Ok(true) => {}
                Ok(false) => return,
                Err(e) => return install::failed(&e),
            }
        }
        let mut c = config();
        c.general.on = true;
        let _ = c.save(&app::file("config.toml"));
    }
    let how = app::Run { trial, hands_off: var("STYLED_TEST").is_some() && !desk::tried(), screens };
    if !trial {
        // A copy that did not end properly may have left the taskbar hidden.
        taskbar::give_back(PATIENCE);
        guard::start();
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", styled_core::APP, env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join("crash.txt"), text);
        before(p);
    }));
    match std::panic::catch_unwind(|| app::start(how)) {
        // Switched off: a new process that holds nothing of all this waits by the clock.
        Ok(Ok(())) if !config().general.on => {
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe).args(trial.then_some("--try")).env(install::GO, "1").spawn();
            }
        }
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            taskbar::give_back(PATIENCE);
            install::failed(&e);
            std::process::exit(1);
        }
        Err(_) => {
            taskbar::give_back(PATIENCE);
            std::process::exit(guard::PANIC as i32);
        }
    }
}
