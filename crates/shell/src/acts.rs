//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::outside::Out;
use crate::overlay::{grows_from, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::deed::{self, On, Radio};
use smooth_core::brain::By;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::line::Kind;
use smooth_core::place::{Area, Move};
use smooth_core::removal::Remove;
use smooth_core::speech::What as Aloud;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, who, Rect};
use smooth_platform::{apps, audio, clipboard, keys, media, net, notify, player, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};

pub mod check;
pub mod claude;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Card(t) => {
                self.st.card = t;
                self.dirty |= topic::PILL;
            }
            Act::DeskClear(on) => {
                self.set(|c| c.looks.clear = on);
                if on {
                    self.say(tr("The desktop is empty now"), tr("Right-click the line in the bottom right corner to bring everything back"));
                }
            }
            Act::MicMute(on) => {
                self.close_menu();
                if let Some(m) = &self.mic {
                    m.mute(on);
                }
            }
            Act::DownloadHide => {
                self.st.put_away = self.st.downloads.iter().map(|d| d.name.clone()).collect();
                self.dirty |= topic::PILL;
            }
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.shown.panel.as_ref().is_some_and(|p| grows_from(&self.st, p.monitor, &p.what) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = matches!(w, What::Widget(smooth_core::config::Island::Apps)).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),
            Act::Look(card) => {
                self.close(true);
                self.looks_show(card);
            }
            Act::ChoosePhotos => {
                let link = self.link.clone();
                smooth_platform::util::thread("folder", move || {
                    if let Some(folder) = crate::pick::folder() {
                        link.send(crate::jobs::Msg::PhotoFolder(folder));
                    }
                });
            }
            Act::Desktop => {
                self.close(false);
                keys::show_desktop()
            }

            Act::App(id) => self.app(&id),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Show(id) => self.show(&id),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id) {
                    wins::close(h);
                }
            }
            Act::AskClose(id) => {
                for h in self.windows_of(&id) {
                    wins::quit(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                // Clicked in the switcher: letting go of Alt must not go anywhere else afterwards.
                if !self.st.switch.is_empty() {
                    self.end_switch();
                }
                self.close(false);
                wins::activate(h);
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                // Whoever takes hold of the player does not want a song that is still being looked for.
                player::stop();
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                self.out(Out::Media(c));
            }
            Act::Timer(s) => {
                self.timer(s, false);
                self.speak(Aloud::Timer(s));
            }
            Act::Do(v) => {
                let idle = self.st.track.is_none();
                let elsewhere = !self.st.track.as_ref().is_some_and(|t| in_spotify(&t.app));
                let comes = v.iter().any(|a| matches!(a, Act::Show(_) | Act::Window(_) | Act::Url(_) | Act::Play(..)) || matches!(a, Act::Arrange(m) if to_front(m)) || idle && matches!(a, Act::Playing(true)) || elsewhere && matches!(a, Act::ResumeSpotify));
                // Where something is to come up, the keyboard is not handed back first. Who had it stays known until the end,
                // for the case that nothing comes.
                let before = self.before;
                let says = self.claude_says();
                let said = self.row.line.last();
                self.close(!comes);
                if comes {
                    self.before = before;
                }
                if calls_off(&v) {
                    player::stop();
                }
                self.speak_once();
                for a in v {
                    self.act(a, at);
                }
                self.before = 0;
                let quiet = self.row.line.last() == said;
                self.spoke_once(says.as_deref().filter(|_| quiet));
                // Only now, when it is done. What was done may have had something to say itself, and that is certain.
                if let Some(s) = says.filter(|_| self.row.line.last() == said) {
                    self.say(who::wake(), &s);
                }
            }
            Act::Playing(on) => match &self.st.track {
                Some(t) if t.playing != on => self.act(Act::Media(media::Cmd::Toggle), at),
                None if on => self.act(Act::Url("spotify:".into()), at),
                _ => {}
            },
            Act::ResumeSpotify => match &self.st.track {
                Some(t) if in_spotify(&t.app) => {
                    if !t.playing {
                        self.act(Act::Media(media::Cmd::Toggle), at);
                    }
                }
                _ => self.act(Act::Url("spotify:".into()), at),
            },
            Act::Volume(v) => {
                let x = f32::from(v) / 100.0;
                (self.st.sound.volume, self.st.sound.muted) = (x, v == 0);
                self.out(Out::Audio(audio::Cmd::Volume(x)));
                self.volume_shown();
            }
            Act::Louder(by) => {
                let muted = self.st.sound.muted;
                self.volume(by);
                // A step of the volume ends mute by itself. Turning a muted laptop down must not.
                if by < 0 && muted {
                    self.act(Act::Muted(true), at);
                }
            }
            Act::Muted(on) => {
                self.st.sound.muted = on;
                self.out(Out::Audio(audio::Cmd::Muted(on)));
                self.volume_shown();
            }
            // Automatic checks play nothing.
            Act::Play(song, on) if !self.run.hands_off => {
                self.expect();
                self.close(false);
                match on {
                    On::Spotify => player::spotify(&song, deed::songs(&song)),
                    _ => player::youtube(&song, &self.st.cfg.search.browser),
                }
            }
            Act::Play(..) => {}
            Act::Replay => match &mut self.st.track {
                Some(t) if t.can_seek => {
                    let paused = !t.playing;
                    (t.position, t.at) = (0.0, Instant::now());
                    self.dirty |= topic::MEDIA;
                    self.act(Act::Media(media::Cmd::Seek(0.0)), at);
                    if paused {
                        self.act(Act::Media(media::Cmd::Toggle), at);
                    }
                }
                Some(t) => {
                    let title = t.title.clone();
                    self.say(tr("That did not work"), &title)
                }
                None => self.say(tr("Nothing is playing"), ""),
            },
            Act::Bright(v) => self.brightness(power::Cmd::Own(f32::from(v) / 100.0)),
            Act::Brighter(by) => self.brightness(power::Cmd::OwnStep(by as f32 / 100.0)),
            Act::RadioOn(k) => self.radio(k, true, true),
            Act::RadioOff(k) => self.radio(k, false, true),
            Act::Yes => self.say_yes(),
            Act::Missed(open) => self.missed_list(open),
            Act::MoreTime(s) => {
                if let Some(t) = &mut self.st.timer {
                    t.more(s);
                    self.timer_changed();
                    self.speak(Aloud::MoreTime(s));
                } else {
                    self.say(tr("No timer is running"), "");
                }
            }
            Act::Remind(text, when, wake) => self.remind(text, when, wake),
            Act::ReminderGone(id) | Act::ReminderSeen(id) => self.reminder_gone(id),
            Act::Todo(text, day) => {
                self.st.todos.push(Todo { text: text.clone(), done: false, day });
                self.todos_changed();
                self.say(tr("Added to your to-dos"), &text);
                self.speak(Aloud::Todo);
            }
            Act::Talk => match talk(self.panel() == Some(&What::Ask), self.ears.turn.is_some()) {
                Talk::Open => {
                    // He asks for it, so it does not matter who else has the microphone.
                    self.ears.insist = true;
                    self.open(What::Ask, Some(at.monitor), None);
                    self.ears.insist = false;
                }
                Talk::Close => self.close(true),
                Talk::Listen => {
                    self.st.by = By::Hand;
                    self.listen()
                }
            },
            Act::Shot(Area::Choose) => self.act(Act::Url("ms-screenclip:".into()), at),
            Act::Shot(area) => self.shoot(area),
            Act::Arrange(m) => {
                // As one of several in `Do`, which has closed the panel already and knows who had the keyboard.
                let (alone, before, comes) = (self.panel().is_some(), self.before, to_front(&m));
                self.close(!comes);
                if alone && comes {
                    self.before = before;
                }
                self.arrange(&m);
                if alone {
                    self.before = 0;
                }
            }
            Act::Memory(open) => self.memory(open),
            Act::TryVoice => self.try_voice(),
            Act::AskHere(said) => self.ask_here(&said, false),
            Act::Planner(on, changes, names) => self.planner_write(on, changes, names),
            // By hand or by voice: what loses something is asked about first.
            Act::Planned(e) if e.asks => self.ask_yes(vec![Act::Planned(e)]),
            Act::Planned(e) => self.planner_edit(e),
            Act::WhatsApp(n) => self.ask_yes(vec![Act::WhatsApp(n)]),
            Act::Work(job) => {
                self.close(true);
                self.work(job)
            }
            Act::WorkStop(id) => self.work_stop(id),
            Act::WorkSeen(id) => self.work_seen(id),
            Act::Pilot(w) => self.fly(w),
            // Only `say_yes` answers with a yes, and only to what stands there.
            Act::PilotYes(_) => {}
            Act::PilotNo => self.pilot_no(),
            Act::PilotSays(t) => self.pilot_says(t),
            Act::PilotGo => self.pilot_go(),
            Act::PilotStop => self.pilot_stop(),
            Act::Tell(chat, words) => {
                self.close(true);
                self.tell(chat, words)
            }
            Act::Keep(fact) => {
                self.close(true);
                self.keep_fact(&fact)
            }
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                    self.timer_changed();
                } else {
                    self.say(tr("No timer is running"), "");
                }
            }
            Act::TimerStop => {
                if self.st.timer.take().is_none() {
                    self.say(tr("No timer is running"), "");
                }
                self.timer_changed();
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                    // As it is now is how the user knows it. Only what changes after this is new work.
                    if let (smooth_core::stash::StashKind::Image(p), Some(was)) = (&i.kind, &mut i.picture) {
                        if let Ok(m) = std::fs::metadata(p) {
                            was.bytes = m.len();
                        }
                    }
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                self.keep_work();
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::Claude => {
                let mut all = self.st.wins.iter().filter(|w| is_claude(w));
                let found = all.clone().find(|w| w.title == "Claude").or_else(|| all.next());
                let to = found.map_or(Act::Url("claude://".into()), |w| Act::Window(w.hwnd));
                self.act(to, at);
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                self.row.line.without(|s| s.what.to == To::Thread(id.clone()));
                self.dirty |= topic::NOTES;
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                let _ = self.to.notes.send(notify::Cmd::Clear);
                self.st.notes.clear();
                self.row.line.without(|s| s.kind == Kind::Other);
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.note_done(&h);
                    self.act(h.act, at);
                }
            }

            Act::Listen if self.ears.turn.is_some() => self.hush(),
            Act::Listen if self.st.ear == Ear::NoMic => self.act(Act::Url("ms-settings:privacy-microphone".into()), at),
            Act::Listen => {
                self.st.by = By::Hand;
                self.listen()
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => self.radio(Radio::Wifi, on, false),
            Act::Bluetooth(on) => self.radio(Radio::Bluetooth, on, false),
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    self.out(Out::Net(net::Cmd::Connect(ssid, None)));
                }
            }
            Act::Disconnect => self.out(Out::Net(net::Cmd::Disconnect)),
            Act::Network(ssid) => {
                let open = self.st.wifi_open.as_ref() != Some(&ssid);
                if self.st.field == Some(Field::WifiPassword) {
                    self.set_field(None);
                }
                self.forget_password();
                if open {
                    // One that is new and locked cannot be joined without its password: ask for it at once.
                    let ask = self.st.net.networks.iter().any(|w| w.ssid == ssid && w.secure && !w.known);
                    self.st.wifi_open = Some(ssid.clone());
                    if ask {
                        self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                        self.st.wifi_ask = Some(ssid);
                        self.set_field(Some(Field::WifiPassword));
                    }
                }
                self.dirty |= topic::VIEW;
            }
            Act::AutoJoin(profile, on) => {
                // Shown at once; the next look at the networks says what Windows made of it.
                if let Some(w) = self.st.net.networks.iter_mut().find(|w| w.known && w.profile == profile) {
                    w.auto = on;
                }
                self.dirty |= topic::VIEW;
                self.out(Out::Net(net::Cmd::Auto(profile, on)));
            }
            Act::Forget(profile) => {
                self.st.wifi_open = None;
                self.dirty |= topic::VIEW;
                self.out(Out::Net(net::Cmd::Forget(profile)));
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                self.out(Out::Audio(audio::Cmd::Device(id)));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                self.out(Out::Audio(audio::Cmd::ToggleMute));
                self.dirty |= topic::SOUND;
            }
            Act::NextKeyboard => {
                keys::next_language();
                self.later(Tick::Keyboard, 150);
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                self.out(Out::Audio(audio::Cmd::SessionMute(exe, on)));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                power::set_mode(m);
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                power::set_plan(id);
                self.st.plans = power::plans();
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                self.out(Out::Open(u));
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    // Of an answer that is many lines long the first words are enough.
                    self.say(tr("Copied"), &t.lines().find(|l| !l.trim().is_empty()).unwrap_or(&t).to_string());
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::ClaudeSetup => {
                match crate::install::claude_setup() {
                    Ok(()) => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Err(e) => self.say(tr("That did not work"), &e),
                }
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::Update => {
                if self.st.update.newer().is_some() && !self.st.update.busy() {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str) -> Vec<isize> {
        self.st.tasks.iter().find(|t| t.id == id).map(|t| t.windows.clone()).unwrap_or_default()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str) {
        let w = self.windows_of(id);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// The wheel over an app: its windows one after the other.
    pub fn turn_windows(&mut self, id: &str, delta: i32) {
        let way = self.leaf.turn(delta, Instant::now());
        let front = Some(self.st.active).filter(|a| !self.st.wins.iter().any(|w| w.hwnd == *a && w.minimized));
        let to = if way == 0 { None } else { smooth_core::tasks::turn_to(&self.windows_of(id), front, way < 0) };
        if let Some(w) = to {
            // The pictures of its windows would lie over it.
            self.hide_tip();
            self.close(false);
            self.poke(id, Poke::Hop(STEP));
            wins::activate(w);
        }
    }
    /// Somebody asked for it, or for something it said: bring it forward. Unlike a click on its icon, this never puts it
    /// away.
    fn show(&mut self, id: &str) {
        let Some(w) = smooth_core::tasks::to_show(&self.windows_of(id), self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.timer_changed();
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    /// It was started, stopped or changed: that is on the disk at once, for the case that the bar ends without a word.
    pub fn timer_changed(&mut self) {
        self.keep_timer();
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        // A reminder may have waited for the end of the quiet time.
        self.alarm();
    }
    /// The screen of the laptop itself. What has become of it is said when the answer is there.
    fn brightness(&mut self, c: power::Cmd) {
        if !self.run.hands_off {
            // Two in a row are answered once, when the second one is carried out.
            self.bright = Some(self.bright.unwrap_or(0).max(power::own_level().0) + 1);
        }
        self.out(Out::Light(c));
    }
    pub fn brightness_answered(&mut self) {
        let (times, level) = power::own_level();
        if self.bright.is_some_and(|n| n <= times) {
            self.bright = None;
            match level {
                Some(v) => self.say(&tr("Brightness {}%").replace("{}", &v.to_string()), ""),
                None => self.say(tr("This screen does not let its brightness be changed"), ""),
            }
        }
    }
    /// Switch a radio. Whether it is on now is what Windows says afterwards, and nothing is shown before that. `told`: it was
    /// asked for in words, and gets an answer in words.
    fn radio(&mut self, k: Radio, on: bool, told: bool) {
        if !self.run.hands_off {
            // Every order is counted there when it was carried out, so this one is done when the count is there.
            self.powers = self.powers.max(net::powered().times) + 1;
            if on {
                self.radios.push((k, self.powers, told));
            }
        }
        self.out(Out::Net(if k == Radio::Wifi { net::Cmd::WifiPower(on) } else { net::Cmd::BluetoothPower(on) }));
    }
    pub fn radios_answered(&mut self) {
        let is = net::powered();
        let (done, waiting) = std::mem::take(&mut self.radios).into_iter().partition(|r| r.1 <= is.times);
        self.radios = waiting;
        for (k, _, told) in done {
            let (says, worked) = radio_says(k, &is);
            // Whoever clicks the switch sees that it moves.
            if told || !worked {
                self.say(says, "");
            }
        }
    }
    /// A picture of a part of the screen, once our own panel has left it.
    fn shoot(&mut self, area: Area) {
        self.close(true);
        if self.run.hands_off {
            return;
        }
        let (x, y) = self.pointer();
        let (monitor, host) = (util::monitor_at(x, y), self.link_host());
        let (tx, rx) = std::sync::mpsc::channel();
        util::thread("screenshot", move || {
            std::thread::sleep(Duration::from_millis(350));
            let r = smooth_platform::shot::take(area, monitor);
            if let Some(png) = r.as_ref().ok().and_then(|p| std::fs::read(p).ok()) {
                clipboard::write(host, &clipboard::Clip::Png(png));
            }
            let _ = tx.send(r.map(|p| p.to_string_lossy().into_owned()));
        });
        self.shooting.push(rx);
        self.after(Tick::Shoot, 450);
    }
    pub fn shot_taken(&mut self) {
        use std::sync::mpsc::TryRecvError;
        for rx in std::mem::take(&mut self.shooting) {
            match rx.try_recv() {
                Ok(Ok(path)) => self.say_and(tr("Screenshot saved"), tr("Click to show the file"), To::File(path), 3),
                Ok(Err(why)) => self.say(tr("That did not work"), &why),
                Err(TryRecvError::Empty) => self.shooting.push(rx),
                Err(TryRecvError::Disconnected) => self.say(tr("That did not work"), ""),
            }
        }
        if !self.shooting.is_empty() {
            self.after(Tick::Shoot, 100);
        }
    }
    fn arrange(&mut self, m: &Move) {
        if self.run.hands_off {
            return;
        }
        let named = |w: &wins::Win| wins::Win { aumid: self.st.owner.get(&w.hwnd).cloned().unwrap_or_default(), ..w.clone() };
        let list: Vec<_> = self.st.wins.iter().map(named).collect();
        if let Err(why) = wins::place(m, &list) {
            // Something may have been moved before it went wrong, so this says only why, and nothing about the rest. Whoever
            // had the keyboard gets it back if nobody has taken it.
            let mine = wins::foreground();
            if to_front(m) && self.before != 0 && (mine == 0 || self.screens.iter().any(|s| s.input == mine)) && wins::exists(self.before) {
                wins::activate(self.before);
            }
            self.say(tr(why), "");
        }
        self.after(Tick::Windows, 200);
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            let _ = self.to.notes.send(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
            // One of our own has no number there. It has left the row with the click.
            self.row.line.without(|s| s.what.note.id == id);
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let x = screen.m.x + (at.x * screen.scale).round() as i32;
            let y = screen.m.y + (at.y * screen.scale).round() as i32;
            if c == tray::Click::Right && self.panel() == Some(&What::Quick(Quick::Main)) {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    pub(crate) fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                // On another day's page a day has to be named only to mean a different one.
                let day = if f == Field::Agenda && e.day == today { self.st.day } else { e.day };
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    self.out(Out::Net(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string()))));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::CallMe | Field::Font | Field::Github | Field::Browser | Field::WorkFolder | Field::ChatsFolder => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::CallMe => self.set(|c| c.speech.call_me = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            Field::Browser => self.set(|c| c.search.browser = t),
            Field::WorkFolder | Field::ChatsFolder => {
                // Explorer copies paths in quotes.
                let dir = t.trim_matches('"').to_string();
                let work = f == Field::WorkFolder;
                if dir.is_empty() || std::path::Path::new(&dir).is_absolute() && std::path::Path::new(&dir).is_dir() {
                    self.st.drafts.insert(f, TextBox::new(&dir));
                    self.set(|c| *(if work { &mut c.ai.work_folder } else { &mut c.ai.chats_folder }) = dir);
                } else {
                    // What was there before still counts, and so it is shown.
                    let was = if work { &self.st.cfg.ai.work_folder } else { &self.st.cfg.ai.chats_folder };
                    self.st.drafts.insert(f, TextBox::new(was));
                    self.say(tr("There is no such file"), &dir);
                }
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}

/// Whether the player of Windows that is heard now is Spotify.
fn in_spotify(app: &str) -> bool {
    app.to_ascii_lowercase().contains("spotify")
}
/// Whether a task has to do with what plays. Only then is a song that is still being looked for called off: "volume 30" or
/// a timer, asked for while Spotify is still starting, must not lose it.
fn calls_off(v: &[Act]) -> bool {
    v.iter().any(|a| match a {
        Act::Play(..) | Act::Playing(_) | Act::ResumeSpotify | Act::Media(_) | Act::Replay => true,
        Act::Url(u) => u.starts_with("spotify:"),
        _ => false,
    })
}

/// Whether a window is in front in the end that was not there before. Then the keyboard is not handed back to somebody else
/// first.
fn to_front(m: &Move) -> bool {
    match m {
        Move::Front(_) | Move::Maximize(_) | Move::Half(..) | Move::Beside(..) | Move::Back => true,
        Move::Minimize(_) | Move::MinimizeAll | Move::Desktop => false,
    }
}

/// What "Talk now" means at this moment.
#[derive(Debug, PartialEq)]
enum Talk {
    Open,
    Close,
    Listen,
}
fn talk(open: bool, listens: bool) -> Talk {
    match (open, listens) {
        (false, _) => Talk::Open,
        (true, true) => Talk::Close,
        (true, false) => Talk::Listen,
    }
}
/// What is said about a radio that was to be switched on, and whether it is.
fn radio_says(k: Radio, is: &net::Powered) -> (&'static str, bool) {
    match k {
        Radio::Wifi if is.wifi == Some(true) => (tr("Wi-Fi is on"), true),
        Radio::Bluetooth if is.bluetooth == Some(true) => (tr("Bluetooth is on"), true),
        _ => (tr("Windows did not switch it on"), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::deed::On;
    #[test]
    fn a_refused_radio_is_not_shown_as_on() {
        let is = |wifi, bluetooth| net::Powered { times: 1, wifi, bluetooth };
        assert_eq!(radio_says(Radio::Wifi, &is(Some(true), None)), (tr("Wi-Fi is on"), true));
        assert_eq!(radio_says(Radio::Bluetooth, &is(None, Some(true))), (tr("Bluetooth is on"), true));
        for refused in [is(Some(false), Some(true)), is(None, Some(true))] {
            assert_eq!(radio_says(Radio::Wifi, &refused), (tr("Windows did not switch it on"), false));
        }
        assert!(!radio_says(Radio::Bluetooth, &is(Some(true), Some(false))).1);
        // What is shown is only ever what Windows has said.
        let code = include_str!("acts.rs").split("mod tests").next().unwrap();
        assert!(!code.contains("st.net.wifi =") && !code.contains("st.net.bluetooth =") && !code.contains("st.net ="));
    }
    #[test]
    fn the_keyboard_goes_where_a_window_comes_up() {
        let id = || "ferry".to_string();
        for m in [Move::Front(id()), Move::Maximize(id()), Move::Half(id(), smooth_core::place::Side::Left), Move::Beside(id(), id()), Move::Back] {
            assert!(to_front(&m), "{m:?}");
        }
        for m in [Move::Minimize(id()), Move::MinimizeAll, Move::Desktop] {
            assert!(!to_front(&m), "{m:?}");
        }
    }
    #[test]
    fn talk_opens_stops_and_listens() {
        assert_eq!([talk(false, false), talk(true, true), talk(true, false)], [Talk::Open, Talk::Close, Talk::Listen]);
        assert_eq!(talk(false, true), Talk::Open, "something else is in front, and nobody can see who listens");
    }
    #[test]
    fn sound_and_timers_leave_a_song_on_its_way() {
        assert!(!calls_off(&[Act::Volume(30), Act::Muted(true), Act::Louder(-10), Act::Timer(600), Act::Show("claude".into())]));
        for a in [Act::Play("x".into(), On::Spotify), Act::Playing(false), Act::ResumeSpotify, Act::Media(media::Cmd::Next), Act::Replay, Act::Url("spotify:search:x".into())] {
            assert!(calls_off(&[Act::Volume(30), a]));
        }
        assert!(in_spotify("Spotify.exe") && in_spotify("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify") && !in_spotify("chrome.exe"));
    }
}
