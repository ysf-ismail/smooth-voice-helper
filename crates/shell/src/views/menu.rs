//! Right-click menus.
use smooth_platform::mic::Level;
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use std::rc::Rc;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';

/// What a menu asks, if it does.
pub fn question(st: &State, m: &Menu) -> Option<String> {
    Some(match m {
        Menu::Uninstall(id) => removes(st, id),
        Menu::End(id) => tr("End {}?").replace("{}", &st.app_name(id)),
        Menu::Tray(_) => tr("End this program?").into(),
        Menu::Leave(s) => match s {
            Session::Restart => tr("Restart now?"),
            Session::SignOut => tr("Sign out now?"),
            Session::ShutDown => tr("Shut down now?"),
            Session::Lock | Session::Sleep => return None,
        }
        .into(),
        _ => return None,
    })
}
/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
fn removes(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
/// The cards and the icons away from the desktop, or back.
fn clear(st: &State) -> Option<Item> {
    let gone = st.cfg.looks.clear;
    let (glyph, label) = if gone { (g::SCREEN, tr("Show the cards and the icons")) } else { (g::HIDE, tr("Hide the cards and the icons")) };
    Some(Item { glyph, label: label.into(), act: Act::DeskClear(!gone), bad: false })
}
fn items(st: &State, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    // The question comes first, right under the pointer, so a second click hits nothing.
    let sure = |yes: Option<Item>| {
        let label = question(st, m).unwrap_or_default();
        vec![Some(Item { glyph: QUESTION, label, act: Act::None, bad: false }), None, yes, i(g::CLOSE, tr("Cancel"), Act::None)]
    };
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let open = t.is_some_and(|t| !t.windows.is_empty());
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if t.is_some_and(|t| t.windows.len() > 1) {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                let many = t.is_some_and(|t| t.windows.len() > 1);
                v.push(i(g::CLOSE, if many { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task…"), Act::Open(What::Menu(Menu::End(id.clone())))));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => sure(bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone()))),
        Menu::End(id) => sure(bad(g::STOP, tr("End task"), Act::EndTask(id.clone()))),
        Menu::Tray(pid) => sure(bad(g::STOP, tr("End task"), Act::EndProcess(*pid))),
        Menu::Leave(s) => sure(match s {
            Session::Lock => i(g::LOCK, tr("Lock"), Act::Session(*s)),
            Session::Sleep => i(g::MOON, tr("Sleep"), Act::Session(*s)),
            Session::SignOut => bad(g::SIGN_OUT, tr("Sign out"), Act::Session(*s)),
            Session::Restart => bad(g::RESTART, tr("Restart"), Act::Session(*s)),
            Session::ShutDown => bad(g::POWER, tr("Shut down"), Act::Session(*s)),
        }),
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            // One click for whoever wants to talk now, also while it does not wait for its name.
            let mut v = vec![i(g::MIC, tr("Talk now"), Act::Talk)];
            if st.update.newer().is_some() {
                v.extend([i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None]);
            }
            v.push(i(g::SEARCH, tr("Ask"), Act::Open(What::Ask)));
            if smooth_platform::voice::can_wake() {
                let on = st.cfg.search.wake;
                let says = if on { tr("Stop listening for “{}”") } else { tr("Listen for “{}”") }.replace("{}", smooth_core::who::wake());
                v.push(i(if on { g::MIC_OFF } else { g::MIC }, &says, Act::Set(Rc::new(|c| c.search.wake ^= true))));
            }
            v.push(clear(st));
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Power => {
            let leave = |s| Act::Open(What::Menu(Menu::Leave(s)));
            vec![
                i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
                i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
                i(g::SIGN_OUT, tr("Sign out"), leave(Session::SignOut)),
                None,
                i(g::RESTART, tr("Restart"), leave(Session::Restart)),
                i(g::POWER, tr("Shut down"), leave(Session::ShutDown)),
            ]
        }
        Menu::Desk => {
            let mut v = vec![clear(st)];
            if st.cfg.looks.down > 0 {
                v.push(i(g::UP, tr("Move the cards back up"), Act::Set(Rc::new(|c| c.looks.down = 0))));
            }
            v.push(i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Look))));
            v
        }
        Menu::Mic => {
            let Some(call) = &st.call else { return vec![] };
            let minutes = call.since.elapsed().as_secs() / 60;
            let time = if minutes == 0 { tr("just now").to_string() } else { tr("{} min").replace("{}", &minutes.to_string()) };
            let muted = call.level == Level::Muted;
            let is = match call.level {
                Level::Talking => tr("You are talking"),
                Level::Quiet => tr("Open, and quiet"),
                Level::Muted => tr("Muted"),
            };
            let says = |t: String| i(QUESTION, &t, Act::None);
            vec![
                says(format!("{}, {time}", crate::call::name(&call.program))),
                says(is.into()),
                None,
                i(if muted { g::MIC } else { g::MIC_OFF }, if muted { tr("Unmute microphone") } else { tr("Mute microphone") }, Act::MicMute(!muted)),
                says(tr("In Windows, for every program").into()),
            ]
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, m: &Menu) -> (f32, f32) {
    let v = items(st, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        ui.p.icon(i.glyph, q.cut_left(16.0), 14.0, if i.bad { c.bad } else { c.dim });
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
