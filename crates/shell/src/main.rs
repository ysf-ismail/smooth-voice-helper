#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod acts;
mod aloud;
mod app;
mod away;
mod call;
mod depth;
mod downloads;
mod clips;
mod desk;
mod drop;
mod guard;
mod hear;
mod icons;
mod input;
mod install;
mod jobs;
mod layout;
mod look;
mod looks;
mod outside;
mod orb;
mod overlay;
mod pick;
mod pilot;
mod planner;
mod remind;
mod render;
mod replies;
mod row;
mod search;
mod state;
mod turns;
mod surface;
mod take;
mod todo;
mod ui;
mod uia;
mod update;
mod views;
mod whatsapp;
mod win;

use smooth_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::*;

const HELP: &str = "smooth [option]
  (nothing)     start, or open the settings of the running copy
  --try         start beside the Windows taskbar: nothing is hidden, no keys are taken
  --quit        end the running copy
  --switch      end the running copy, or start one if there is none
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
    smooth_core::i18n::set_polish(util::system_look().polish);
    match first {
        "" | "--try" => run(first == "--try", true),
        "--render" => {
            if let Err(e) = render::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--guard" => guard::detach(arg(1).parse().unwrap_or(0)),
        "--watch" => guard::watch(arg(1).parse().unwrap_or(0)),
        // Listens for the Ask panel, and only as long as that is open.
        "--listen" => smooth_platform::voice::child(None),
        taskbar::PLACE => taskbar::place(&args[1..]),
        "--restore" => taskbar::restore(),
        // Comes back only when it is gone, so that whatever follows can start a new one.
        "--quit" => guard::quit(),
        // One shortcut for both ways: to the taskbar of Windows and back to this one.
        // Pressed again while it is just coming up, it was not meant to go away again.
        "--switch" if guard::running() => {
            if !guard::young() {
                guard::quit();
            }
        }
        "--switch" => run(false, false),
        "--install" => end(install::install()),
        "--uninstall" => end(install::uninstall()),
        "--claude-statusline" => install::claude_line(),
        // For our own remove.ps1: Claude gets back the line it had.
        "--claude-undo" => std::process::exit(install::claude_undo().is_err() as i32),
        "--version" => println!("{} {}", smooth_core::APP, env!("CARGO_PKG_VERSION")),
        "--help" | "-h" | "/?" => println!("{HELP}"),
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            std::process::exit(2);
        }
    }
}

/// `show`: open the settings of the copy that is there already.
fn run(trial: bool, show: bool) {
    let since = Instant::now();
    while !guard::alone() {
        if !show {
            return;
        }
        // The other copy may be about to end. Then this one takes its place.
        match win::call(win::Call::Show) {
            Some(pid) if !guard::ended(pid, Duration::from_millis(1500)) => return,
            _ if since.elapsed() > Duration::from_secs(5) => return,
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    guard::born();
    let var = |k: &str| std::env::var(k).ok();
    let screens = var("SMOOTH_SCREEN").map_or(0, |s| s.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).filter(|n| *n < 32).fold(0, |bits, n| bits | 1 << n));
    let hands_off = var("SMOOTH_TEST").is_some();
    let aside = var("SMOOTH_ASIDE").filter(|_| hands_off && trial).and_then(|s| s.parse().ok()).unwrap_or(0);
    let how = app::Run { trial, hands_off, screens, aside };
    // What the hand does is answered first, whatever else the computer is busy with.
    unsafe {
        use windows::Win32::System::Threading::*;
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
    }
    if !trial {
        // A copy that did not end properly may have left the taskbar hidden.
        taskbar::give_back(PATIENCE);
        guard::start();
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", smooth_core::APP, env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join("crash.txt"), text);
        before(p);
    }));
    match std::panic::catch_unwind(|| app::start(how)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            taskbar::give_back(PATIENCE);
            install::failed(&e);
            std::process::exit(1);
        }
        Err(_) => {
            let _ = std::panic::catch_unwind(|| {
                smooth_platform::pilot::stop();
                smooth_platform::voice::stand_down();
                smooth_platform::voice::stop();
            });
            taskbar::give_back(PATIENCE);
            std::process::exit(guard::PANIC as i32);
        }
    }
}
