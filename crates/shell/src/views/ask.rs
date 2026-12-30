//! "Good evening" is a question: say or write what to open. The line with the words stays at the bar, where it was
//! clicked, and what was found stands on its other side.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, Gfx, TextStyle};
use smooth_core::config::Edge;
use smooth_core::i18n::tr;
use smooth_core::{deed, rect, Rect};
use std::borrow::Cow;
use std::cell::RefCell;

const W: f32 = 480.0;
const PAD: f32 = 18.0;
pub const ROWS: usize = 3;
const ROW: f32 = 50.0;
const LINE: f32 = 48.0;
const HELP: f32 = 18.0;
const GAP: f32 = 12.0;
/// The room for the large orb, and its picture, which has a soft edge around what is seen.
const ORB_ROOM: f32 = 138.0;
const ORB: f32 = 184.0;
/// From the edge of a row to its words, and the width that is left for them.
const SIGN: f32 = 53.0;
const WORDS: f32 = W - 2.0 * PAD - 18.0 - SIGN;
/// No answer gets higher than this. All of it is copied nevertheless.
const LINES: f32 = 12.0;

fn asking(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}
/// Room for the rows. It stays while the same thing is said once more, and does not come for a cough. With nothing on the
/// line there may be an answer of the worker.
pub fn tall(st: &State) -> bool {
    asking(st) || st.ear == Ear::Missed(true) || !st.results.is_empty()
}

thread_local! {
    /// Measures the rows that are read, before there is anything to paint on, and in which typeface. Made for the first of
    /// them.
    static FONTS: RefCell<(String, Option<Shared>)> = RefCell::default();
}
/// In which typeface the rows are measured from now on.
pub fn letters(st: &State) {
    FONTS.with_borrow_mut(|(name, fonts)| {
        if *name != st.cfg.look.font {
            name.clone_from(&st.cfg.look.font);
            if let Some(f) = fonts {
                f.set_family(name);
            }
        }
    });
}
/// Nobody asks any more. What was measured is forgotten with it.
pub fn rest() {
    FONTS.with_borrow_mut(|(_, fonts)| *fonts = None);
}
/// How the words of a row are broken into lines.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lay {
    size: f32,
    weight: u16,
    title: f32,
    sub: f32,
    /// How many places it takes.
    places: usize,
    /// They have the end of the row for themselves, where otherwise it says of which kind it is.
    wide: bool,
}
const SMALL: f32 = 11.5;
/// Lines end only between two words, and an address is a single long one. In such a word a line may end anywhere.
fn breakable(s: &str) -> Cow<'_, str> {
    const LONG: usize = 24;
    if s.split_whitespace().all(|w| w.chars().count() <= LONG) {
        return s.into();
    }
    let word = |w: &str| {
        if w.chars().count() <= LONG {
            return w.to_string();
        }
        // Whatever is not plain may belong together with its neighbours.
        w.chars().flat_map(|c| [Some(c), c.is_ascii_graphic().then_some('\u{200B}')]).flatten().collect()
    };
    s.split_inclusive(char::is_whitespace).map(word).collect::<String>().into()
}
/// Nothing for a row like all others: one line for its title and one below it.
fn lay(h: &Hit) -> Option<Lay> {
    if !crate::search::is_read(h) {
        return None;
    }
    FONTS.with_borrow_mut(|(name, fonts)| {
        if fonts.is_none() {
            *fonts = Gfx::fonts().ok();
            if let Some(f) = fonts {
                f.set_family(name);
            }
        }
        let fonts = fonts.as_ref();
        let measure = |t: &str, size: f32, weight, w: Option<f32>| match fonts {
            _ if t.is_empty() => (0.0, 0.0),
            Some(f) => f.measure(t, size, weight, w),
            // Without fonts nothing is painted either.
            None => (t.chars().count() as f32 * size * 0.6, size * 1.4),
        };
        let narrow = WORDS - measure(h.kind, SMALL, 400, None).0 - 12.0;
        if !h.title.contains('\n') && measure(&h.title, 13.5, 600, None).0 <= narrow && measure(&h.sub, SMALL, 400, None).0 <= narrow {
            return None;
        }
        // What somebody says is prose, and what is to be done is a title.
        let (size, weight) = if matches!(h.act, Act::Copy(_)) { (13.0, 400) } else { (13.5, 600) };
        let (words, below) = (breakable(&h.title), breakable(&h.sub));
        let of = |w: f32| {
            let title = measure(&words, size, weight, Some(w)).1.min(LINES * measure("A", size, weight, None).1 + 1.0);
            // Below an answer stands what was asked, and that is known.
            let most = if matches!(h.act, Act::Copy(_)) { 1.0 } else { LINES };
            (title, measure(&below, SMALL, 400, Some(w)).1.min(most * measure("A", SMALL, 400, None).1 + 1.0))
        };
        let (title, sub) = of(narrow);
        if title + sub <= ROW - 7.0 {
            return Some(Lay { size, weight, title, sub, places: 1, wide: false });
        }
        let (title, sub) = of(WORDS);
        Some(Lay { size, weight, title, sub, places: ((title + sub + 11.0) / ROW).ceil() as usize, wide: true })
    })
}
/// Whether all of it can be read in a row: nothing is cut off. What he is to say yes to must pass this.
pub fn shows_whole(text: &str) -> bool {
    if text.chars().count() > 2000 {
        return false;
    }
    FONTS.with_borrow_mut(|(name, fonts)| {
        if fonts.is_none() {
            *fonts = Gfx::fonts().ok();
            if let Some(f) = fonts {
                f.set_family(name);
            }
        }
        // Without fonts nothing is painted, so nothing can be read.
        fonts.as_ref().is_some_and(|f| f.measure(&breakable(text), 13.5, 600, Some(WORDS)).1 <= LINES * f.measure("A", 13.5, 600, None).1 + 1.0)
    })
}
/// How many places a row takes. More than one only if it is there to be read.
pub fn places(h: &Hit) -> usize {
    lay(h).map_or(1, |l| l.places)
}
/// As high as three rows, and higher only where Claude has more to say than that.
fn list(st: &State) -> f32 {
    st.results.iter().take(ROWS).map(places).sum::<usize>().max(ROWS) as f32 * ROW
}

/// Two sizes only: the glass grows with the first word, and then it stands still. Only a long answer needs more.
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    letters(st);
    let list = if tall(st) { list(st) + GAP } else { 0.0 };
    let orb = if crate::layout::high(st) { ORB_ROOM } else { 0.0 };
    (W.min(ctx.w - 24.0), PAD + orb + list + LINE + 6.0 + HELP + PAD)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if crate::layout::high(st) {
        let room = a.cut_top(ORB_ROOM);
        ui.out.orb = Some((room.center(ORB, ORB), crate::orb::state(st), st.pal.accent));
    }
    if tall(st) {
        let h = list(st);
        // The line stays next to what it was opened from.
        let up = st.cfg.bar.edge == Edge::Bottom && !crate::layout::pill_on_top(st, ui.ctx.monitor);
        let list = if up { a.cut_top(h) } else { a.cut_bottom(h) };
        rows(ui, list);
        if up {
            a.cut_top(GAP);
        }
    }
    let mut line = a.cut_top(LINE);
    button(ui, line.cut_left(LINE));
    line.cut_left(14.0);
    let s = ui.spot(line, tr("What shall I open?"), 14.0, Act::Field(Field::Search));
    s.role = Role::Field;
    s.glow = None;
    ui.edit(line, Field::Search, tr("What shall I open?"), 17.0);
    a.cut_top(6.0);
    ui.text(&help(st), rect(line.x, a.y, line.w, HELP), 12.0, 400, c.dim);
}

/// The microphone. The light and the bars are there only while it is really open.
fn button(ui: &mut Ui, r: Rect) {
    let (ear, c) = (&ui.st.ear, ui.c);
    ui.p.circle(r.cx(), r.cy(), 22.0, c.accent.alpha(0.18));
    let label = match ear {
        // There is nothing to press then.
        Ear::NoSpeech => return ui.p.icon(g::SEARCH, r, 18.0, c.accent),
        Ear::On | Ear::Missed(_) => {
            ui.out.glow = Some((r.center(84.0, 84.0), c.accent.alpha(0.55)));
            ui.out.wave = Some((r.center(26.0, 20.0), c.accent));
            tr("Stop listening")
        }
        Ear::Starting => {
            ui.p.icon(g::MIC, r, 18.0, c.accent.alpha(0.5));
            tr("Stop listening")
        }
        _ => {
            ui.p.icon(g::MIC, r, 18.0, c.accent);
            if *ear == Ear::NoMic { tr("Microphone settings") } else { tr("Listen") }
        }
    };
    ui.spot(r.center(44.0, 44.0), label, 22.0, Act::Listen).tip = Some(label.into());
}

/// What is going on and what can be done now. The line above belongs to the words.
fn help(st: &State) -> Cow<'static, str> {
    let marked = st.results.get(st.selected);
    let talks = matches!(st.ear, Ear::On | Ear::Starting);
    let draft = st.draft(Field::Search);
    // What is about to happen counts more than all of these.
    let text = match &st.ear {
        Ear::Got(_) => "",
        _ => match marked.map(|h| &h.act) {
            Some(Act::Copy(_)) => return tr("Enter copies the answer").into(),
            // There is nothing to press yet.
            Some(Act::None) if st.brain_said == draft.trim() && matches!(st.brain, Brain::Thinking(_)) => return tr("One moment").into(),
            Some(Act::AskHere(..) | Act::None | Act::Work(_) | Act::Tell(..) | Act::Keep(_) | Act::WorkSeen(_) | Act::WhatsApp(_)) if !talks => return tr("Enter does what is framed. Esc clears the line").into(),
            // "Restart the song" is an order like any other.
            Some(Act::Do(_)) => "",
            _ if deed::refused(draft) => return tr("I do not do that. It is for your own hand").into(),
            _ => "",
        },
    };
    if !text.is_empty() {
        return text.into();
    }
    let text = match &st.ear {
        Ear::Starting => tr("One moment"),
        // This is what is seen after a click on the greeting, so it tells about typing too.
        Ear::On if st.free => tr("Say what to do: open an app, play a song, remind me at 5"),
        Ear::On => tr("Say “open” and a name, or type: play a song, volume 30"),
        Ear::Missed(_) => tr("I did not catch that. Say it again, or type it"),
        Ear::Unsure => tr("Is it this? Enter opens it, or press the microphone"),
        // "Volume 30%" says it all.
        Ear::Got(name) if st.results.iter().enumerate().any(|(i, h)| (i == 0 || h.title == *name) && matches!(h.act, Act::Do(_) | Act::Work(_))) => return name.clone().into(),
        Ear::Got(name) => return tr("Opening {}").replace("{}", name).into(),
        _ if asking(st) => tr("Enter does what is framed. Esc clears the line"),
        Ear::Off => tr("Try: play a song, volume 30, remind me at 5 to call"),
        Ear::NoMic => tr("Windows does not give me the microphone. Typing works"),
        Ear::NoSpeech => tr("Speech is not available on this laptop. Typing works"),
    };
    text.into()
}

fn rows(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    // The first one never moves, however many there are: files come later, and go with the next letter.
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let l = lay(h);
        let q = a.cut_top(l.map_or(1, |l| l.places) as f32 * ROW).inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        ui.spot(q, &smooth_core::i18n::sentences(&[&h.title, h.kind]), 13.0, Act::Result(i)).role = Role::Radio(i == st.selected);
        // In line with what is next to the bar: the round button and the words.
        let mut r = q.inset(9.0, 0.0);
        let sign = rect(r.x, r.y, 30.0, ROW - 3.0);
        ui.picture(&h.icon, sign.center(28.0, 28.0));
        r.cut_left(SIGN);
        if !l.is_some_and(|l| l.wide) {
            let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
            ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
            r.cut_right(8.0);
        }
        // Where nothing can be done, nothing calls for it.
        let quiet = matches!(h.act, Act::None);
        let (weight, color) = if quiet { (400, c.dim) } else { (600, c.text) };
        if let Some(l) = l {
            let weight = if quiet { 400 } else { l.weight };
            let y = r.y + (r.h - l.title - l.sub) / 2.0;
            let words = |s: &str, y: f32, h: f32, size, weight, color| ui.p.text(s, rect(r.x, y, r.w, h + 1.0), TextStyle { size, weight, align: Align::Left, color, wrap: true });
            words(&breakable(&h.title), y, l.title, l.size, weight, color);
            words(&breakable(&h.sub), y + l.title, l.sub, SMALL, 400, c.dim);
        } else if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, weight, color);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, weight, color);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::edit::TextBox;
    #[test]
    fn the_glass_grows_for_words_only() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let small = size(&st, ctx);
        for ear in [Ear::Starting, Ear::On, Ear::Missed(false), Ear::NoMic, Ear::NoSpeech] {
            st.ear = ear;
            assert_eq!(size(&st, ctx), small);
        }
        st.drafts.insert(Field::Search, TextBox::new("open chrome"));
        let grown = size(&st, ctx);
        assert!(grown.1 > small.1 && tall(&st));
        // Not understood in the end: the words go, and the glass waits for the next ones.
        st.drafts.insert(Field::Search, TextBox::default());
        st.ear = Ear::Missed(true);
        assert_eq!(size(&st, ctx), grown);
    }
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        State::new(Default::default(), look)
    }
    const CTX: Ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
    fn row(title: &str, sub: &str, kind: &'static str, act: Act) -> Hit {
        Hit { title: title.into(), sub: sub.into(), icon: IconRef::Glyph(g::MORE), act, kind, more: vec![], score: 0 }
    }
    const ENGLISH: &str = "The river ferry goes every twenty minutes until ten in the evening, and after that once in an hour. The last one is at half past one. A ticket for the whole day is worth it from the third ride on, and children under six go for free all year.";
    const ARABIC: &str = "المركب بيعدي كل تلت ساعة لحد الساعة عشرة بالليل، وبعد كده مرة كل ساعة. آخر مركب الساعة واحدة ونص. تذكرة اليوم كله بتوفر من تالت مرة، والأطفال اللي أقل من ست سنين بيركبوا ببلاش طول السنة، والتذاكر عند الشباك اللي جنب الكوبري.";
    #[test]
    fn a_long_answer_is_read_to_its_end() {
        let sh = Gfx::fonts().unwrap();
        letters(&state());
        let address = format!("It is here: https://example.org/{}", "a-long-way/".repeat(18));
        for text in [ENGLISH, ARABIC, &address, &"W".repeat(240), &"wonderful mmmmmm ".repeat(14)] {
            let h = row(text, "", "Answer", Act::Copy(text.into()));
            let l = lay(&h).unwrap();
            // All of it fits: the lines are as many as the painter makes.
            let (w, high) = sh.measure(&breakable(text), l.size, l.weight, Some(WORDS));
            assert!(w <= WORDS + 8.0 && l.title >= high && l.title + l.sub <= l.places as f32 * ROW - 3.0, "{l:?}");
            assert!(l.places > 1 && l.wide, "{l:?} {text}");
            assert_eq!(breakable(text).replace('\u{200B}', ""), text);
        }
        // The usual ones take the place of two rows, so that one that was found besides stays.
        for text in [ENGLISH, ARABIC] {
            assert_eq!(places(&row(text, "", "Answer", Act::Copy(text.into()))), 2, "{text}");
        }
        // The whole job, and the whole message.
        for act in [Act::Work(ENGLISH.into()), Act::Tell("Garden".into(), ENGLISH.into())] {
            let l = lay(&row("Let Claude work on it", ENGLISH, "Claude", act)).unwrap();
            assert!(l.sub >= sh.measure(ENGLISH, SMALL, 400, Some(WORDS)).1);
        }
    }
    #[test]
    fn short_ones_are_rows_like_all_others() {
        letters(&state());
        for (title, sub, kind) in [
            ("14:00", "Saturday, December 26", "Answer"),
            ("Thinking", "", "Claude"),
            ("Ask Claude here", "Enter sends this to Claude and shows the answer here", "Claude"),
            ("Ask Claude here", "It failed twice, so Claude is not asked for 10 minutes", "Claude"),
            ("Claude did not answer in time", "", "Claude"),
            // Whatever is no answer never grows, however long it is.
            (ENGLISH, ENGLISH, "Task"),
        ] {
            assert_eq!(lay(&row(title, sub, kind, Act::None)), None, "{title}");
        }
        // Two lines, and still one place.
        let l = lay(&row("Claude is signed out. Open a terminal and type: claude auth login", "", "Claude", Act::None)).unwrap();
        assert!(l.places == 1 && !l.wide);
    }
    #[test]
    fn the_glass_grows_for_an_answer_of_the_worker_and_stays_on_the_screen() {
        let mut st = state();
        st.drafts.insert(Field::Search, TextBox::new("open chrome"));
        let three = size(&st, CTX);
        st.drafts.clear();
        let long = "One line of what it has found out.\n".repeat(40);
        let (answer, more) = (row(&long, "Compare the two ferries", "Answer", Act::Copy(long.clone())), row("Ask Claude about this", "", "App", Act::Close));
        st.results = vec![answer, more];
        let l = lay(&st.results[0]).unwrap();
        // Twelve lines and what was asked, and not one more.
        assert!(l.title < 13.0 * 18.0 && l.places == 5, "{l:?}");
        let (_, h) = size(&st, CTX);
        assert!(tall(&st) && h > three.1 && h < 440.0, "{h}");
        // Two short lines need no more than three rows.
        st.results[0] = row("Yes.\nBoth of them.", "", "Answer", Act::Copy(String::new()));
        assert_eq!(size(&st, CTX), three);
    }
    #[test]
    fn it_says_what_enter_does() {
        let mut st = state();
        assert!(help(&st).starts_with("Try: play a song"));
        st.drafts.insert(Field::Search, TextBox::new("what time is it"));
        st.results = vec![row("14:00", "", "Answer", Act::Copy("14:00".into())), row("web", "", "Web", Act::Close)];
        st.ear = Ear::Unsure;
        assert_eq!(help(&st), "Enter copies the answer");
        // With another row marked it is that one that Enter does.
        st.selected = 1;
        assert!(help(&st).starts_with("Is it this?"));
        (st.selected, st.results[0]) = (0, row("Thinking", "", "Claude", Act::None));
        (st.brain, st.brain_said) = (Brain::Thinking(std::time::Instant::now()), "what time is it".into());
        assert_eq!(help(&st), "One moment");
        st.results[0] = row("Tell Garden", "Hello", "Claude", Act::Tell("Garden".into(), "Hello".into()));
        assert!(help(&st).starts_with("Enter does what is framed"));
        // What Claude wants done is about to be done, and its row is the second.
        st.results = vec![row("web", "", "Web", Act::Close), row("Volume 30%", "", "Claude", Act::Do(vec![Act::Volume(30)]))];
        st.ear = Ear::Got("Volume 30%".into());
        assert_eq!(help(&st), "Volume 30%");
        // What is understood is not refused, whatever word it begins with.
        (st.ear, st.selected) = (Ear::Off, 1);
        st.drafts.insert(Field::Search, TextBox::new("restart the song"));
        assert!(help(&st).starts_with("Enter does what is framed"));
        st.selected = 0;
        for (draft, says) in [("delete all of it", "I do not do that. It is for your own hand")] {
            st.drafts.insert(Field::Search, TextBox::new(draft));
            st.ear = Ear::Off;
            if deed::refused(draft) {
                assert_eq!(help(&st), says);
            }
        }
    }
}
